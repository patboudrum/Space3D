//! Texture coordinates in model files: kept on import (OBJ `vt`, glTF `TEXCOORD_0`), through
//! welding and repair, and written back on export.

mod common;

use common::{TempDir, f32s, quad_doc, write_glb};
use glam::DVec3;
use serde_json::json;
use space3d_core::{HalfEdgeMesh, History, ImportNodes, Scene};
use space3d_io::{export_model, import_model};

/// Every corner of every face as (position, stored UV), faces one after the other.
fn corners(mesh: &HalfEdgeMesh) -> Vec<(DVec3, [f32; 2])> {
    mesh.faces()
        .flat_map(|f| mesh.face_halfedges(f))
        .map(|h| {
            (
                mesh.position(mesh.origin(h)),
                mesh.corner_uv(h).expect("the mesh has UVs"),
            )
        })
        .collect()
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

fn only_mesh(model: &space3d_io::ImportedModel) -> &HalfEdgeMesh {
    model.roots[0].mesh.as_ref().unwrap()
}

fn scene_of(model: space3d_io::ImportedModel) -> Scene {
    let mut scene = Scene::new();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    History::default().execute(&mut scene, command).unwrap();
    scene
}

#[test]
fn an_obj_keeps_the_uv_of_each_corner() {
    let dir = TempDir::new("obj-uv");
    let path = dir.path("quad.obj");
    // Two triangles sharing an edge, with a different UV on each side of it.
    std::fs::write(
        &path,
        "v 0 0 0\nv 2 0 0\nv 2 3 0\nv 0 3 0\n\
         vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nvt 0.5 0.5\nvt 0.9 0.1\n\
         f 1/1 2/2 3/3\nf 1/5 3/6 4/4\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.uv_meshes, 1);
    let mesh = only_mesh(&model);
    let want = |x: f64, y: f64| -> Vec<[f32; 2]> {
        corners(mesh)
            .into_iter()
            .filter(|(p, _)| p.x == x && p.y == y)
            .map(|c| c.1)
            .collect()
    };
    assert_eq!(
        want(0.0, 0.0),
        vec![[0.0, 0.0], [0.5, 0.5]],
        "welded, not merged"
    );
    assert_eq!(want(2.0, 3.0), vec![[1.0, 1.0], [0.9, 0.1]]);
    assert_eq!(want(2.0, 0.0), vec![[1.0, 0.0]]);
    assert_eq!(want(0.0, 3.0), vec![[0.0, 1.0]]);
    // The viewport and the exporters read them through the flat mesh.
    assert_eq!(
        mesh.flat_mesh().uvs,
        corners(mesh).into_iter().map(|c| c.1).collect::<Vec<_>>()
    );
}

#[test]
fn relative_indices_and_unusable_references() {
    let dir = TempDir::new("obj-uv-odd");
    let path = dir.path("odd.obj");
    std::fs::write(
        &path,
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0.25 0.25\nvt 0.75 0.25\nvt 0.25 0.75\n\
         f 1/-3 2/-2 3/9\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    let uvs: Vec<_> = corners(only_mesh(&model))
        .into_iter()
        .map(|c| c.1)
        .collect();
    assert_eq!(uvs, vec![[0.25, 0.25], [0.75, 0.25], [0.0, 0.0]]);
}

#[test]
fn an_obj_without_vt_has_none() {
    let dir = TempDir::new("obj-no-uv");
    let path = dir.path("flat.obj");
    std::fs::write(
        &path,
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\nf 1//1 2//1 3//1\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.uv_meshes, 0);
    assert!(!only_mesh(&model).has_corner_uvs());
}

/// Imports a strip of quads (and fins) with a UV that is a function of the position, so wherever
/// a corner ends up after the repair it must still carry its own.
fn repaired_strip(name: &str, faces: &[&str]) -> (space3d_io::ImportedModel, TempDir) {
    let dir = TempDir::new(name);
    let path = dir.path("fix.obj");
    let points = [
        (0.0, 0.0, 0.0),
        (1.0, 0.0, 0.0),
        (2.0, 0.0, 0.0),
        (3.0, 0.0, 0.0),
        (0.0, 1.0, 0.0),
        (1.0, 1.0, 0.0),
        (2.0, 1.0, 0.0),
        (3.0, 1.0, 0.0),
        (1.5, 0.5, 1.0),
    ];
    let mut text = String::new();
    for (x, y, z) in points {
        text += &format!("v {x} {y} {z}\n");
    }
    for (x, y, z) in points {
        let [u, v] = uv_of(x, y, z);
        text += &format!("vt {u} {v}\n");
    }
    for face in faces {
        text += "f";
        for i in face.split(' ') {
            text += &format!(" {i}/{i}");
        }
        text += "\n";
    }
    std::fs::write(&path, text).unwrap();
    (import_model(&path).unwrap(), dir)
}

fn uv_of(x: f64, y: f64, z: f64) -> [f32; 2] {
    [(x / 10.0 + z / 7.0) as f32, (y / 10.0 - z / 9.0) as f32]
}

fn assert_uvs_follow_positions(mesh: &HalfEdgeMesh) {
    for (p, uv) in corners(mesh) {
        assert!(near(uv, uv_of(p.x, p.y, p.z)), "{p:?} carries {uv:?}");
    }
}

#[test]
fn uvs_follow_their_corners_when_a_face_is_rewound() {
    // The middle quad is wound the other way: the importer turns it round (reversing its corners).
    let (model, _dir) = repaired_strip("uv-rewind", &["1 2 6 5", "6 7 3 2", "3 4 8 7"]);
    assert_eq!(model.summary.repaired_meshes, 1, "{:?}", model.summary);
    let mesh = only_mesh(&model);
    assert_uvs_follow_positions(mesh);
    assert_eq!(mesh.face_count(), 3);
}

#[test]
fn uvs_follow_their_corners_when_vertices_are_split() {
    // Two fins on the edge 2-6, which already has a quad on each side: faces are cut apart.
    let (model, _dir) = repaired_strip(
        "uv-split",
        &["1 2 6 5", "2 3 7 6", "2 6 9", "6 2 9", "3 4 8 7"],
    );
    assert!(model.summary.repaired_meshes + model.summary.split_meshes > 0);
    assert_uvs_follow_positions(only_mesh(&model));
}

#[test]
fn a_gltf_keeps_texcoord_0_with_v_upwards() {
    let dir = TempDir::new("gltf-uv");
    let path = dir.path("uv.glb");
    let (mut doc, mut bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    assert_eq!(bin.len(), 60);
    // Vertex i has the file UV (0.25 i, 0.1 + 0.2 i).
    let file: Vec<[f32; 2]> = (0..4)
        .map(|i| [0.25 * i as f32, 0.1 + 0.2 * i as f32])
        .collect();
    bin.extend(f32s(&file.concat()));
    doc["bufferViews"]
        .as_array_mut()
        .unwrap()
        .push(json!({"buffer": 0, "byteOffset": 60, "byteLength": 32}));
    doc["accessors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"}));
    doc["meshes"][0]["primitives"][0]["attributes"]["TEXCOORD_0"] = json!(2);
    write_glb(&path, doc, &bin);

    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.uv_meshes, 1);
    let at = |x: f64, y: f64| -> Vec<[f32; 2]> {
        corners(only_mesh(&model))
            .into_iter()
            .filter(|(p, _)| p.x == x && p.y == y)
            .map(|c| c.1)
            .collect()
    };
    // glTF counts `v` from the top of the image, the mesh from the bottom.
    for (x, y, i) in [(0.0, 0.0, 0), (1.0, 0.0, 1), (1.0, 1.0, 2), (0.0, 1.0, 3)] {
        let [u, v] = file[i];
        assert!(
            at(x, y).iter().all(|&c| near(c, [u, 1.0 - v])),
            "vertex {i}"
        );
        assert!(!at(x, y).is_empty());
    }
}

#[test]
fn a_gltf_without_texcoords_has_none() {
    let dir = TempDir::new("gltf-no-uv");
    let path = dir.path("plain.glb");
    let (doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    write_glb(&path, doc, &bin);
    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.uv_meshes, 0);
    assert!(!only_mesh(&model).has_corner_uvs());
}

/// A model with distinct UVs, brought into a scene (the way the app does).
fn textured_scene(dir: &TempDir) -> (Scene, Vec<(DVec3, [f32; 2])>) {
    let path = dir.path("source.obj");
    std::fs::write(
        &path,
        "v 0 0 0\nv 2 0 0\nv 2 3 0\nv 0 3 0\nvt 0.1 0.2\nvt 0.9 0.15\nvt 0.8 0.7\nvt 0.05 0.95\n\
         f 1/1 2/2 3/3 4/4\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    let want = corners(only_mesh(&model));
    (scene_of(model), want)
}

/// The same corners, up to repeats (glTF triangulates, so a quad's corners come twice).
fn same(a: &[(DVec3, [f32; 2])], b: &[(DVec3, [f32; 2])]) -> bool {
    let has = |list: &[(DVec3, [f32; 2])], c: &(DVec3, [f32; 2])| {
        list.iter().any(|x| x.0 == c.0 && near(x.1, c.1))
    };
    a.iter().all(|c| has(b, c)) && b.iter().all(|c| has(a, c))
}

#[test]
fn the_uvs_make_the_round_trip_through_obj_and_glb() {
    let dir = TempDir::new("round-trip");
    let (scene, want) = textured_scene(&dir);
    for file in ["out.obj", "out.glb", "out.gltf"] {
        let path = dir.path(file);
        export_model(&path, &scene).unwrap();
        let back = import_model(&path).unwrap();
        assert_eq!(back.summary.uv_meshes, 1, "{file}");
        assert!(same(&corners(only_mesh(&back)), &want), "{file}");
    }
}

#[test]
fn a_gltf_export_writes_v_downwards() {
    let dir = TempDir::new("export-v");
    let (scene, _) = textured_scene(&dir);
    let path = dir.path("v.glb");
    export_model(&path, &scene).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let parsed = gltf::Gltf::from_slice(&bytes).unwrap();
    let blob = [parsed.blob.clone().unwrap()];
    let primitive = parsed
        .document
        .meshes()
        .next()
        .unwrap()
        .primitives()
        .next()
        .unwrap();
    let reader = primitive.reader(|b| blob.get(b.index()).map(Vec::as_slice));
    let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).unwrap().into_f32().collect();
    let mesh = scene
        .walk()
        .into_iter()
        .find_map(|(id, _)| scene.node(id)?.mesh())
        .unwrap();
    let flat = mesh.flat_mesh().uvs;
    assert_eq!(uvs.len(), flat.len());
    assert!(
        uvs.iter()
            .zip(&flat)
            .all(|(f, m)| near(*f, [m[0], 1.0 - m[1]]))
    );
    // The bottom-left of the OBJ image (v = 0.15) is near the bottom of the glTF one.
    assert!(uvs.iter().any(|f| near(*f, [0.9, 0.85])));
}
