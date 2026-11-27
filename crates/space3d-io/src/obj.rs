//! Wavefront OBJ reading and writing.
//!
//! Written by hand rather than through a crate so polygons stay polygons (no forced
//! triangulation) and numbers round-trip exactly (Rust prints the shortest text that reads back
//! as the same `f64`). Export writes the geometry plus flat normals (`vn`), triplanar UVs (`vt`)
//! and the materials (`usemtl`, with a `.mtl` next to the file, see `mtl`, and the base colour
//! pictures as PNGs next to it, see `obj_texture`). Import reads the geometry, the texture
//! coordinates, the materials and their pictures; normals, lines and points are ignored.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use glam::{DMat3, DMat4, DVec3};
use space3d_core::{ImportedNode, MAX_MATERIALS, Material, Scene, Transform};

use crate::build::{Normal, Uv, build_mesh_with_corners};
use crate::exchange::{
    ExportSummary, ImportSummary, ImportedModel, MAX_IMPORTED_FACES, ModelIoError, ModelLimit,
};
use crate::gltf_material::assign;
use crate::model_problem::ModelProblem;
use crate::mtl::{self, Defined};
use crate::obj_library::{Library, line_name};
use crate::obj_mtllib::read_libraries;
use crate::obj_normal::{corner_normal, parse_vn, write_normals};
use crate::obj_texture;
use crate::obj_uv::{corner_uv, parse_vt};

/// One OBJ object being read.
#[derive(Default)]
struct Object {
    name: String,
    faces: Vec<Vec<u32>>,
    /// For each face, the UV of each corner (`[0, 0]` where the corner names none).
    uvs: Vec<Vec<Uv>>,
    /// Some corner named a UV, so `uvs` means something.
    has_uvs: bool,
    /// For each face, the normal of each corner (zero where the corner names none).
    normals: Vec<Vec<Normal>>,
    /// Some corner named a normal, so `normals` means something.
    has_normals: bool,
    /// For each face, the `usemtl` name that was in force (a position in the names used).
    materials: Vec<Option<usize>>,
}

/// Parses an OBJ document. `fallback_name` names the objects that have no `o` / `g` line.
pub(crate) fn import_obj(
    path: &Path,
    text: &str,
    fallback_name: &str,
) -> Result<ImportedModel, ModelIoError> {
    let mut positions: Vec<DVec3> = Vec::new();
    let mut tex_coords: Vec<Uv> = Vec::new();
    let mut vertex_normals: Vec<Normal> = Vec::new();
    let mut objects: Vec<Object> = Vec::new();
    let mut face_total = 0usize;
    let mut defs = Defined::default();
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
            "vt" => {
                if tex_coords.len() >= u32::MAX as usize / 2 {
                    return Err(ModelIoError::TooLarge(ModelLimit::Vertices));
                }
                // An unreadable one keeps its place (corners count `vt` lines) but shows nothing.
                tex_coords.push(parse_vt(rest).unwrap_or([0.0; 2]));
            }
            "vn" => {
                if vertex_normals.len() >= u32::MAX as usize / 2 {
                    return Err(ModelIoError::TooLarge(ModelLimit::Vertices));
                }
                // Like `vt`: an unreadable one keeps its place and says nothing.
                vertex_normals.push(parse_vn(rest).unwrap_or([0.0; 3]));
            }
            "o" | "g" => {
                let name = rest.trim();
                // A name line right after another one renames the (still empty) object.
                match objects.last_mut() {
                    Some(last) if last.faces.is_empty() => last.name = name.to_owned(),
                    _ => objects.push(Object {
                        name: name.to_owned(),
                        ..Object::default()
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
                let mut face_uvs = Vec::new();
                let mut face_normals = Vec::new();
                let mut named_uv = false;
                let mut named_normal = false;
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
                    let uv = corner_uv(corner, &tex_coords);
                    named_uv |= uv.is_some();
                    face_uvs.push(uv.unwrap_or([0.0; 2]));
                    let normal = corner_normal(corner, &vertex_normals);
                    named_normal |= normal.is_some();
                    face_normals.push(normal.unwrap_or([0.0; 3]));
                }
                if face.len() < 3 {
                    return Err(err(|line| ModelProblem::ObjFaceTooShort { line }));
                }
                face_total += 1;
                if face_total > MAX_IMPORTED_FACES {
                    return Err(ModelIoError::TooLarge(ModelLimit::Faces));
                }
                if objects.is_empty() {
                    objects.push(Object::default());
                }
                if let Some(object) = objects.last_mut() {
                    object.faces.push(face);
                    object.uvs.push(face_uvs);
                    object.has_uvs |= named_uv;
                    object.normals.push(face_normals);
                    object.has_normals |= named_normal;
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
    let mut base_maps: Vec<Option<usize>> = Vec::new();
    let mut pictures = obj_texture::Pictures::default();
    let slots: Vec<Option<usize>> = used
        .iter()
        .map(|name| {
            let found = defs.materials.get(name);
            summary.unresolved_materials += usize::from(found.is_none());
            found.map(|m| {
                materials.push(m.clone());
                let map = defs.base_maps.get(name).and_then(|r| pictures.load(r));
                summary.skipped_images +=
                    usize::from(map.is_none() && defs.base_maps.contains_key(name));
                base_maps.push(map);
                materials.len() - 1
            })
        })
        .collect();
    summary.materials = materials.len();
    summary.images = pictures.images.len();
    let mut roots = Vec::new();
    for Object {
        name,
        faces,
        uvs,
        has_uvs,
        normals,
        has_normals,
        materials: used_by_face,
    } in &objects
    {
        let built = build_mesh_with_corners(
            &positions,
            faces,
            has_uvs.then_some(uvs.as_slice()),
            has_normals.then_some(normals.as_slice()),
        )?;
        summary.dropped_faces += built.dropped;
        let Some(mesh) = built.mesh else { continue };
        summary.meshes += 1;
        summary.uv_meshes += usize::from(mesh.has_corner_uvs());
        summary.normal_meshes += usize::from(mesh.has_corner_normals());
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
        images: pictures.images,
        base_maps,
        camera: None,
        summary,
    })
}

/// What `export_obj` produced.
pub(crate) struct ObjExport {
    /// The `.obj` text.
    pub obj: String,
    /// The `.mtl` text, when any face has a material.
    pub mtl: Option<String>,
    /// The picture files to write next to the `.mtl`: name and PNG bytes.
    pub pictures: Vec<(String, Vec<u8>)>,
    pub summary: ExportSummary,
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
        // The flat mesh lists each face's corners in order: UVs and, if stored, normals per corner.
        let flat = mesh.flat_mesh();
        if !flat.uvs.iter().flatten().all(|v| v.is_finite()) {
            return Err(ModelIoError::NotFinite {
                node: Some(node.name.clone()),
            });
        }
        for &[u, v] in &flat.uvs {
            let _ = writeln!(body, "vt {u} {v}");
        }
        let linear = DMat3::from_mat4(world);
        let (face_lines, written) = write_normals(
            &mut body,
            mesh,
            &flat,
            linear.inverse().transpose(),
            vn_offset,
        );
        let per_corner = flat.custom_normals;
        vn_offset += written;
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
            let mut corners: Vec<(usize, usize, usize)> = mesh
                .face_vertices(face)
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let vn = if per_corner { normal + i } else { normal };
                    (v_offset + v.index(), vt_offset + first_corner + i, vn)
                })
                .collect();
            if flip {
                corners.reverse();
            }
            body.push('f');
            for (v, vt, vn) in corners {
                let _ = write!(body, " {v}/{vt}/{vn}");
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
    let mut pictures = Vec::new();
    let mtl = if library.order.is_empty() {
        None
    } else {
        let _ = writeln!(obj, "mtllib {mtl_name}");
        let used: Vec<(String, &Material)> = library
            .order
            .iter()
            .filter_map(|&id| Some((library.names.get(&id)?.clone(), scene.material(id)?)))
            .collect();
        let prefix = mtl_name.strip_suffix(".mtl").unwrap_or(mtl_name);
        let materials: Vec<&Material> = used.iter().map(|(_, m)| *m).collect();
        let written = obj_texture::plan(scene, prefix, &materials)?;
        let entries: Vec<mtl::Entry> = used
            .into_iter()
            .zip(written.files)
            .map(|((name, material), map)| mtl::Entry {
                name,
                material,
                map,
            })
            .collect();
        pictures = written.pngs;
        summary.images = pictures.len();
        Some(mtl::write(&entries))
    };
    obj.push_str(&body);
    Ok(ObjExport {
        obj,
        mtl,
        pictures,
        summary,
    })
}
