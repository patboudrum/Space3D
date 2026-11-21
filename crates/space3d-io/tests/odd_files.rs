//! Odd, split and hostile model files: they must import gracefully or fail with an error.

mod common;

use common::{TempDir, quad_doc, write_glb};
use glam::DVec3;
use serde_json::json;
use space3d_core::PrimitiveKind;
use space3d_io::{ModelIoError, import_model};

#[test]
fn an_obj_with_split_vertices_is_welded_into_a_closed_mesh() {
    let dir = TempDir::new("soup");
    let (positions, faces) = PrimitiveKind::Cube.mesh().to_polygons();
    let mut text = String::new();
    let mut next = 1;
    for face in &faces {
        for &v in face {
            let p = positions[v as usize];
            text += &format!("v {} {} {}\n", p.x, p.y, p.z);
        }
        text += "f";
        for _ in face {
            text += &format!(" {next}");
            next += 1;
        }
        text += "\n";
    }
    let path = dir.path("soup.obj");
    std::fs::write(&path, text).unwrap();
    let model = import_model(&path).unwrap();
    let mesh = model.roots[0].mesh.as_ref().unwrap();
    assert_eq!((mesh.vertex_count(), mesh.face_count()), (8, 6));
    assert!(mesh.is_closed());
    assert_eq!(
        model.roots[0].name, "soup",
        "unnamed objects take the file name"
    );
    assert!((mesh.signed_volume() - 8.0).abs() < 1e-12);
}

#[test]
fn non_manifold_or_inconsistent_meshes_are_repaired() {
    let dir = TempDir::new("odd");
    // (file, faces, vertices after the repair)
    let cases = [
        // Three triangles on one edge: two stay joined, the third gets its own edge ends.
        (
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 -1 0\nv 0 0 1\nf 1 2 3\nf 1 2 4\nf 1 2 5\n",
            3,
            7,
        ),
        // Two triangles wound the same way along their shared edge: one is turned around.
        (
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 1 1 0\nf 1 2 3\nf 1 2 4\n",
            2,
            4,
        ),
        // Two triangles that only touch at a corner: the pinched vertex is split.
        (
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nv -1 0 0\nv 0 -1 0\nf 1 2 3\nf 1 4 5\n",
            2,
            6,
        ),
    ];
    for (i, (text, faces, vertices)) in cases.into_iter().enumerate() {
        let path = dir.path(&format!("odd{i}.obj"));
        std::fs::write(&path, text).unwrap();
        let model = import_model(&path).unwrap();
        assert_eq!(model.summary.repaired_meshes, 1, "case {i}");
        assert_eq!(model.summary.split_meshes, 0, "case {i}");
        let mesh = model.roots[0].mesh.as_ref().unwrap();
        assert_eq!(
            (mesh.face_count(), mesh.vertex_count()),
            (faces, vertices),
            "case {i}"
        );
        mesh.validate().unwrap();
    }
}

#[test]
fn a_cube_with_one_face_wound_backwards_imports_closed_and_outward() {
    let dir = TempDir::new("flipped");
    let path = dir.path("cube.obj");
    // Unit cube; the top face (5 6 7 8) is wound clockwise.
    std::fs::write(
        &path,
        "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\nv 1 0 1\nv 1 1 1\nv 0 1 1\n\
         f 4 3 2 1\nf 8 7 6 5\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!(
        (model.summary.repaired_meshes, model.summary.split_meshes),
        (1, 0)
    );
    let mesh = model.roots[0].mesh.as_ref().unwrap();
    assert!(mesh.is_closed());
    assert_eq!((mesh.vertex_count(), mesh.face_count()), (8, 6));
    assert!((mesh.signed_volume() - 1.0).abs() < 1e-12);
}

#[test]
fn faces_that_cannot_be_repaired_stay_separate_and_are_counted_as_such() {
    // The 5-vertex Möbius band cannot be wound consistently. Whatever the repair decides, the
    // import must succeed with a valid mesh, counted as repaired or as split, never both.
    let dir = TempDir::new("mobius");
    let path = dir.path("m.obj");
    let mut text = String::new();
    for i in 0..5 {
        let t = f64::from(i) * std::f64::consts::TAU / 5.0;
        text += &format!("v {} {} {}\n", t.cos(), t.sin(), i % 2);
    }
    for i in 1..=5 {
        text += &format!("f {} {} {}\n", i, i % 5 + 1, (i + 1) % 5 + 1);
    }
    std::fs::write(&path, text).unwrap();
    let model = import_model(&path).unwrap();
    let s = model.summary;
    assert_eq!(s.repaired_meshes + s.split_meshes, 1);
    let mesh = model.roots[0].mesh.as_ref().unwrap();
    assert_eq!(mesh.face_count(), 5);
    mesh.validate().unwrap();
}

#[test]
fn obj_oddities_are_handled() {
    let dir = TempDir::new("oddities");
    let path = dir.path("a.obj");
    // Relative indices, `v/vt/vn` corners, a repeated corner, a collapsed face, comments and
    // statements that are ignored.
    std::fs::write(
        &path,
        "# c\nmtllib x.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nv 1 1 0 0.5 0.5 0.5\nvt 0 0\nvn 0 0 1\n\
         o Quad\nusemtl m\ns off\nf 1/1/1 2/1/1 4//1 3/1/1\n\
         o Dups\nf 1 2 2 3\nf 1 1 1\nl 1 2\np 1\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!(model.roots.len(), 2);
    assert_eq!(model.roots[0].name, "Quad");
    assert_eq!(model.roots[0].mesh.as_ref().unwrap().face_count(), 1);
    assert_eq!(
        model.roots[1].mesh.as_ref().unwrap().face_count(),
        1,
        "1 2 2 3 is a triangle"
    );
    assert_eq!(model.summary.dropped_faces, 1);

    let relative = dir.path("rel.obj");
    std::fs::write(&relative, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\n").unwrap();
    assert_eq!(import_model(&relative).unwrap().summary.faces, 1);
}

#[test]
fn broken_obj_files_are_errors_not_panics() {
    let dir = TempDir::new("badobj");
    let cases = [
        "f 1 2 3\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 4\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 1 2\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2\n",
        "v 0 0\n",
        "v a b c\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 x 3\n",
        "v 0 0 0\nv 1 0 0\nv 0 1 0\nv nan 0 0\nf 1 2 4\n",
        "v 0 0 0\n",
        "",
    ];
    for (i, text) in cases.into_iter().enumerate() {
        let path = dir.path(&format!("bad{i}.obj"));
        std::fs::write(&path, text).unwrap();
        assert!(import_model(&path).is_err(), "case {i}: {text:?}");
    }
    std::fs::write(dir.path("bin.obj"), [0xff, 0xfe, 0, 1, 2]).unwrap();
    assert!(import_model(&dir.path("bin.obj")).is_err());
}

#[test]
fn gltf_triangle_modes_and_missing_indices() {
    let dir = TempDir::new("modes");
    // (mode, indices, expected faces): triangles, strip, fan, and a non-indexed triangle list.
    let cases: [(u32, &[u16], usize); 4] = [
        (4, &[0, 1, 2, 0, 2, 3], 2),
        (5, &[0, 1, 3, 2], 2),
        (6, &[0, 1, 2, 3], 2),
        (4, &[], 1), // 4 vertices, no indices: one triangle, the 4th vertex is left over
    ];
    for (i, (mode, indices, faces)) in cases.into_iter().enumerate() {
        let path = dir.path(&format!("m{i}.glb"));
        let (doc, bin) = quad_doc(mode, indices);
        write_glb(&path, doc, &bin);
        let model = import_model(&path).unwrap();
        let mesh = model.roots[0].mesh.as_ref().unwrap();
        assert_eq!(mesh.face_count(), faces, "mode {mode}");
        assert_eq!(model.summary.split_meshes, 0);
        mesh.validate().unwrap();
        if indices.len() > 3 {
            // The two triangles agree on their orientation, whatever the mode.
            assert!((mesh.signed_area_z() - 1.0).abs() < 1e-9, "mode {mode}");
        }
    }
    // Lines have no surface: nothing to import.
    let (doc, bin) = quad_doc(1, &[0, 1]);
    write_glb(&dir.path("lines.glb"), doc, &bin);
    assert!(matches!(
        import_model(&dir.path("lines.glb")),
        Err(ModelIoError::NothingToImport)
    ));
}

trait AreaZ {
    fn signed_area_z(&self) -> f64;
}

impl AreaZ for space3d_core::HalfEdgeMesh {
    fn signed_area_z(&self) -> f64 {
        self.faces().map(|f| self.face_area_vector(f).z).sum()
    }
}

#[test]
fn gltf_nodes_without_scene_and_with_matrices() {
    let dir = TempDir::new("matrix");
    let (mut doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    doc.as_object_mut().unwrap().remove("scenes");
    doc.as_object_mut().unwrap().remove("scene");
    // Column-major matrix: scale 2 and translation (3, 4, 5).
    doc["nodes"] = json!([
        {"name": "holder", "children": [1], "matrix":
            [2.0,0.0,0.0,0.0, 0.0,2.0,0.0,0.0, 0.0,0.0,2.0,0.0, 3.0,4.0,5.0,1.0]},
        {"mesh": 0}
    ]);
    let path = dir.path("m.glb");
    write_glb(&path, doc, &bin);
    let model = import_model(&path).unwrap();
    assert_eq!(model.roots.len(), 1, "the child is not a root");
    let holder = &model.roots[0];
    assert_eq!(holder.name, "holder");
    assert!(holder.mesh.is_none());
    assert!((holder.transform.translation - DVec3::new(3.0, 4.0, 5.0)).length() < 1e-6);
    assert!((holder.transform.scale - DVec3::splat(2.0)).length() < 1e-6);
    assert_eq!(
        holder.children[0].name, "m",
        "unnamed nodes take the file name"
    );
    assert_eq!(model.summary.nodes, 2);
}

#[test]
fn broken_gltf_files_are_errors_not_panics() {
    let dir = TempDir::new("badgltf");
    let (doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    let good = dir.path("good.glb");
    write_glb(&good, doc.clone(), &bin);
    assert!(import_model(&good).is_ok());

    // Index past the vertices.
    let (bad_index, bin_bad) = quad_doc(4, &[0, 1, 9]);
    write_glb(&dir.path("index.glb"), bad_index, &bin_bad);
    // A view reaching past the buffer, and a buffer shorter than declared.
    let mut far = doc.clone();
    far["bufferViews"][0]["byteOffset"] = json!(1_000_000);
    write_glb(&dir.path("far.glb"), far, &bin);
    // A buffer file shorter than the length the document declares.
    let mut short = doc.clone();
    short["buffers"] = json!([{"byteLength": bin.len() + 4096, "uri": "short.bin"}]);
    std::fs::write(dir.path("short.bin"), &bin).unwrap();
    std::fs::write(dir.path("short.gltf"), short.to_string()).unwrap();
    // A GLB cut in the middle of its binary chunk.
    let mut bytes = std::fs::read(&good).unwrap();
    bytes.truncate(bytes.len() - 4);
    std::fs::write(dir.path("trunc.glb"), &bytes).unwrap();
    std::fs::write(dir.path("garbage.glb"), b"not a model at all").unwrap();
    std::fs::write(dir.path("empty.gltf"), b"{}").unwrap();
    std::fs::write(dir.path("array.gltf"), b"[1,2,3]").unwrap();

    // External buffers must stay next to the document, and data URIs must be valid.
    for (i, uri) in [
        "../outside.bin",
        "/etc/passwd",
        "C:\\x.bin",
        "data:text/plain,hi",
        "data:application/octet-stream;base64,@@@@",
    ]
    .into_iter()
    .enumerate()
    {
        let (mut doc, _) = quad_doc(4, &[0, 1, 2]);
        doc["buffers"] = json!([{"byteLength": 48 + 6, "uri": uri}]);
        std::fs::write(dir.path(&format!("uri{i}.gltf")), doc.to_string()).unwrap();
    }
    for name in [
        "index.glb",
        "far.glb",
        "short.gltf",
        "trunc.glb",
        "garbage.glb",
        "empty.gltf",
        "array.gltf",
        "uri0.gltf",
        "uri1.gltf",
        "uri2.gltf",
        "uri3.gltf",
        "uri4.gltf",
    ] {
        assert!(
            import_model(&dir.path(name)).is_err(),
            "{name} should be refused"
        );
    }
}

#[test]
fn gltf_with_a_sibling_bin_file_loads() {
    let dir = TempDir::new("sibling");
    let (mut doc, bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    doc["buffers"] = json!([{"byteLength": bin.len(), "uri": "my%20data.bin"}]);
    std::fs::write(dir.path("my data.bin"), &bin).unwrap();
    std::fs::write(dir.path("ext.gltf"), doc.to_string()).unwrap();
    assert_eq!(
        import_model(&dir.path("ext.gltf")).unwrap().summary.faces,
        2
    );
}
