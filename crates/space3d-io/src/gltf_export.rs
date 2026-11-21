//! glTF 2.0 writing (`.glb` and `.gltf` with the geometry embedded).
//!
//! The scene hierarchy and local transforms are kept, one glTF node per scene node. A mesh is
//! written once per distinct look: objects that share a mesh *and* its materials share the glTF
//! mesh. Positions, normals and UVs are `f32` (what glTF stores) and come from the same
//! flat-shaded triangle soup the viewport draws, so every corner is its own vertex: the normals
//! are the faces' (flat shading, as in the editor) and the UVs the triplanar ones. Faces are
//! fan-triangulated and grouped into one primitive per material (see `gltf_material`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{Value, json};
use space3d_core::{MaterialId, Node, NodeId, Scene};

use crate::exchange::{ExportSummary, ModelIoError, ModelLimit};
use crate::gltf_camera::{self, ExportCamera};
use crate::gltf_texture::Written;
use crate::{gltf_light, gltf_material};
use space3d_core::base64;

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
const CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"
const TARGET_ARRAY_BUFFER: u32 = 34_962;
const TARGET_ELEMENT_ARRAY_BUFFER: u32 = 34_963;
const COMPONENT_F32: u32 = 5_126;
const COMPONENT_U32: u32 = 5_125;
const MODE_TRIANGLES: u32 = 4;

/// A value that is not finite once narrowed to `f32` (the only width glTF stores).
fn not_finite(node: &str) -> ModelIoError {
    ModelIoError::NotFinite {
        node: Some(node.to_string()),
    }
}

/// Builds the document. `binary` picks `.glb` (one file) over `.gltf` (base64 buffer). `camera`
/// (already in the file's units and axes) is written as one more top-level node with a
/// perspective camera; it never counts as something to export on its own.
pub(crate) fn export_gltf(
    scene: &Scene,
    binary: bool,
    camera: Option<&ExportCamera>,
) -> Result<(Vec<u8>, ExportSummary), ModelIoError> {
    let order = scene.walk();
    let index_of: HashMap<NodeId, usize> = order
        .iter()
        .enumerate()
        .map(|(i, &(id, _))| (id, i))
        .collect();
    let mut out = Buffers::default();
    let mut meshes: Vec<Value> = Vec::new();
    let mut mesh_of: HashMap<MeshKey, usize> = HashMap::new();
    let mut materials = Materials::default();
    let mut nodes: Vec<Value> = Vec::with_capacity(order.len());
    let mut lights: Vec<Value> = Vec::new();
    let mut summary = ExportSummary::default();

    for &(id, _) in &order {
        let Some(node) = scene.node(id) else { continue };
        let mut entry = serde_json::Map::new();
        entry.insert("name".into(), json!(node.name));
        let t = &node.transform;
        let translation = t.translation.to_array().map(|v| v as f32);
        let rotation = t.rotation.normalize().to_array().map(|v| v as f32);
        let scale = t.scale.to_array().map(|v| v as f32);
        if ![&translation[..], &rotation[..], &scale[..]]
            .iter()
            .all(|part| part.iter().all(|v| v.is_finite()))
        {
            return Err(not_finite(&node.name));
        }
        if translation != [0.0; 3] {
            entry.insert("translation".into(), json!(translation));
        }
        if rotation != [0.0, 0.0, 0.0, 1.0] {
            entry.insert("rotation".into(), json!(rotation));
        }
        if scale != [1.0; 3] {
            entry.insert("scale".into(), json!(scale));
        }
        let children: Vec<usize> = scene
            .children(Some(id))
            .iter()
            .filter_map(|c| index_of.get(c).copied())
            .collect();
        if !children.is_empty() {
            entry.insert("children".into(), json!(children));
        }
        if let (Some(shared), Some(_)) = (node.shared_mesh(), node.mesh()) {
            let key = (shared.id(), node.material, node.face_materials.clone());
            let slot = match mesh_of.get(&key) {
                Some(&slot) => slot,
                None => {
                    let mesh = write_mesh(scene, node, &mut out, &mut materials, &mut summary)?;
                    meshes.push(mesh);
                    mesh_of.insert(key, meshes.len() - 1);
                    meshes.len() - 1
                }
            };
            entry.insert("mesh".into(), json!(slot));
        }
        if let Some(light) = &node.light {
            entry.insert(
                "extensions".into(),
                json!({gltf_light::EXTENSION: {"light": lights.len()}}),
            );
            lights.push(gltf_light::to_json(&node.name, light));
        }
        nodes.push(Value::Object(entry));
    }
    summary.lights = lights.len();
    summary.images = materials.pictures.len();
    if meshes.is_empty() && lights.is_empty() {
        return Err(ModelIoError::NothingToExport);
    }
    let Buffers {
        bin,
        views,
        accessors,
    } = out;
    if bin.len() >= (u32::MAX / 2) as usize {
        return Err(ModelIoError::TooLarge(ModelLimit::Geometry));
    }

    let mut roots: Vec<usize> = scene
        .children(None)
        .iter()
        .filter_map(|r| index_of.get(r).copied())
        .collect();
    let mut cameras: Vec<Value> = Vec::new();
    if let Some(camera) = camera {
        let (eye, rotation) = camera.pose()?;
        let translation = eye.to_array().map(|v| v as f32);
        let rotation = rotation.to_array().map(|v| v as f32);
        let near = camera.near() as f32;
        if ![&translation[..], &rotation[..], &[near, camera.yfov as f32]]
            .iter()
            .all(|part| part.iter().all(|v| v.is_finite()))
        {
            return Err(not_finite(gltf_camera::NODE_NAME));
        }
        cameras.push(json!({
            "name": gltf_camera::NODE_NAME,
            "type": "perspective",
            "perspective": {"yfov": camera.yfov as f32, "znear": near},
        }));
        roots.push(nodes.len());
        nodes.push(json!({
            "name": gltf_camera::NODE_NAME,
            "camera": 0,
            "translation": translation,
            "rotation": rotation,
        }));
        summary.camera = true;
    }
    let mut buffer = json!({ "byteLength": bin.len() });
    if !binary {
        buffer["uri"] = json!(format!(
            "data:application/octet-stream;base64,{}",
            base64::encode(&bin)
        ));
    }
    let mut document = json!({
        "asset": {"version": "2.0", "generator": "Space3D"},
        "scene": 0,
        "scenes": [{"nodes": roots}],
        "nodes": nodes,
    });
    // A file of lights only has no geometry: glTF forbids empty arrays and empty buffers.
    if !meshes.is_empty() {
        document["meshes"] = json!(meshes);
        document["accessors"] = json!(accessors);
        document["bufferViews"] = json!(views);
        document["buffers"] = json!([buffer]);
    }
    if !materials.json.is_empty() {
        document["materials"] = json!(materials.json);
    }
    materials.pictures.add_to(&mut document);
    if !cameras.is_empty() {
        document["cameras"] = json!(cameras);
    }
    if !lights.is_empty() {
        materials.extensions.insert(gltf_light::EXTENSION);
        document["extensions"] = json!({gltf_light::EXTENSION: {"lights": lights}});
    }
    if !materials.extensions.is_empty() {
        document["extensionsUsed"] = json!(materials.extensions);
    }
    let json_bytes =
        serde_json::to_vec(&document).map_err(|e| ModelIoError::Encode(e.to_string()))?;
    let bytes = if binary {
        glb(&json_bytes, &bin)
    } else {
        json_bytes
    };
    Ok((bytes, summary))
}

/// Identity of a glTF mesh: the scene mesh and every material choice that shapes its primitives.
type MeshKey = (u64, Option<MaterialId>, BTreeMap<u32, MaterialId>);

/// The binary buffer being filled, with the views and accessors that describe it.
#[derive(Default)]
pub(crate) struct Buffers {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Buffers {
    /// Appends `data` (4-byte values: the next view starts aligned) and declares a view of it.
    fn view(&mut self, data: impl Iterator<Item = u8>, target: u32) -> usize {
        let offset = self.bin.len();
        self.bin.extend(data);
        self.views.push(json!({
            "buffer": 0, "byteOffset": offset, "byteLength": self.bin.len() - offset,
            "target": target,
        }));
        self.views.len() - 1
    }

    /// Appends a file (a picture) as a view without a target, padded to keep the next view
    /// aligned; returns the view's index.
    pub(crate) fn blob(&mut self, data: &[u8]) -> usize {
        let offset = self.bin.len();
        self.bin.extend_from_slice(data);
        self.views.push(json!({
            "buffer": 0, "byteOffset": offset, "byteLength": data.len(),
        }));
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        self.views.len() - 1
    }

    /// Declares an accessor over a new view; returns its index.
    fn accessor(
        &mut self,
        data: impl Iterator<Item = u8>,
        target: u32,
        mut description: Value,
    ) -> usize {
        let view = self.view(data, target);
        description["bufferView"] = json!(view);
        self.accessors.push(description);
        self.accessors.len() - 1
    }
}

/// The glTF materials written so far, and the extensions they need.
#[derive(Default)]
struct Materials {
    json: Vec<Value>,
    index: HashMap<MaterialId, usize>,
    extensions: BTreeSet<&'static str>,
    pictures: Written,
}

impl Materials {
    /// The glTF index of library material `id`, writing it the first time. `None` if the scene
    /// has no such material.
    fn slot(
        &mut self,
        scene: &Scene,
        id: MaterialId,
        out: &mut Buffers,
    ) -> Result<Option<usize>, ModelIoError> {
        if let Some(&slot) = self.index.get(&id) {
            return Ok(Some(slot));
        }
        let Some(material) = scene.material(id) else {
            return Ok(None);
        };
        let mut json = gltf_material::to_json(material, &mut self.extensions);
        if let Some(texture) = material.base_map
            && let Some(index) = self.pictures.texture(scene, texture, out)?
        {
            json["pbrMetallicRoughness"]["baseColorTexture"] = json!({ "index": index });
        }
        self.json.push(json);
        self.index.insert(id, self.json.len() - 1);
        Ok(Some(self.json.len() - 1))
    }
}

/// Writes the displayed mesh of `node`: one vertex buffer, one primitive per material.
fn write_mesh(
    scene: &Scene,
    node: &Node,
    out: &mut Buffers,
    materials: &mut Materials,
    summary: &mut ExportSummary,
) -> Result<Value, ModelIoError> {
    let mesh = node.mesh().ok_or_else(|| not_finite(&node.name))?;
    let flat = mesh.flat_mesh();
    let finite = [&flat.positions[..], &flat.normals[..]]
        .iter()
        .all(|part| part.iter().flatten().all(|v| v.is_finite()))
        && flat.uvs.iter().flatten().all(|v| v.is_finite());
    if !finite {
        return Err(not_finite(&node.name));
    }
    let (lo, hi) =
        flat.positions
            .iter()
            .fold(([f32::MAX; 3], [f32::MIN; 3]), |(mut lo, mut hi), p| {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
                (lo, hi)
            });
    let count = flat.positions.len();
    let positions = out.accessor(
        flat.positions.iter().flatten().flat_map(|v| v.to_le_bytes()),
        TARGET_ARRAY_BUFFER,
        json!({"componentType": COMPONENT_F32, "count": count, "type": "VEC3", "min": lo, "max": hi}),
    );
    let normals = out.accessor(
        flat.normals.iter().flatten().flat_map(|v| v.to_le_bytes()),
        TARGET_ARRAY_BUFFER,
        json!({"componentType": COMPONENT_F32, "count": count, "type": "VEC3"}),
    );
    // The mesh keeps `v` upwards; glTF counts it down from the top of the image.
    let uvs = out.accessor(
        flat.uvs
            .iter()
            .flat_map(|&[u, v]| [u, 1.0 - v])
            .flat_map(|v| v.to_le_bytes()),
        TARGET_ARRAY_BUFFER,
        json!({"componentType": COMPONENT_F32, "count": count, "type": "VEC2"}),
    );

    // Triangles by material; `None` (the default look) sorts first.
    let mut by_material: BTreeMap<Option<MaterialId>, Vec<u32>> = BTreeMap::new();
    for triangle in flat.indices.as_chunks::<3>().0 {
        let face = flat.face_ids[triangle[0] as usize];
        let material = node
            .base_face(face)
            .map_or(node.material, |base| node.material_of_face(base));
        by_material
            .entry(material)
            .or_default()
            .extend_from_slice(triangle);
    }
    let mut primitives = Vec::with_capacity(by_material.len());
    for (material, indices) in by_material {
        let accessor = out.accessor(
            indices.iter().flat_map(|v| v.to_le_bytes()),
            TARGET_ELEMENT_ARRAY_BUFFER,
            json!({"componentType": COMPONENT_U32, "count": indices.len(), "type": "SCALAR"}),
        );
        let mut primitive = json!({
            "attributes": {"POSITION": positions, "NORMAL": normals, "TEXCOORD_0": uvs},
            "indices": accessor,
            "mode": MODE_TRIANGLES,
        });
        if let Some(id) = material
            && let Some(slot) = materials.slot(scene, id, out)?
        {
            primitive["material"] = json!(slot);
        }
        primitives.push(primitive);
    }
    summary.meshes += 1;
    summary.faces += flat.indices.len() / 3;
    Ok(json!({"name": node.name, "primitives": primitives}))
}

/// Wraps the JSON and the binary buffer in a GLB container.
fn glb(json: &[u8], bin: &[u8]) -> Vec<u8> {
    let pad = |len: usize| (4 - len % 4) % 4;
    let (json_len, bin_len) = (json.len() + pad(json.len()), bin.len() + pad(bin.len()));
    let total = 12 + 8 + json_len + 8 + bin_len;
    let mut out = Vec::with_capacity(total);
    for word in [GLB_MAGIC, 2, total as u32, json_len as u32, CHUNK_JSON] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(json);
    out.resize(20 + json_len, b' ');
    for word in [bin_len as u32, CHUNK_BIN] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(bin);
    out.resize(total, 0);
    out
}
