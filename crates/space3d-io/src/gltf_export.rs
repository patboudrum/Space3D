//! glTF 2.0 writing (`.glb` and `.gltf` with the geometry embedded).
//!
//! The scene hierarchy and local transforms are kept, one glTF node per scene node. Each mesh is
//! written once even when several objects share it. Positions are `f32` (what glTF stores), faces
//! are fan-triangulated and no normals are written, which glTF defines as flat shading: exactly
//! what the editor shows. Materials and UVs arrive with P2.7.

use std::collections::HashMap;

use serde_json::{Value, json};
use space3d_core::{NodeId, Scene};

use crate::base64;
use crate::exchange::{ExportSummary, ModelIoError};

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
const CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"
const TARGET_ARRAY_BUFFER: u32 = 34_962;
const TARGET_ELEMENT_ARRAY_BUFFER: u32 = 34_963;
const COMPONENT_F32: u32 = 5_126;
const COMPONENT_U32: u32 = 5_125;
const MODE_TRIANGLES: u32 = 4;

fn not_finite(what: &str, node: &str) -> ModelIoError {
    ModelIoError::TooLarge(format!(
        "`{node}`: {what} does not fit in a glTF file (not finite as f32)"
    ))
}

/// Builds the document. `binary` picks `.glb` (one file) over `.gltf` (base64 buffer).
pub(crate) fn export_gltf(
    scene: &Scene,
    binary: bool,
) -> Result<(Vec<u8>, ExportSummary), ModelIoError> {
    let order = scene.walk();
    let index_of: HashMap<NodeId, usize> = order
        .iter()
        .enumerate()
        .map(|(i, &(id, _))| (id, i))
        .collect();
    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut mesh_of: HashMap<u64, usize> = HashMap::new();
    let mut nodes: Vec<Value> = Vec::with_capacity(order.len());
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
            return Err(not_finite("the transform", &node.name));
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
        if let (Some(shared), Some(mesh)) = (node.shared_mesh(), node.mesh()) {
            let slot = match mesh_of.get(&shared.id()) {
                Some(&slot) => slot,
                None => {
                    let positions: Vec<[f32; 3]> = mesh
                        .positions()
                        .iter()
                        .map(|p| p.to_array().map(|v| v as f32))
                        .collect();
                    if positions.iter().flatten().any(|v| !v.is_finite()) {
                        return Err(not_finite("a vertex", &node.name));
                    }
                    let triangles = mesh.triangulate();
                    let (lo, hi) = positions.iter().fold(
                        ([f32::MAX; 3], [f32::MIN; 3]),
                        |(mut lo, mut hi), p| {
                            for k in 0..3 {
                                lo[k] = lo[k].min(p[k]);
                                hi[k] = hi[k].max(p[k]);
                            }
                            (lo, hi)
                        },
                    );
                    let position_view = push_view(
                        &mut bin,
                        &mut views,
                        positions.iter().flatten().flat_map(|v| v.to_le_bytes()),
                        TARGET_ARRAY_BUFFER,
                    );
                    accessors.push(json!({
                        "bufferView": position_view, "componentType": COMPONENT_F32,
                        "count": positions.len(), "type": "VEC3", "min": lo, "max": hi,
                    }));
                    let position_accessor = accessors.len() - 1;
                    let index_view = push_view(
                        &mut bin,
                        &mut views,
                        triangles
                            .iter()
                            .flatten()
                            .flat_map(|v| (v.index() as u32).to_le_bytes()),
                        TARGET_ELEMENT_ARRAY_BUFFER,
                    );
                    accessors.push(json!({
                        "bufferView": index_view, "componentType": COMPONENT_U32,
                        "count": triangles.len() * 3, "type": "SCALAR",
                    }));
                    meshes.push(json!({
                        "name": node.name,
                        "primitives": [{
                            "attributes": {"POSITION": position_accessor},
                            "indices": accessors.len() - 1,
                            "mode": MODE_TRIANGLES,
                        }],
                    }));
                    summary.meshes += 1;
                    summary.faces += triangles.len();
                    mesh_of.insert(shared.id(), meshes.len() - 1);
                    meshes.len() - 1
                }
            };
            entry.insert("mesh".into(), json!(slot));
        }
        nodes.push(Value::Object(entry));
    }
    if meshes.is_empty() {
        return Err(ModelIoError::Empty("export"));
    }
    if bin.len() >= (u32::MAX / 2) as usize {
        return Err(ModelIoError::TooLarge("more than 2 GiB of geometry".into()));
    }

    let roots: Vec<usize> = scene
        .children(None)
        .iter()
        .filter_map(|r| index_of.get(r).copied())
        .collect();
    let mut buffer = json!({ "byteLength": bin.len() });
    if !binary {
        buffer["uri"] = json!(format!(
            "data:application/octet-stream;base64,{}",
            base64::encode(&bin)
        ));
    }
    let document = json!({
        "asset": {"version": "2.0", "generator": "Space3D"},
        "scene": 0,
        "scenes": [{"nodes": roots}],
        "nodes": nodes,
        "meshes": meshes,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [buffer],
    });
    let json_bytes = serde_json::to_vec(&document)
        .map_err(|e| ModelIoError::TooLarge(format!("cannot write the JSON: {e}")))?;
    let bytes = if binary {
        glb(&json_bytes, &bin)
    } else {
        json_bytes
    };
    Ok((bytes, summary))
}

/// Appends `data` to the buffer (4-byte aligned) and declares a view of it; returns its index.
fn push_view(
    bin: &mut Vec<u8>,
    views: &mut Vec<Value>,
    data: impl Iterator<Item = u8>,
    target: u32,
) -> usize {
    let offset = bin.len();
    bin.extend(data);
    views.push(json!({
        "buffer": 0, "byteOffset": offset, "byteLength": bin.len() - offset, "target": target,
    }));
    // Every view holds 4-byte values, so the next one starts aligned.
    views.len() - 1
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
