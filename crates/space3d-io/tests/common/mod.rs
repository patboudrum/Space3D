//! Helpers shared by the model I/O tests.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use space3d_core::{AddNode, History, NodeId, NodeKind, Scene, Transform};

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("space3d-models-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn path(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn add(
    scene: &mut Scene,
    history: &mut History,
    name: &str,
    kind: NodeKind,
    parent: Option<NodeId>,
    transform: Transform,
) -> NodeId {
    let id = scene.allocate_id();
    history
        .execute(
            scene,
            AddNode::new(id, name, kind)
                .under(parent)
                .with_transform(transform),
        )
        .unwrap();
    id
}

pub fn f32s(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// A GLB made by hand: `document` gets its `buffers` entry added.
pub fn write_glb(path: &Path, mut document: Value, bin: &[u8]) {
    document["buffers"] = json!([{"byteLength": bin.len()}]);
    let mut json = serde_json::to_vec(&document).unwrap();
    json.resize(json.len().div_ceil(4) * 4, b' ');
    let mut bin = bin.to_vec();
    bin.resize(bin.len().div_ceil(4) * 4, 0);
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::new();
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(&json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(&bin);
    std::fs::write(path, out).unwrap();
}

/// One primitive over a unit quad (4 vertices), drawn with `mode` and `indices` (u16).
pub fn quad_doc(mode: u32, indices: &[u16]) -> (Value, Vec<u8>) {
    let mut bin = f32s(&[0., 0., 0., 1., 0., 0., 1., 1., 0., 0., 1., 0.]);
    let index_offset = bin.len();
    for i in indices {
        bin.extend(i.to_le_bytes());
    }
    let mut primitive = json!({"attributes": {"POSITION": 0}, "mode": mode});
    let mut accessors = vec![json!({
        "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
        "min": [0, 0, 0], "max": [1, 1, 0],
    })];
    let mut views = vec![json!({"buffer": 0, "byteOffset": 0, "byteLength": 48})];
    if !indices.is_empty() {
        primitive["indices"] = json!(1);
        accessors.push(json!({
            "bufferView": 1, "componentType": 5123, "count": indices.len(), "type": "SCALAR",
        }));
        views.push(
            json!({"buffer": 0, "byteOffset": index_offset, "byteLength": indices.len() * 2}),
        );
    }
    let doc = json!({
        "asset": {"version": "2.0"},
        "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [primitive]}],
        "accessors": accessors, "bufferViews": views,
    });
    (doc, bin)
}
