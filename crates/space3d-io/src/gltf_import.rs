//! glTF 2.0 reading (`.glb`, `.gltf`) on top of the `gltf` crate.
//!
//! The node hierarchy and local transforms are kept. The triangles of all the primitives of a
//! glTF mesh are merged into one mesh whose equal positions are welded (glTF duplicates vertices
//! wherever normals or UVs differ). The materials of the primitives become scene materials
//! (see `gltf_material`), assigned to the whole object or to its faces. Nodes that use the same
//! glTF mesh stay instances of one shared mesh. Normals are ignored (shading is flat), as are
//! skins and animations. The base colour texture of a material becomes an image of the library
//! (see `gltf_texture`). `KHR_lights_punctual` lights become light nodes (see `gltf_light`).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use glam::{DMat4, DQuat, DVec3};
use gltf::buffer::Source;
use gltf::mesh::Mode;
use space3d_core::{
    HalfEdgeMesh, ImportedCamera, ImportedNode, MAX_MATERIALS, Material, Transform,
};

use crate::build::{Uv, build_mesh_with_uvs};
use crate::exchange::{
    ImportSummary, ImportedModel, MAX_IMPORTED_FACES, ModelIoError, ModelLimit, read_limited,
};
use crate::gltf_texture::Pictures;
use crate::model_problem::ModelProblem;
use crate::{gltf_camera, gltf_light, gltf_material};
use space3d_core::base64;

/// Deepest node hierarchy followed.
const MAX_DEPTH: usize = 256;

/// A glTF mesh once converted: the geometry and what building it noticed.
struct Converted {
    mesh: Option<Arc<HalfEdgeMesh>>,
    repaired: bool,
    split: bool,
    dropped: usize,
    /// For each face of `mesh`, the position (in the imported materials) of its primitive's
    /// material.
    face_materials: Vec<Option<usize>>,
}

struct Importer<'a> {
    path: &'a Path,
    fallback_name: &'a str,
    buffers: Vec<Vec<u8>>,
    converted: HashMap<usize, Option<Converted>>,
    /// glTF meshes already handed to a node (a second node is an instance of the first).
    placed: std::collections::HashSet<usize>,
    visited: Vec<bool>,
    /// The first perspective camera met (parents first, in scene order).
    camera: Option<ImportedCamera>,
    cameras: usize,
    triangles: usize,
    summary: ImportSummary,
    /// Scene materials built so far, and where each glTF material went in that list.
    materials: Vec<Material>,
    material_slot: HashMap<usize, Option<usize>>,
    /// The picture of each of `materials`, and the pictures themselves.
    base_maps: Vec<Option<usize>>,
    pictures: Pictures,
}

/// Reads a glTF or GLB document. Panics inside the parser (it is third-party code fed with
/// untrusted data) are turned into an error: a bad file must never take the application down.
pub(crate) fn import_gltf(
    path: &Path,
    bytes: &[u8],
    fallback_name: &str,
) -> Result<ImportedModel, ModelIoError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        import(path, bytes, fallback_name)
    }))
    .unwrap_or_else(|_| Err(ModelIoError::invalid(path, ModelProblem::GltfReaderFailed)))
}

fn import(path: &Path, bytes: &[u8], fallback_name: &str) -> Result<ImportedModel, ModelIoError> {
    let parsed = gltf::Gltf::from_slice(bytes)
        .map_err(|e| ModelIoError::invalid(path, ModelProblem::GltfParser(e.to_string())))?;
    let buffers = load_buffers(path, &parsed)?;
    let document = &parsed.document;
    let mut importer = Importer {
        path,
        fallback_name,
        buffers,
        converted: HashMap::new(),
        placed: std::collections::HashSet::new(),
        visited: vec![false; document.nodes().len()],
        camera: None,
        cameras: 0,
        triangles: 0,
        summary: ImportSummary::default(),
        materials: Vec::new(),
        material_slot: HashMap::new(),
        base_maps: Vec::new(),
        pictures: Pictures::default(),
    };
    let start: Vec<gltf::Node> = match document
        .default_scene()
        .or_else(|| document.scenes().next())
    {
        Some(scene) => scene.nodes().collect(),
        None => {
            // No scene: every node nobody lists as a child is a root.
            let children: std::collections::HashSet<usize> = document
                .nodes()
                .flat_map(|n| n.children().map(|c| c.index()))
                .collect();
            document
                .nodes()
                .filter(|n| !children.contains(&n.index()))
                .collect()
        }
    };
    let mut roots = Vec::new();
    for node in start {
        if let Some(imported) = importer.node(&node, 0, DMat4::IDENTITY)? {
            roots.push(imported);
        }
    }
    if importer.summary.meshes == 0 && importer.summary.lights == 0 {
        return Err(ModelIoError::NothingToImport);
    }
    importer.summary.materials = importer.materials.len();
    importer.summary.images = importer.pictures.images.len();
    importer.summary.skipped_images = importer.pictures.skipped;
    importer.summary.view_camera = importer.camera.is_some();
    importer.summary.ignored_cameras = importer.cameras - usize::from(importer.camera.is_some());
    Ok(ImportedModel {
        roots,
        materials: importer.materials,
        images: importer.pictures.images,
        base_maps: importer.base_maps,
        camera: importer.camera,
        summary: importer.summary,
    })
}

impl Importer<'_> {
    fn node(
        &mut self,
        node: &gltf::Node,
        depth: usize,
        parent_world: DMat4,
    ) -> Result<Option<ImportedNode>, ModelIoError> {
        if depth > MAX_DEPTH {
            return Err(ModelIoError::invalid(self.path, ModelProblem::NodesTooDeep));
        }
        // A well-formed file lists each node once; a repeated one would duplicate geometry.
        if std::mem::replace(&mut self.visited[node.index()], true) {
            return Ok(None);
        }
        let (translation, rotation, scale) = node.transform().decomposed();
        let rotation = DQuat::from_xyzw(
            f64::from(rotation[0]),
            f64::from(rotation[1]),
            f64::from(rotation[2]),
            f64::from(rotation[3]),
        );
        let transform = Transform {
            translation: DVec3::from_array(translation.map(f64::from)),
            rotation: if rotation.is_finite() && rotation.length_squared() > 0.0 {
                rotation.normalize()
            } else {
                DQuat::IDENTITY
            },
            scale: DVec3::from_array(scale.map(f64::from)),
        };
        if !transform.translation.is_finite() || !transform.scale.is_finite() {
            return Err(ModelIoError::invalid(
                self.path,
                ModelProblem::TransformNotFinite,
            ));
        }
        let world = parent_world * transform.matrix();
        if let Some(camera) = node.camera() {
            self.cameras += 1;
            if self.camera.is_none() {
                self.camera = gltf_camera::from_node(&camera, &world);
            }
        }
        let mut name = node.name().unwrap_or("").to_owned();
        let mut mesh = None;
        let (mut material, mut face_materials) = (None, Vec::new());
        if let Some(source) = node.mesh() {
            if name.is_empty() {
                name = source.name().unwrap_or("").to_owned();
            }
            if let Some((built, per_face)) = self.mesh(&source)? {
                mesh = Some(built);
                (material, face_materials) = gltf_material::assign(&per_face);
            }
        }
        if name.is_empty() {
            name = self.fallback_name.to_owned();
        }
        let mut children = Vec::new();
        let light = node.light().map(|source| {
            let read = gltf_light::from_gltf(&source);
            self.summary.lights += 1;
            self.summary.adjusted_lights += usize::from(read.adjusted);
            read.params
        });
        // The scene's lights are groups: a node that is also a mesh gets its light as a child.
        let light = match (light, &mesh) {
            (Some(params), Some(_)) => {
                children.push(ImportedNode {
                    name: format!("{name} light"),
                    transform: Transform::IDENTITY,
                    mesh: None,
                    material: None,
                    face_materials: Vec::new(),
                    light: Some(params),
                    children: Vec::new(),
                });
                self.summary.nodes += 1;
                None
            }
            (light, _) => light,
        };
        for child in node.children() {
            if let Some(imported) = self.node(&child, depth + 1, world)? {
                children.push(imported);
            }
        }
        self.summary.nodes += 1;
        Ok(Some(ImportedNode {
            name,
            transform,
            mesh,
            material,
            face_materials,
            light,
            children,
        }))
    }

    /// The mesh of a glTF mesh (converted once, then shared by every node that uses it) with the
    /// scene material of each face (a position in the list of imported materials).
    #[allow(clippy::type_complexity)]
    fn mesh(
        &mut self,
        source: &gltf::Mesh,
    ) -> Result<Option<(Arc<HalfEdgeMesh>, Vec<Option<usize>>)>, ModelIoError> {
        if !self.converted.contains_key(&source.index()) {
            let converted = self.convert(source)?;
            self.converted.insert(source.index(), converted);
        }
        let Some(Some(converted)) = self.converted.get(&source.index()) else {
            return Ok(None);
        };
        let Some(mesh) = converted.mesh.clone() else {
            return Ok(None);
        };
        // The same `Arc` for every node of this glTF mesh: they become instances.
        self.summary.shared_meshes += usize::from(!self.placed.insert(source.index()));
        let per_face = converted.face_materials.clone();
        self.summary.meshes += 1;
        self.summary.faces += mesh.face_count();
        self.summary.uv_meshes += usize::from(mesh.has_corner_uvs());
        self.summary.repaired_meshes += usize::from(converted.repaired);
        self.summary.split_meshes += usize::from(converted.split);
        self.summary.dropped_faces += converted.dropped;
        Ok(Some((mesh, per_face)))
    }

    fn convert(&mut self, source: &gltf::Mesh) -> Result<Option<Converted>, ModelIoError> {
        let mut positions: Vec<DVec3> = Vec::new();
        let mut polygons: Vec<Vec<u32>> = Vec::new();
        let mut polygon_material: Vec<Option<usize>> = Vec::new();
        // One UV per vertex, `[0, 0]` for a primitive that has none; kept only if any has.
        let mut uvs: Vec<Uv> = Vec::new();
        let mut any_uvs = false;
        for primitive in source.primitives() {
            let reader = primitive.reader(|b| self.buffers.get(b.index()).map(Vec::as_slice));
            let Some(read) = reader.read_positions() else {
                continue;
            };
            let base = positions.len();
            positions.extend(read.map(|p| DVec3::from_array(p.map(f64::from))));
            let count = positions.len() - base;
            // glTF puts the origin of an image at its top-left corner; the mesh stores UVs
            // with `v` upwards (as OBJ does and as the triplanar projection does).
            let tex_coords: Vec<Uv> = reader
                .read_tex_coords(0)
                .map(|t| t.into_f32().map(|[u, v]| [u, 1.0 - v]).collect())
                .unwrap_or_default();
            any_uvs |= !tex_coords.is_empty();
            uvs.extend((0..count).map(|i| tex_coords.get(i).copied().unwrap_or([0.0; 2])));
            let indices: Vec<u32> = match reader.read_indices() {
                Some(indices) => indices.into_u32().collect(),
                None => (0..count as u32).collect(),
            };
            if indices.iter().any(|&i| i as usize >= count) {
                return Err(ModelIoError::invalid(
                    self.path,
                    ModelProblem::IndexOutOfRange,
                ));
            }
            let corners = |i: usize| (base + indices[i] as usize) as u32;
            let triangles: Vec<[u32; 3]> = match primitive.mode() {
                Mode::Triangles => (0..indices.len() / 3)
                    .map(|t| [corners(3 * t), corners(3 * t + 1), corners(3 * t + 2)])
                    .collect(),
                Mode::TriangleStrip => (0..indices.len().saturating_sub(2))
                    .map(|t| {
                        // Odd triangles are wound the other way round.
                        if t % 2 == 0 {
                            [corners(t), corners(t + 1), corners(t + 2)]
                        } else {
                            [corners(t + 1), corners(t), corners(t + 2)]
                        }
                    })
                    .collect(),
                Mode::TriangleFan => (0..indices.len().saturating_sub(2))
                    .map(|t| [corners(0), corners(t + 1), corners(t + 2)])
                    .collect(),
                _ => continue, // points and lines have no surface
            };
            self.triangles += triangles.len();
            if self.triangles > MAX_IMPORTED_FACES {
                return Err(ModelIoError::TooLarge(ModelLimit::Faces));
            }
            let material = self.material(&primitive.material());
            polygon_material.extend(std::iter::repeat_n(material, triangles.len()));
            polygons.extend(triangles.into_iter().map(Vec::from));
        }
        if polygons.is_empty() {
            return Ok(None);
        }
        let corner_uvs: Option<Vec<Vec<Uv>>> = any_uvs.then(|| {
            polygons
                .iter()
                .map(|p| p.iter().map(|&i| uvs[i as usize]).collect())
                .collect()
        });
        let built = build_mesh_with_uvs(&positions, &polygons, corner_uvs.as_deref())?;
        Ok(Some(Converted {
            face_materials: built.kept.iter().map(|&p| polygon_material[p]).collect(),
            mesh: built.mesh.map(Arc::new),
            repaired: built.repaired,
            split: built.split,
            dropped: built.dropped,
        }))
    }

    /// Position in the imported materials of a primitive's material, converting it the first
    /// time it is seen. `None` for the default material (and past [`MAX_MATERIALS`]).
    fn material(&mut self, source: &gltf::Material) -> Option<usize> {
        let index = source.index()?;
        if let Some(&slot) = self.material_slot.get(&index) {
            return slot;
        }
        let slot = (self.materials.len() < MAX_MATERIALS).then(|| {
            self.materials.push(gltf_material::from_gltf(
                source,
                &format!("Material {index}"),
            ));
            let map = self.pictures.base_map(self.path, &self.buffers, source);
            self.base_maps.push(map);
            self.materials.len() - 1
        });
        self.material_slot.insert(index, slot);
        slot
    }
}

/// The data of every buffer: the GLB chunk, a `data:` URI, or a file next to the document.
fn load_buffers(path: &Path, parsed: &gltf::Gltf) -> Result<Vec<Vec<u8>>, ModelIoError> {
    let mut out = Vec::new();
    for buffer in parsed.document.buffers() {
        let data = match buffer.source() {
            Source::Bin => parsed
                .blob
                .clone()
                .ok_or_else(|| ModelIoError::invalid(path, ModelProblem::BinaryChunkMissing))?,
            Source::Uri(uri) => match uri.strip_prefix("data:") {
                Some(rest) => {
                    let (_, payload) = rest.split_once(";base64,").ok_or_else(|| {
                        ModelIoError::invalid(path, ModelProblem::DataUriNotBase64)
                    })?;
                    base64::decode(payload)
                        .ok_or_else(|| ModelIoError::invalid(path, ModelProblem::BadBase64))?
                }
                None => read_limited(&sibling(path, uri)?)?,
            },
        };
        if data.len() < buffer.length() {
            return Err(ModelIoError::invalid(
                path,
                ModelProblem::BufferTooShort {
                    index: buffer.index(),
                },
            ));
        }
        out.push(data);
    }
    Ok(out)
}

/// The file a relative URI names, next to the document. Anything that could leave that folder
/// (absolute paths, `..`, drive letters, URL schemes) is refused.
pub(crate) fn sibling(path: &Path, uri: &str) -> Result<PathBuf, ModelIoError> {
    let decoded = percent_decode(uri)
        .ok_or_else(|| ModelIoError::invalid(path, ModelProblem::BadBufferUri(uri.to_owned())))?;
    let relative = Path::new(&decoded);
    let plain = !decoded.contains(['\\', ':', '\0'])
        && relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if !plain || decoded.is_empty() {
        return Err(ModelIoError::invalid(
            path,
            ModelProblem::BufferUriNotRelative(uri.to_owned()),
        ));
    }
    Ok(path.with_file_name(relative))
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_uris_cannot_leave_the_folder() {
        let doc = Path::new("/models/a.gltf");
        assert_eq!(
            sibling(doc, "my%20data.bin").unwrap(),
            Path::new("/models/my data.bin")
        );
        for bad in [
            "../x.bin",
            "/etc/passwd",
            "sub/../../x",
            "C:/x.bin",
            "a\\b",
            "",
            "%zz",
        ] {
            assert!(sibling(doc, bad).is_err(), "{bad}");
        }
    }
}
