//! Wavefront OBJ reading and writing.
//!
//! Written by hand rather than through a crate so polygons stay polygons (no forced
//! triangulation) and numbers round-trip exactly (Rust prints the shortest text that reads back
//! as the same `f64`). Export writes the geometry plus flat normals (`vn`), triplanar UVs (`vt`)
//! and the materials (`usemtl`, with a `.mtl` next to the file, see `mtl`). Import reads the
//! geometry and the materials; normals, texture coordinates, lines and points are ignored (the
//! mesh does not store them).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Component, Path};
use std::sync::Arc;

use glam::{DMat3, DMat4, DVec3};
use space3d_core::{ImportedNode, MAX_MATERIALS, Material, MaterialId, Scene, Transform};

use crate::exchange::{
    ExportSummary, ImportSummary, ImportedModel, MAX_IMPORTED_FACES, ModelIoError, ModelLimit,
    build_mesh,
};
use crate::gltf_material::assign;
use crate::model_problem::ModelProblem;
use crate::mtl;

/// Largest `.mtl` read (a hostile file cannot exhaust memory).
const MAX_MTL_BYTES: u64 = 16 * 1024 * 1024;
/// Most `mtllib` lines honoured in one file.
const MAX_LIBRARIES: usize = 8;

/// One OBJ object being read.
struct Object {
    name: String,
    faces: Vec<Vec<u32>>,
    /// For each face, the `usemtl` name that was in force (a position in the names used).
    materials: Vec<Option<usize>>,
}

/// Reads `.mtl` files named by an `mtllib` line into `defs`. A name must be a relative path that
/// stays inside the OBJ's folder (a hostile file cannot make us open anything else), and what is
/// not found or not a regular file is skipped: the objects just arrive without that material.
fn read_libraries(obj: &Path, rest: &str, defs: &mut HashMap<String, Material>, loads: &mut usize) {
    let whole = rest.trim();
    // A name may hold spaces; failing that the line is a list of names.
    let mut candidates = vec![whole];
    candidates.extend(whole.split_whitespace().filter(|_| whole.contains(' ')));
    let dir = obj.parent().unwrap_or(Path::new(""));
    for name in candidates {
        let relative = Path::new(name);
        let safe = !name.is_empty()
            && relative
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
        if !safe || *loads >= MAX_LIBRARIES {
            continue;
        }
        let file = dir.join(relative);
        let regular =
            std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= MAX_MTL_BYTES);
        if !regular {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&file) {
            *loads += 1;
            mtl::parse(&String::from_utf8_lossy(&bytes), defs);
            if name == whole {
                return;
            }
        }
    }
}

/// Parses an OBJ document. `fallback_name` names the objects that have no `o` / `g` line.
pub(crate) fn import_obj(
    path: &Path,
    text: &str,
    fallback_name: &str,
) -> Result<ImportedModel, ModelIoError> {
    let mut positions: Vec<DVec3> = Vec::new();
    let mut objects: Vec<Object> = Vec::new();
    let mut face_total = 0usize;
    let mut defs: HashMap<String, Material> = HashMap::new();
    let mut loads = 0usize;
    let mut used: Vec<String> = Vec::new();
    let mut current: Option<usize> = None;
    for (number, line) in text.lines().enumerate() {
        let line_no = number + 1;
        let err =
            |problem: fn(usize) -> ModelProblem| ModelIoError::invalid(path, problem(line_no));
        let line = line.trim();
        let (keyword, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match keyword {
            "v" => {
                let mut it = rest.split_whitespace().map(str::parse::<f64>);
                let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z))) = (it.next(), it.next(), it.next())
                else {
                    return Err(err(|line| ModelProblem::ObjVertex { line }));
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
                    Some(last) if last.faces.is_empty() => last.name = name.to_owned(),
                    _ => objects.push(Object {
                        name: name.to_owned(),
                        faces: Vec::new(),
                        materials: Vec::new(),
                    }),
                }
            }
            "mtllib" => read_libraries(path, rest, &mut defs, &mut loads),
            "usemtl" => {
                let name = rest.trim();
                current = if name.is_empty() || name == mtl::NO_MATERIAL {
                    None
                } else if let Some(i) = used.iter().position(|u| u == name) {
                    Some(i)
                } else if used.len() < MAX_MATERIALS {
                    used.push(name.to_owned());
                    Some(used.len() - 1)
                } else {
                    None
                };
            }
            "f" => {
                let mut face = Vec::new();
                for corner in rest.split_whitespace() {
                    let raw = corner.split('/').next().unwrap_or("");
                    let index: i64 = raw
                        .parse()
                        .map_err(|_| err(|line| ModelProblem::ObjFaceIndex { line }))?;
                    let resolved = if index > 0 {
                        index - 1
                    } else if index < 0 {
                        positions.len() as i64 + index
                    } else {
                        return Err(err(|line| ModelProblem::ObjFaceIndexZero { line }));
                    };
                    if resolved < 0 || resolved as usize >= positions.len() {
                        return Err(err(|line| ModelProblem::ObjFaceUndefinedVertex { line }));
                    }
                    face.push(resolved as u32);
                }
                if face.len() < 3 {
                    return Err(err(|line| ModelProblem::ObjFaceTooShort { line }));
                }
                face_total += 1;
                if face_total > MAX_IMPORTED_FACES {
                    return Err(ModelIoError::TooLarge(ModelLimit::Faces));
                }
                if objects.is_empty() {
                    objects.push(Object {
                        name: String::new(),
                        faces: Vec::new(),
                        materials: Vec::new(),
                    });
                }
                if let Some(object) = objects.last_mut() {
                    object.faces.push(face);
                    object.materials.push(current);
                }
            }
            _ => {}
        }
    }

    let mut summary = ImportSummary::default();
    // The materials `usemtl` named, in order of first use; the ones no library defines are left
    // out (their faces get the default look) and counted.
    let mut materials: Vec<Material> = Vec::new();
    let slots: Vec<Option<usize>> = used
        .iter()
        .map(|name| {
            let found = defs.get(name);
            summary.unresolved_materials += usize::from(found.is_none());
            found.map(|m| {
                materials.push(m.clone());
                materials.len() - 1
            })
        })
        .collect();
    summary.materials = materials.len();
    let mut roots = Vec::new();
    for Object {
        name,
        faces,
        materials: used_by_face,
    } in &objects
    {
        let built = build_mesh(&positions, faces)?;
        summary.dropped_faces += built.dropped;
        let Some(mesh) = built.mesh else { continue };
        summary.meshes += 1;
        summary.faces += mesh.face_count();
        summary.repaired_meshes += usize::from(built.repaired);
        summary.split_meshes += usize::from(built.split);
        let name = if name.is_empty() { fallback_name } else { name };
        let per_face: Vec<Option<usize>> = built
            .kept
            .iter()
            .map(|&polygon| used_by_face[polygon].and_then(|u| slots[u]))
            .collect();
        let (material, face_materials) = assign(&per_face);
        roots.push(ImportedNode {
            name: name.to_owned(),
            transform: Transform::IDENTITY,
            mesh: Some(Arc::new(mesh)),
            material,
            face_materials,
            light: None,
            children: Vec::new(),
        });
    }
    if roots.is_empty() {
        return Err(ModelIoError::NothingToImport);
    }
    summary.nodes = roots.len();
    Ok(ImportedModel {
        roots,
        materials,
        camera: None,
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

/// What `export_obj` produced.
pub(crate) struct ObjExport {
    /// The `.obj` text.
    pub obj: String,
    /// The `.mtl` text, when any face has a material.
    pub mtl: Option<String>,
    pub summary: ExportSummary,
}

/// The materials written so far, under names that are unique and free of spaces.
#[derive(Default)]
struct Library {
    names: HashMap<MaterialId, String>,
    taken: HashSet<String>,
    order: Vec<MaterialId>,
}

impl Library {
    /// The name of material `id` in the library, adding it the first time. `None` if the scene
    /// has no such material.
    fn name(&mut self, scene: &Scene, id: MaterialId) -> Option<&str> {
        if !self.names.contains_key(&id) {
            let base = mtl::token(&scene.material(id)?.name);
            let mut name = base.clone();
            let mut n = 1;
            while name == mtl::NO_MATERIAL || !self.taken.insert(name.clone()) {
                n += 1;
                name = format!("{base}_{n}");
            }
            self.names.insert(id, name);
            self.order.push(id);
        }
        self.names.get(&id).map(String::as_str)
    }
}

/// Writes every mesh of the scene as one OBJ object, with its world transform applied (OBJ has no
/// hierarchy). Modifiers are included: the mesh written is the one shown. Each face carries the
/// material it shows (`usemtl`), a flat normal and one UV per corner. `mtl_name` is the file name
/// the `mtllib` line gives to the library.
pub(crate) fn export_obj(scene: &Scene, mtl_name: &str) -> Result<ObjExport, ModelIoError> {
    let mut body = String::new();
    let mut summary = ExportSummary::default();
    let mut library = Library::default();
    // The `usemtl` in force; the OBJ starts with none.
    let mut current: Option<String> = None;
    // OBJ indices start at 1; positions, UVs and normals are counted apart.
    let (mut v_offset, mut vt_offset, mut vn_offset) = (1usize, 1usize, 1usize);
    for (id, _) in scene.walk() {
        let Some(node) = scene.node(id) else { continue };
        let (Some(mesh), Some(world)) = (node.mesh(), scene.world_matrix(id)) else {
            continue;
        };
        let _ = writeln!(body, "o {}", line_name(&node.name));
        let world: DMat4 = world;
        for &p in mesh.positions() {
            let p = world.transform_point3(p);
            if !p.is_finite() {
                return Err(ModelIoError::NotFinite {
                    node: Some(node.name.clone()),
                });
            }
            let _ = writeln!(body, "v {} {} {}", p.x, p.y, p.z);
        }
        // The flat mesh lists each face's corners in order: UVs per corner, normal per face.
        let flat = mesh.flat_mesh();
        if !flat.uvs.iter().flatten().all(|v| v.is_finite()) {
            return Err(ModelIoError::NotFinite {
                node: Some(node.name.clone()),
            });
        }
        for &[u, v] in &flat.uvs {
            let _ = writeln!(body, "vt {u} {v}");
        }
        // A normal is carried by the inverse transpose; a mirroring transform keeps it outward
        // (the winding is turned back below), a collapsed one has no direction: any will do.
        let linear = DMat3::from_mat4(world);
        let normal_matrix = linear.inverse().transpose();
        let mut corner = 0usize;
        let mut face_lines = Vec::with_capacity(mesh.face_count());
        for (k, face) in mesh.faces().enumerate() {
            let count = mesh.face_vertices(face).len();
            let n = flat.normals[corner];
            let n = (normal_matrix * DVec3::new(n[0].into(), n[1].into(), n[2].into()))
                .normalize_or_zero();
            let n = if n.is_finite() && n != DVec3::ZERO {
                n
            } else {
                DVec3::Z
            };
            let _ = writeln!(body, "vn {} {} {}", n.x as f32, n.y as f32, n.z as f32);
            face_lines.push((face, corner, vn_offset + k));
            corner += count;
        }
        vn_offset += face_lines.len();
        // A mirroring transform turns the faces inside out: wind them back.
        let flip = world.determinant() < 0.0;
        for (face, first_corner, normal) in face_lines {
            let shown = node
                .base_face(face.index() as u32)
                .map_or(node.material, |base| node.material_of_face(base));
            let name = shown
                .and_then(|m| library.name(scene, m))
                .map(str::to_owned);
            if name != current {
                let _ = writeln!(
                    body,
                    "usemtl {}",
                    name.as_deref().unwrap_or(mtl::NO_MATERIAL)
                );
                current = name;
            }
            let mut corners: Vec<(usize, usize)> = mesh
                .face_vertices(face)
                .iter()
                .enumerate()
                .map(|(i, v)| (v_offset + v.index(), vt_offset + first_corner + i))
                .collect();
            if flip {
                corners.reverse();
            }
            body.push('f');
            for (v, vt) in corners {
                let _ = write!(body, " {v}/{vt}/{normal}");
            }
            body.push('\n');
        }
        v_offset += mesh.vertex_count();
        vt_offset += flat.uvs.len();
        summary.meshes += 1;
        summary.faces += mesh.face_count();
    }
    if summary.meshes == 0 {
        return Err(ModelIoError::NothingToExport);
    }
    let mut obj = String::from("# Space3D\n");
    let mtl = (!library.order.is_empty()).then(|| {
        let _ = writeln!(obj, "mtllib {mtl_name}");
        let entries: Vec<(String, &Material)> = library
            .order
            .iter()
            .filter_map(|&id| Some((library.names.get(&id)?.clone(), scene.material(id)?)))
            .collect();
        mtl::write(&entries)
    });
    obj.push_str(&body);
    Ok(ObjExport { obj, mtl, summary })
}
