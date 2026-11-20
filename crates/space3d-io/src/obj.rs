//! Wavefront OBJ reading and writing.
//!
//! Written by hand rather than through a crate so polygons stay polygons (no forced
//! triangulation) and numbers round-trip exactly (Rust prints the shortest text that reads back
//! as the same `f64`). Only geometry is handled: normals, texture coordinates, materials, lines
//! and points are ignored on import.

use std::fmt::Write as _;
use std::path::Path;

use glam::{DMat4, DVec3};
use space3d_core::{ImportedNode, Scene, Transform};

use crate::exchange::{
    ExportSummary, ImportSummary, ImportedModel, MAX_IMPORTED_FACES, ModelIoError, ModelLimit,
    build_mesh,
};

/// Parses an OBJ document. `fallback_name` names the objects that have no `o` / `g` line.
pub(crate) fn import_obj(
    path: &Path,
    text: &str,
    fallback_name: &str,
) -> Result<ImportedModel, ModelIoError> {
    let mut positions: Vec<DVec3> = Vec::new();
    let mut objects: Vec<(String, Vec<Vec<u32>>)> = Vec::new();
    let mut face_total = 0usize;
    for (number, line) in text.lines().enumerate() {
        let err = |what: &str| ModelIoError::invalid(path, format!("line {}: {what}", number + 1));
        let line = line.trim();
        let (keyword, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match keyword {
            "v" => {
                let mut it = rest.split_whitespace().map(str::parse::<f64>);
                let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z))) = (it.next(), it.next(), it.next())
                else {
                    return Err(err("a vertex needs three numbers"));
                };
                if positions.len() >= u32::MAX as usize / 2 {
                    return Err(ModelIoError::TooLarge(ModelLimit::Vertices));
                }
                positions.push(DVec3::new(x, y, z));
            }
            "o" | "g" => {
                let name = rest.trim();
                // A name line right after another one renames the (still empty) object.
                match objects.last_mut() {
                    Some((current, faces)) if faces.is_empty() => *current = name.to_owned(),
                    _ => objects.push((name.to_owned(), Vec::new())),
                }
            }
            "f" => {
                let mut face = Vec::new();
                for corner in rest.split_whitespace() {
                    let raw = corner.split('/').next().unwrap_or("");
                    let index: i64 = raw.parse().map_err(|_| err("bad face index"))?;
                    let resolved = if index > 0 {
                        index - 1
                    } else if index < 0 {
                        positions.len() as i64 + index
                    } else {
                        return Err(err("face index 0 does not exist"));
                    };
                    if resolved < 0 || resolved as usize >= positions.len() {
                        return Err(err("face refers to a vertex that is not defined yet"));
                    }
                    face.push(resolved as u32);
                }
                if face.len() < 3 {
                    return Err(err("a face needs at least three vertices"));
                }
                face_total += 1;
                if face_total > MAX_IMPORTED_FACES {
                    return Err(ModelIoError::TooLarge(ModelLimit::Faces));
                }
                if objects.is_empty() {
                    objects.push((String::new(), Vec::new()));
                }
                if let Some((_, faces)) = objects.last_mut() {
                    faces.push(face);
                }
            }
            _ => {}
        }
    }

    let mut summary = ImportSummary::default();
    let mut roots = Vec::new();
    for (name, faces) in &objects {
        let built = build_mesh(&positions, faces)?;
        summary.dropped_faces += built.dropped;
        let Some(mesh) = built.mesh else { continue };
        summary.meshes += 1;
        summary.faces += mesh.face_count();
        summary.split_meshes += usize::from(built.split);
        let name = if name.is_empty() { fallback_name } else { name };
        roots.push(ImportedNode {
            name: name.to_owned(),
            transform: Transform::IDENTITY,
            mesh: Some(mesh),
            material: None,
            face_materials: Vec::new(),
            children: Vec::new(),
        });
    }
    if roots.is_empty() {
        return Err(ModelIoError::NothingToImport);
    }
    summary.nodes = roots.len();
    Ok(ImportedModel {
        roots,
        materials: Vec::new(),
        summary,
    })
}

/// A name that fits on one OBJ line.
fn line_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() { '_' } else { c })
        .collect();
    let clean = clean.trim();
    if clean.is_empty() { "Object" } else { clean }.to_owned()
}

/// Writes every mesh of the scene as one OBJ object, with its world transform applied (OBJ has no
/// hierarchy). Modifiers are included: the mesh written is the one shown.
pub(crate) fn export_obj(scene: &Scene) -> Result<(String, ExportSummary), ModelIoError> {
    let mut out = String::from("# Space3D\n");
    let mut summary = ExportSummary::default();
    let mut offset = 1usize; // OBJ indices start at 1
    for (id, _) in scene.walk() {
        let Some(node) = scene.node(id) else { continue };
        let (Some(mesh), Some(world)) = (node.mesh(), scene.world_matrix(id)) else {
            continue;
        };
        let _ = writeln!(out, "o {}", line_name(&node.name));
        let world: DMat4 = world;
        for &p in mesh.positions() {
            let p = world.transform_point3(p);
            if !p.is_finite() {
                return Err(ModelIoError::NotFinite {
                    node: Some(node.name.clone()),
                });
            }
            let _ = writeln!(out, "v {} {} {}", p.x, p.y, p.z);
        }
        // A mirroring transform turns the faces inside out: wind them back.
        let flip = world.determinant() < 0.0;
        for face in mesh.faces() {
            let mut vertices: Vec<usize> = mesh
                .face_vertices(face)
                .iter()
                .map(|v| offset + v.index())
                .collect();
            if flip {
                vertices.reverse();
            }
            out.push('f');
            for v in vertices {
                let _ = write!(out, " {v}");
            }
            out.push('\n');
        }
        offset += mesh.vertex_count();
        summary.meshes += 1;
        summary.faces += mesh.face_count();
    }
    if summary.meshes == 0 {
        return Err(ModelIoError::NothingToExport);
    }
    Ok((out, summary))
}
