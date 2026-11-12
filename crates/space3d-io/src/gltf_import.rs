//! glTF 2.0 reading (`.glb`, `.gltf`) on top of the `gltf` crate.
//!
//! The node hierarchy and local transforms are kept. The triangles of all the primitives of a
//! glTF mesh are merged into one mesh whose equal positions are welded (glTF duplicates vertices
//! wherever normals or UVs differ). Materials, UVs, normals, skins, animations, cameras and
//! lights are ignored: they come with later phases.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use glam::{DQuat, DVec3};
use gltf::buffer::Source;
use gltf::mesh::Mode;
use space3d_core::{HalfEdgeMesh, ImportedNode, Transform};

use crate::base64;
use crate::exchange::{
    ImportSummary, ImportedModel, MAX_IMPORTED_FACES, ModelIoError, build_mesh, read_limited,
};

/// Deepest node hierarchy followed.
const MAX_DEPTH: usize = 256;

/// A glTF mesh once converted: the geometry and what building it noticed.
struct Converted {
    mesh: Option<HalfEdgeMesh>,
    split: bool,
    dropped: usize,
}

struct Importer<'a> {
    path: &'a Path,
    fallback_name: &'a str,
    buffers: Vec<Vec<u8>>,
    converted: HashMap<usize, Option<Converted>>,
    visited: Vec<bool>,
    triangles: usize,
    summary: ImportSummary,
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
    .unwrap_or_else(|_| {
        Err(ModelIoError::invalid(
            path,
            "the glTF reader failed on this file",
        ))
    })
}

fn import(path: &Path, bytes: &[u8], fallback_name: &str) -> Result<ImportedModel, ModelIoError> {
    let parsed =
        gltf::Gltf::from_slice(bytes).map_err(|e| ModelIoError::invalid(path, e.to_string()))?;
    let buffers = load_buffers(path, &parsed)?;
    let document = &parsed.document;
    let mut importer = Importer {
        path,
        fallback_name,
        buffers,
        converted: HashMap::new(),
        visited: vec![false; document.nodes().len()],
        triangles: 0,
        summary: ImportSummary::default(),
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
        if let Some(imported) = importer.node(&node, 0)? {
            roots.push(imported);
        }
    }
    if importer.summary.meshes == 0 {
        return Err(ModelIoError::Empty("import"));
    }
    Ok(ImportedModel {
        roots,
        summary: importer.summary,
    })
}

impl Importer<'_> {
    fn node(
        &mut self,
        node: &gltf::Node,
        depth: usize,
    ) -> Result<Option<ImportedNode>, ModelIoError> {
        if depth > MAX_DEPTH {
            return Err(ModelIoError::invalid(self.path, "node hierarchy too deep"));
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
                "a node transform is not finite",
            ));
        }
        let mut name = node.name().unwrap_or("").to_owned();
        let mut mesh = None;
        if let Some(source) = node.mesh() {
            if name.is_empty() {
                name = source.name().unwrap_or("").to_owned();
            }
            mesh = self.mesh(&source)?;
        }
        if name.is_empty() {
            name = self.fallback_name.to_owned();
        }
        let mut children = Vec::new();
        for child in node.children() {
            if let Some(imported) = self.node(&child, depth + 1)? {
                children.push(imported);
            }
        }
        self.summary.nodes += 1;
        Ok(Some(ImportedNode {
            name,
            transform,
            mesh,
            children,
        }))
    }

    /// The mesh of a glTF mesh (converted once, then copied for every node that uses it).
    fn mesh(&mut self, source: &gltf::Mesh) -> Result<Option<HalfEdgeMesh>, ModelIoError> {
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
        self.summary.meshes += 1;
        self.summary.faces += mesh.face_count();
        self.summary.split_meshes += usize::from(converted.split);
        self.summary.dropped_faces += converted.dropped;
        Ok(Some(mesh))
    }

    fn convert(&mut self, source: &gltf::Mesh) -> Result<Option<Converted>, ModelIoError> {
        let mut positions: Vec<DVec3> = Vec::new();
        let mut polygons: Vec<Vec<u32>> = Vec::new();
        for primitive in source.primitives() {
            let reader = primitive.reader(|b| self.buffers.get(b.index()).map(Vec::as_slice));
            let Some(read) = reader.read_positions() else {
                continue;
            };
            let base = positions.len();
            positions.extend(read.map(|p| DVec3::from_array(p.map(f64::from))));
            let count = positions.len() - base;
            let indices: Vec<u32> = match reader.read_indices() {
                Some(indices) => indices.into_u32().collect(),
                None => (0..count as u32).collect(),
            };
            if indices.iter().any(|&i| i as usize >= count) {
                return Err(ModelIoError::invalid(self.path, "an index is out of range"));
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
                return Err(ModelIoError::TooLarge("too many triangles".into()));
            }
            polygons.extend(triangles.into_iter().map(Vec::from));
        }
        if polygons.is_empty() {
            return Ok(None);
        }
        let built = build_mesh(&positions, &polygons, self.path)?;
        Ok(Some(Converted {
            mesh: built.mesh,
            split: built.split,
            dropped: built.dropped,
        }))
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
                .ok_or_else(|| ModelIoError::invalid(path, "the binary chunk is missing"))?,
            Source::Uri(uri) => match uri.strip_prefix("data:") {
                Some(rest) => {
                    let (_, payload) = rest.split_once(";base64,").ok_or_else(|| {
                        ModelIoError::invalid(path, "only base64 data URIs are supported")
                    })?;
                    base64::decode(payload)
                        .ok_or_else(|| ModelIoError::invalid(path, "bad base64 in a data URI"))?
                }
                None => read_limited(&sibling(path, uri)?)?,
            },
        };
        if data.len() < buffer.length() {
            return Err(ModelIoError::invalid(
                path,
                format!("buffer {} is shorter than declared", buffer.index()),
            ));
        }
        out.push(data);
    }
    Ok(out)
}

/// The file a relative URI names, next to the document. Anything that could leave that folder
/// (absolute paths, `..`, drive letters, URL schemes) is refused.
fn sibling(path: &Path, uri: &str) -> Result<PathBuf, ModelIoError> {
    let decoded = percent_decode(uri)
        .ok_or_else(|| ModelIoError::invalid(path, format!("bad buffer URI `{uri}`")))?;
    let relative = Path::new(&decoded);
    let plain = !decoded.contains(['\\', ':', '\0'])
        && relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if !plain || decoded.is_empty() {
        return Err(ModelIoError::invalid(
            path,
            format!("buffer URI `{uri}` must be a plain relative path"),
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
