//! Shading normals in model files: kept on import (OBJ `vn`, glTF `NORMAL`), through welding and
//! repair, and written back on export.

mod common;

use common::{TempDir, f32s, quad_doc, write_glb};
use glam::{DVec3, Vec3};
use serde_json::json;
use space3d_core::{HalfEdgeMesh, History, ImportNodes, Scene};
use space3d_io::{export_model, import_model};

/// Every corner of every face as (position, stored normal), faces one after the other.
fn corners(mesh: &HalfEdgeMesh) -> Vec<(DVec3, [f32; 3])> {
    mesh.faces()
        .flat_map(|f| mesh.face_halfedges(f))
        .map(|h| {
            (
                mesh.position(mesh.origin(h)),
                mesh.corner_normal(h).expect("the mesh has normals"),
            )
        })
        .collect()
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (Vec3::from(a) - Vec3::from(b)).length() < 1e-5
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
fn an_obj_keeps_the_normal_of_each_corner() {
    let dir = TempDir::new("obj-vn");
    let path = dir.path("fold.obj");
    // Two triangles sharing an edge: on the shared corners, a different normal on each side
    // (a hard edge), and a tilted one on the free corner 2.
    std::fs::write(
        &path,
        "v 0 0 0\nv 2 0 0\nv 2 3 0\nv 0 3 0\n\
         vn 0 0 1\nvn 0 0.6 0.8\nvn 0 0 2\nvn 0.6 0 0.8\n\
         f 1//1 2//2 3//1\nf 1//3 3//3 4//4\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.normal_meshes, 1);
    let mesh = only_mesh(&model);
    let at = |x: f64, y: f64| -> Vec<[f32; 3]> {
        corners(mesh)
            .into_iter()
            .filter(|(p, _)| p.x == x && p.y == y)
            .map(|c| c.1)
            .collect()
    };
    assert!(at(0.0, 0.0).iter().all(|&n| near(n, [0.0, 0.0, 1.0])));
    assert_eq!(at(0.0, 0.0).len(), 2, "welded, not merged");
    assert!(near(at(2.0, 0.0)[0], [0.0, 0.6, 0.8]));
    assert!(near(at(0.0, 3.0)[0], [0.6, 0.0, 0.8]));
    // The longer `vn 0 0 2` was normalised.
    assert!(near(at(2.0, 3.0)[0], [0.0, 0.0, 1.0]));
    // The viewport reads them through the flat mesh, and the path tracer is told not to
    // smooth them again.
    let flat = mesh.flat_mesh();
    assert!(flat.custom_normals);
    assert!(near(flat.normals[1], [0.0, 0.6, 0.8]));
}

#[test]
fn relative_indices_and_unusable_references() {
    let dir = TempDir::new("obj-vn-odd");
    let path = dir.path("odd.obj");
    std::fs::write(
        &path,
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nvn 1 0 0\nvn 0 1 0\nvn nope\n\
         f 1//-2 2//9 3\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    let mesh = only_mesh(&model);
    let stored: Vec<_> = corners(mesh);
    // `-2` counts from the end of the three read so far; an unreadable `vn`, a reference to
    // nowhere and a missing one all leave the corner to the face's own normal (zero stored).
    assert!(near(stored[0].1, [0.0, 1.0, 0.0]));
    assert_eq!(stored[1].1, [0.0; 3]);
    assert_eq!(stored[2].1, [0.0; 3]);
    let flat = mesh.flat_mesh();
    assert!(
        near(flat.normals[1], [0.0, 0.0, 1.0]),
        "the face's own normal"
    );
    assert!(near(flat.normals[2], [0.0, 0.0, 1.0]));
}

#[test]
fn an_obj_without_vn_is_shaded_flat() {
    let dir = TempDir::new("obj-no-vn");
    let path = dir.path("plain.obj");
    std::fs::write(&path, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.normal_meshes, 0);
    assert!(!only_mesh(&model).has_corner_normals());
    assert!(!only_mesh(&model).flat_mesh().custom_normals);
}

/// The normal a vertex gets in the tests below, a function of its position.
fn normal_of(x: f64, y: f64, z: f64) -> [f32; 3] {
    Vec3::new((x + 1.0) as f32, (y - 2.0) as f32, (z + 3.0) as f32)
        .normalize()
        .to_array()
}

/// Imports a strip of quads (and fins) with a normal that is a function of the position, so
/// wherever a corner ends up after the repair it must still carry its own.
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
        let [a, b, c] = normal_of(x, y, z);
        text += &format!("vn {a} {b} {c}\n");
    }
    for face in faces {
        text += "f";
        for i in face.split(' ') {
            text += &format!(" {i}//{i}");
        }
        text += "\n";
    }
    std::fs::write(&path, text).unwrap();
    (import_model(&path).unwrap(), dir)
}

fn assert_normals_follow_positions(mesh: &HalfEdgeMesh) {
    for (p, n) in corners(mesh) {
        assert!(near(n, normal_of(p.x, p.y, p.z)), "{p:?} carries {n:?}");
    }
}

#[test]
fn normals_follow_their_corners_when_a_face_is_rewound() {
    // The middle quad is wound the other way: the importer turns it round (reversing its corners).
    let (model, _dir) = repaired_strip("vn-rewind", &["1 2 6 5", "6 7 3 2", "3 4 8 7"]);
    assert_eq!(model.summary.repaired_meshes, 1, "{:?}", model.summary);
    let mesh = only_mesh(&model);
    assert_normals_follow_positions(mesh);
    // Whatever way each face of the file was wound, its shading normals agree with its winding.
    let flat = mesh.flat_mesh();
    for (corner, face) in flat.face_ids.iter().enumerate() {
        let own = mesh.face_normal(space3d_core::FaceId::from_index(*face as usize));
        let shading = Vec3::from(flat.normals[corner]).as_dvec3();
        assert!(shading.dot(own) > 0.0, "corner {corner}");
    }
}

#[test]
fn normals_follow_their_corners_when_vertices_are_split() {
    // Two fins on the edge 2-6, which already has a quad on each side: faces are cut apart.
    let (model, _dir) = repaired_strip(
        "vn-split",
        &["1 2 6 5", "2 3 7 6", "2 6 9", "6 2 9", "3 4 8 7"],
    );
    assert!(model.summary.repaired_meshes + model.summary.split_meshes > 0);
    assert_normals_follow_positions(only_mesh(&model));
}

#[test]
fn a_gltf_keeps_its_normals_and_one_without_is_shaded_flat() {
    let dir = TempDir::new("gltf-vn");
    let path = dir.path("vn.glb");
    let (mut doc, mut bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    assert_eq!(bin.len(), 60);
    // Vertex i leans a little more towards +x.
    let file: Vec<[f32; 3]> = (0..4)
        .map(|i| Vec3::new(0.2 * i as f32, 0.0, 1.0).normalize().to_array())
        .collect();
    bin.extend(f32s(&file.concat()));
    doc["bufferViews"]
        .as_array_mut()
        .unwrap()
        .push(json!({"buffer": 0, "byteOffset": 60, "byteLength": 48}));
    doc["accessors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC3"}));
    doc["meshes"][0]["primitives"][0]["attributes"]["NORMAL"] = json!(2);
    write_glb(&path, doc, &bin);

    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.normal_meshes, 1);
    let at = |x: f64, y: f64| -> Vec<[f32; 3]> {
        corners(only_mesh(&model))
            .into_iter()
            .filter(|(p, _)| p.x == x && p.y == y)
            .map(|c| c.1)
            .collect()
    };
    for (x, y, i) in [(0.0, 0.0, 0), (1.0, 0.0, 1), (1.0, 1.0, 2), (0.0, 1.0, 3)] {
        assert!(!at(x, y).is_empty());
        assert!(at(x, y).iter().all(|&n| near(n, file[i])), "vertex {i}");
    }

    // The same file without the attribute: shaded flat.
    let (plain, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    let path = dir.path("plain.glb");
    write_glb(&path, plain, &bin);
    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.normal_meshes, 0);
    assert!(!only_mesh(&model).has_corner_normals());
}

/// A smooth model, brought into a scene (the way the app does).
fn smooth_scene(dir: &TempDir) -> (Scene, Vec<(DVec3, [f32; 3])>) {
    let path = dir.path("source.obj");
    std::fs::write(
        &path,
        "v 0 0 0\nv 2 0 0\nv 2 3 0\nv 0 3 0\n\
         vn 0.1 0.2 1\nvn 0.6 0 1\nvn 0 0.6 1\nvn -0.5 -0.5 1\n\
         f 1//1 2//2 3//3 4//4\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    let want = corners(only_mesh(&model));
    (scene_of(model), want)
}

/// The same corners, up to repeats (glTF triangulates, so a quad's corners come twice).
fn same(a: &[(DVec3, [f32; 3])], b: &[(DVec3, [f32; 3])]) -> bool {
    let has = |list: &[(DVec3, [f32; 3])], c: &(DVec3, [f32; 3])| {
        list.iter().any(|x| x.0 == c.0 && near(x.1, c.1))
    };
    a.iter().all(|c| has(b, c)) && b.iter().all(|c| has(a, c))
}

#[test]
fn the_normals_make_the_round_trip_through_obj_and_glb() {
    let dir = TempDir::new("vn-round-trip");
    let (scene, want) = smooth_scene(&dir);
    for file in ["out.obj", "out.glb", "out.gltf"] {
        let path = dir.path(file);
        export_model(&path, &scene).unwrap();
        let back = import_model(&path).unwrap();
        assert_eq!(back.summary.normal_meshes, 1, "{file}");
        assert!(same(&corners(only_mesh(&back)), &want), "{file}");
    }
}

#[test]
fn an_obj_export_writes_a_vn_per_corner_for_a_smooth_mesh_and_per_face_otherwise() {
    let dir = TempDir::new("vn-count");
    let (scene, _) = smooth_scene(&dir);
    export_model(&dir.path("smooth.obj"), &scene).unwrap();
    let text = std::fs::read_to_string(dir.path("smooth.obj")).unwrap();
    assert_eq!(text.lines().filter(|l| l.starts_with("vn ")).count(), 4);

    let flat = dir.path("flat.obj");
    std::fs::write(&flat, "v 0 0 0\nv 2 0 0\nv 2 3 0\nv 0 3 0\nf 1 2 3 4\n").unwrap();
    let scene = scene_of(import_model(&flat).unwrap());
    export_model(&dir.path("flat-out.obj"), &scene).unwrap();
    let text = std::fs::read_to_string(dir.path("flat-out.obj")).unwrap();
    assert_eq!(text.lines().filter(|l| l.starts_with("vn ")).count(), 1);
}
