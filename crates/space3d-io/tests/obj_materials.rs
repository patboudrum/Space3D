//! OBJ with materials: `usemtl`, the `.mtl` next to the file, normals and UVs.

mod common;

use common::{TempDir, add};
use glam::DVec3;
use space3d_core::{
    AddMaterial, AssignMaterial, History, ImportNodes, Material, MaterialId, MaterialTarget,
    NodeId, NodeKind, PrimitiveKind, Scene, Transform,
};
use space3d_io::{export_model, import_model};

fn paint(scene: &mut Scene, history: &mut History, material: Material) -> MaterialId {
    let id = scene.allocate_material_id();
    history
        .execute(scene, AddMaterial::new(id, material))
        .unwrap();
    id
}

fn assign(scene: &mut Scene, history: &mut History, target: MaterialTarget, id: MaterialId) {
    history
        .execute(scene, AssignMaterial::new(target, Some(id)))
        .unwrap();
}

fn lacquer() -> Material {
    let mut m = Material::new("lacquer");
    m.base_color = [0.8, 0.25, 0.125];
    m.metallic = 0.75;
    m.roughness = 0.375;
    m.emission = [0.5, 0.25, 0.0];
    m.emission_strength = 12.0;
    m.specular = 0.75;
    m.clearcoat = 0.875;
    m.clearcoat_roughness = 0.0625;
    m
}

/// A cube painted "outer" everywhere except face 2, which is the lacquer.
fn two_tone() -> (Scene, NodeId) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let node = add(
        &mut scene,
        &mut history,
        "box",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    let mut outer = Material::new("outer");
    outer.base_color = [1.0, 0.0, 0.0];
    let outer = paint(&mut scene, &mut history, outer);
    let inner = paint(&mut scene, &mut history, lacquer());
    assign(
        &mut scene,
        &mut history,
        MaterialTarget::object(node),
        outer,
    );
    assign(
        &mut scene,
        &mut history,
        MaterialTarget::face(node, 2),
        inner,
    );
    (scene, node)
}

fn bring_in(path: &std::path::Path) -> (Scene, NodeId, space3d_io::ImportSummary) {
    let model = import_model(path).unwrap();
    let summary = model.summary;
    let mut scene = Scene::new();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    let root = command.first_root().unwrap();
    History::default().execute(&mut scene, command).unwrap();
    (scene, root, summary)
}

fn faces_of(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.starts_with("f ")).collect()
}

#[test]
fn export_writes_a_library_next_to_the_obj_and_names_it() {
    let dir = TempDir::new("obj-mtl-files");
    let (scene, _) = two_tone();
    export_model(&dir.path("ship.obj"), &scene).unwrap();
    let obj = std::fs::read_to_string(dir.path("ship.obj")).unwrap();
    let mtl = std::fs::read_to_string(dir.path("ship.mtl")).unwrap();
    assert!(obj.lines().any(|l| l == "mtllib ship.mtl"), "{obj}");
    assert_eq!(mtl.matches("newmtl ").count(), 2);
    assert!(mtl.contains("newmtl outer\n") && mtl.contains("newmtl lacquer\n"));
    // Face 2 alone is lacquered: `usemtl` changes around it and only there.
    let order: Vec<&str> = obj
        .lines()
        .filter(|l| l.starts_with("usemtl ") || l.starts_with("f "))
        .map(|l| if l.starts_with('f') { "f" } else { l })
        .collect();
    assert_eq!(
        order,
        [
            "usemtl outer",
            "f",
            "f",
            "usemtl lacquer",
            "f",
            "usemtl outer",
            "f",
            "f",
            "f"
        ]
    );
}

#[test]
fn a_scene_without_materials_writes_no_library() {
    let dir = TempDir::new("obj-no-mtl");
    let (mut scene, mut history) = (Scene::new(), History::default());
    add(
        &mut scene,
        &mut history,
        "plain",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    export_model(&dir.path("plain.obj"), &scene).unwrap();
    let obj = std::fs::read_to_string(dir.path("plain.obj")).unwrap();
    assert!(!obj.contains("mtllib") && !obj.contains("usemtl"));
    assert!(!dir.path("plain.mtl").exists());
}

#[test]
fn materials_survive_an_obj_round_trip() {
    let dir = TempDir::new("obj-round-trip");
    let (source, _) = two_tone();
    let path = dir.path("two.obj");
    export_model(&path, &source).unwrap();
    let (scene, root, summary) = bring_in(&path);
    assert_eq!((summary.materials, summary.unresolved_materials), (2, 0));

    let node = scene.node(root).unwrap();
    let object = scene.material(node.material.unwrap()).unwrap();
    assert_eq!(object.name, "outer");
    assert_eq!(object.base_color, [1.0, 0.0, 0.0]);
    let (&face, &id) = node.face_materials.iter().next().unwrap();
    assert_eq!((face, node.face_materials.len()), (2, 1));
    let back = scene.material(id).unwrap();
    let want = lacquer();
    assert_eq!(back.name, "lacquer");
    assert_eq!(back.base_color, want.base_color);
    assert_eq!(
        (back.metallic, back.roughness),
        (want.metallic, want.roughness)
    );
    assert_eq!(back.specular, want.specular);
    assert_eq!(
        (back.clearcoat, back.clearcoat_roughness),
        (want.clearcoat, want.clearcoat_roughness)
    );
    // The split between colour and strength is not kept, the product is.
    let light = |m: &Material| m.emission.map(|c| c * m.emission_strength);
    assert_eq!(light(back), light(&want));
}

#[test]
fn normals_and_uvs_are_written_per_face_and_per_corner() {
    let dir = TempDir::new("obj-attributes");
    let (scene, node) = two_tone();
    let path = dir.path("attrs.obj");
    export_model(&path, &scene).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let mesh = scene.node(node).unwrap().mesh().unwrap();
    let flat = mesh.flat_mesh();
    let vt: Vec<Vec<f32>> = text
        .lines()
        .filter_map(|l| l.strip_prefix("vt "))
        .map(|l| l.split(' ').map(|n| n.parse().unwrap()).collect())
        .collect();
    let vn: Vec<DVec3> = text
        .lines()
        .filter_map(|l| l.strip_prefix("vn "))
        .map(|l| {
            let n: Vec<f64> = l.split(' ').map(|n| n.parse().unwrap()).collect();
            DVec3::new(n[0], n[1], n[2])
        })
        .collect();
    assert_eq!(vt.len(), flat.uvs.len());
    assert!(vt.iter().zip(&flat.uvs).all(|(a, b)| a[..] == b[..]));
    assert_eq!(vn.len(), mesh.face_count());
    for (face, n) in mesh.faces().zip(&vn) {
        assert!((n.length() - 1.0).abs() < 1e-6);
        assert!((*n - mesh.face_normal(face)).length() < 1e-6, "{n:?}");
    }
    // Every corner points at an existing v / vt / vn, and each face at its own normal.
    for (k, line) in faces_of(&text).iter().enumerate() {
        for corner in line.split(' ').skip(1) {
            let parts: Vec<usize> = corner.split('/').map(|n| n.parse().unwrap()).collect();
            assert!(parts[0] <= mesh.vertex_count() && parts[1] <= vt.len());
            assert_eq!(parts[2], k + 1, "{line}");
        }
    }
}

#[test]
fn normals_follow_the_world_transform() {
    let dir = TempDir::new("obj-world");
    let (mut scene, mut history) = (Scene::new(), History::default());
    // A group squashed along y, a cube turned 45 degrees inside it: the world matrix shears, so
    // the normals need the inverse transpose (the slanted faces would not stay perpendicular).
    let mut squash = Transform::IDENTITY;
    squash.scale = DVec3::new(1.0, 0.25, 1.0);
    let group = add(
        &mut scene,
        &mut history,
        "squash",
        NodeKind::Group,
        None,
        squash,
    );
    let mut turned = Transform::IDENTITY;
    turned.rotation = glam::DQuat::from_rotation_z(std::f64::consts::FRAC_PI_4);
    add(
        &mut scene,
        &mut history,
        "slab",
        NodeKind::Mesh(PrimitiveKind::Cube),
        Some(group),
        turned,
    );
    let mut m = Material::new("m");
    m.base_color = [0.0, 1.0, 0.0];
    let id = paint(&mut scene, &mut history, m);
    let node = scene.walk()[1].0;
    assign(&mut scene, &mut history, MaterialTarget::object(node), id);
    let path = dir.path("slab.obj");
    export_model(&path, &scene).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let (mut positions, mut normals) = (Vec::new(), Vec::new());
    for line in text.lines() {
        let numbers = |rest: &str| -> DVec3 {
            let n: Vec<f64> = rest.split(' ').map(|n| n.parse().unwrap()).collect();
            DVec3::new(n[0], n[1], n[2])
        };
        if let Some(rest) = line.strip_prefix("v ") {
            positions.push(numbers(rest));
        } else if let Some(rest) = line.strip_prefix("vn ") {
            normals.push(numbers(rest));
        }
    }
    for (k, line) in faces_of(&text).iter().enumerate() {
        let corners: Vec<DVec3> = line
            .split(' ')
            .skip(1)
            .map(|c| positions[c.split('/').next().unwrap().parse::<usize>().unwrap() - 1])
            .collect();
        // The winding's own normal is the one written.
        let geometric = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize();
        assert!((geometric - normals[k]).length() < 1e-5, "face {k}");
    }
}

#[test]
fn a_mirroring_transform_keeps_normals_outward() {
    let dir = TempDir::new("obj-mirror");
    let (mut scene, mut history) = (Scene::new(), History::default());
    let mut transform = Transform::IDENTITY;
    transform.scale = DVec3::new(-1.0, 1.0, 1.0);
    let node = add(
        &mut scene,
        &mut history,
        "mirrored",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        transform,
    );
    let mut m = Material::new("m");
    m.base_color = [0.0, 0.0, 1.0];
    let id = paint(&mut scene, &mut history, m);
    assign(&mut scene, &mut history, MaterialTarget::object(node), id);
    let path = dir.path("mirror.obj");
    export_model(&path, &scene).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let vn: Vec<Vec<f64>> = text
        .lines()
        .filter_map(|l| l.strip_prefix("vn "))
        .map(|l| l.split(' ').map(|n| n.parse().unwrap()).collect())
        .collect();
    let positions: Vec<DVec3> = text
        .lines()
        .filter_map(|l| l.strip_prefix("v "))
        .map(|l| {
            let n: Vec<f64> = l.split(' ').map(|n| n.parse().unwrap()).collect();
            DVec3::new(n[0], n[1], n[2])
        })
        .collect();
    // The cube is centred on the origin: every outward normal points the way the face lies.
    for (k, line) in faces_of(&text).iter().enumerate() {
        let corners: Vec<DVec3> = line
            .split(' ')
            .skip(1)
            .map(|c| positions[c.split('/').next().unwrap().parse::<usize>().unwrap() - 1])
            .collect();
        let centre = corners.iter().sum::<DVec3>() / corners.len() as f64;
        let n = DVec3::new(vn[k][0], vn[k][1], vn[k][2]);
        assert!(centre.dot(n) > 0.0, "face {k} points inward");
    }
}

#[test]
fn names_with_spaces_and_clashes_stay_apart() {
    let dir = TempDir::new("obj-names-mtl");
    let (mut scene, mut history) = (Scene::new(), History::default());
    let node = add(
        &mut scene,
        &mut history,
        "n",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    let ids: Vec<MaterialId> = ["Hull Plate", "Hull_Plate", "off", ""]
        .into_iter()
        .map(|name| paint(&mut scene, &mut history, Material::new(name)))
        .collect();
    for (face, id) in ids.iter().enumerate() {
        assign(
            &mut scene,
            &mut history,
            MaterialTarget::face(node, face as u32),
            *id,
        );
    }
    export_model(&dir.path("my ship.obj"), &scene).unwrap();
    assert!(
        dir.path("my_ship.mtl").exists(),
        "the library name has no space"
    );
    let obj = std::fs::read_to_string(dir.path("my ship.obj")).unwrap();
    assert!(obj.contains("mtllib my_ship.mtl"));
    let mtl = std::fs::read_to_string(dir.path("my_ship.mtl")).unwrap();
    let names: Vec<&str> = mtl
        .lines()
        .filter_map(|l| l.strip_prefix("newmtl "))
        .collect();
    assert_eq!(names, ["Hull_Plate", "Hull_Plate_2", "off_2", "Material"]);
    // The four faces keep four different materials on the way back.
    let (back, root, summary) = bring_in(&dir.path("my ship.obj"));
    assert_eq!(summary.materials, 4);
    let node = back.node(root).unwrap();
    let mut seen: Vec<MaterialId> = (0..4).filter_map(|f| node.material_of_face(f)).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 4);
}

fn write(dir: &TempDir, file: &str, text: &str) {
    std::fs::write(dir.path(file), text).unwrap();
}

const QUADS: &str = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 2 0 0\nv 2 1 0\n";

#[test]
fn a_missing_library_is_not_an_error_but_is_counted() {
    let dir = TempDir::new("obj-missing-mtl");
    write(
        &dir,
        "a.obj",
        &format!("mtllib gone.mtl\n{QUADS}usemtl steel\nf 1 2 3 4\nusemtl off\nf 2 5 6 3\n"),
    );
    let (scene, root, summary) = bring_in(&dir.path("a.obj"));
    assert_eq!((summary.materials, summary.unresolved_materials), (0, 1));
    let node = scene.node(root).unwrap();
    assert!(node.material.is_none() && node.face_materials.is_empty());
}

#[test]
fn a_library_defined_after_use_and_unused_materials_are_handled() {
    let dir = TempDir::new("obj-late-mtl");
    write(
        &dir,
        "lib.mtl",
        "newmtl used\nKd 0 1 0\nnewmtl unused\nKd 1 1 1\n",
    );
    // `usemtl` before `mtllib`: it resolves at the end of the file.
    write(
        &dir,
        "b.obj",
        &format!("usemtl used\n{QUADS}f 1 2 3 4\nmtllib lib.mtl\nf 2 5 6 3\n"),
    );
    let (scene, root, summary) = bring_in(&dir.path("b.obj"));
    assert_eq!((summary.materials, summary.unresolved_materials), (1, 0));
    let node = scene.node(root).unwrap();
    assert_eq!(
        scene.material(node.material.unwrap()).unwrap().base_color,
        [0.0, 1.0, 0.0]
    );
    assert!(
        node.face_materials.is_empty(),
        "both faces are painted: object level"
    );
}

#[test]
fn partly_painted_objects_override_faces_and_degenerate_faces_do_not_shift_them() {
    let dir = TempDir::new("obj-partial");
    write(&dir, "lib.mtl", "newmtl red\nKd 1 0 0\n");
    // Face 0 is degenerate (repeated corners) and dropped; the red face is then face 0.
    write(
        &dir,
        "c.obj",
        &format!("mtllib lib.mtl\n{QUADS}f 1 1 1\nusemtl red\nf 1 2 3 4\nusemtl off\nf 2 5 6 3\n"),
    );
    let (scene, root, summary) = bring_in(&dir.path("c.obj"));
    assert_eq!(summary.dropped_faces, 1);
    let node = scene.node(root).unwrap();
    assert_eq!(node.material, None);
    let (&face, &id) = node.face_materials.iter().next().unwrap();
    assert_eq!(
        (face, scene.material(id).unwrap().name.as_str()),
        (0, "red")
    );
    assert_eq!(node.material_of_face(1), None);
}

#[test]
fn library_paths_cannot_leave_the_folder() {
    let dir = TempDir::new("obj-escape");
    let inside = dir.path("sub");
    std::fs::create_dir_all(&inside).unwrap();
    let outer = dir.path("outside.mtl");
    std::fs::write(&outer, "newmtl secret\nKd 1 0 0\n").unwrap();
    std::fs::write(inside.join("ok.mtl"), "newmtl fine\nKd 0 1 0\n").unwrap();
    let escaping = |name: &str| {
        let obj = inside.join("e.obj");
        std::fs::write(
            &obj,
            format!("mtllib {name}\n{QUADS}usemtl secret\nusemtl fine\nf 1 2 3 4\n"),
        )
        .unwrap();
        import_model(&obj).unwrap().summary
    };
    for name in [
        "../outside.mtl".to_string(),
        outer.display().to_string(),
        "./../outside.mtl".to_string(),
    ] {
        let summary = escaping(&name);
        assert_eq!(summary.materials, 0, "{name} must not be read");
    }
    // A library in a sub-folder of the OBJ's own folder, and a list of names, work.
    let top = dir.path("top.obj");
    std::fs::write(dir.path("top.mtl"), "newmtl top\nKd 0 0 1\n").unwrap();
    std::fs::write(
        &top,
        format!("mtllib nothing.mtl top.mtl\n{QUADS}usemtl top\nf 1 2 3 4\n"),
    )
    .unwrap();
    assert_eq!(import_model(&top).unwrap().summary.materials, 1);
}

#[test]
fn a_library_that_is_not_a_regular_file_or_is_too_big_is_skipped() {
    let dir = TempDir::new("obj-odd-mtl");
    std::fs::create_dir_all(dir.path("folder.mtl")).unwrap();
    write(
        &dir,
        "d.obj",
        &format!("mtllib folder.mtl\n{QUADS}usemtl x\nf 1 2 3 4\n"),
    );
    assert_eq!(
        import_model(&dir.path("d.obj"))
            .unwrap()
            .summary
            .unresolved_materials,
        1
    );

    // Over the cap: sparse file of 17 MiB is refused without being read.
    std::fs::write(dir.path("big.mtl"), "newmtl x\nKd 1 0 0\n").unwrap();
    let big = std::fs::OpenOptions::new()
        .write(true)
        .open(dir.path("big.mtl"))
        .unwrap();
    big.set_len(17 * 1024 * 1024).unwrap();
    write(
        &dir,
        "e.obj",
        &format!("mtllib big.mtl\n{QUADS}usemtl x\nf 1 2 3 4\n"),
    );
    assert_eq!(
        import_model(&dir.path("e.obj"))
            .unwrap()
            .summary
            .unresolved_materials,
        1
    );
}

#[test]
fn hostile_libraries_are_bounded() {
    let dir = TempDir::new("obj-hostile-mtl");
    let mut lib = String::new();
    for i in 0..(space3d_core::MAX_MATERIALS + 500) {
        lib.push_str(&format!("newmtl m{i}\nKd nan 9 -3\nPr 1e99\n"));
    }
    write(&dir, "many.mtl", &lib);
    let mut obj = format!("mtllib many.mtl\n{QUADS}");
    for i in 0..(space3d_core::MAX_MATERIALS + 500) {
        obj.push_str(&format!("usemtl m{i}\nf 1 2 3 4\n"));
    }
    write(&dir, "h.obj", &obj);
    let model = import_model(&dir.path("h.obj")).unwrap();
    assert_eq!(model.materials.len(), space3d_core::MAX_MATERIALS);
    // Past the cap a name is not even remembered, so nothing is reported missing.
    assert_eq!(model.summary.unresolved_materials, 0);
    let mut scene = Scene::new();
    assert!(ImportNodes::new(&mut scene, model.roots, model.materials).is_ok());
}

#[test]
fn a_library_that_cannot_be_written_stops_the_export_before_the_obj() {
    let dir = TempDir::new("obj-mtl-blocked");
    let (scene, _) = two_tone();
    // A folder where the library should go: the write fails, and no `.obj` is left behind.
    std::fs::create_dir_all(dir.path("blocked.mtl")).unwrap();
    assert!(export_model(&dir.path("blocked.obj"), &scene).is_err());
    assert!(!dir.path("blocked.obj").exists());
}

#[test]
fn indices_of_a_second_object_continue_after_the_first() {
    let dir = TempDir::new("obj-two-objects");
    let (mut scene, mut history) = (Scene::new(), History::default());
    for name in ["first", "second"] {
        add(
            &mut scene,
            &mut history,
            name,
            NodeKind::Mesh(PrimitiveKind::Cube),
            None,
            Transform::IDENTITY,
        );
    }
    let path = dir.path("two.obj");
    export_model(&path, &scene).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let count = |prefix: &str| text.lines().filter(|l| l.starts_with(prefix)).count();
    assert_eq!((count("v "), count("vt "), count("vn ")), (16, 48, 12));
    let faces = faces_of(&text);
    for (k, line) in faces.iter().enumerate() {
        let (low, high) = if k < 6 { (0, 0) } else { (8, 24) };
        for corner in line.split(' ').skip(1) {
            let parts: Vec<usize> = corner.split('/').map(|n| n.parse().unwrap()).collect();
            assert!(parts[0] > low && parts[0] <= low + 8, "{line}");
            assert!(parts[1] > high && parts[1] <= high + 24, "{line}");
            assert_eq!(parts[2], k + 1, "{line}");
        }
    }
    // The file reads back as two objects of six faces.
    let model = import_model(&path).unwrap();
    assert_eq!(model.roots.len(), 2);
}

#[test]
fn only_a_few_libraries_are_read() {
    let dir = TempDir::new("obj-many-libraries");
    let mut obj = String::new();
    for i in 0..12 {
        write(&dir, &format!("l{i}.mtl"), &format!("newmtl m{i}\n"));
        obj.push_str(&format!("mtllib l{i}.mtl\n"));
    }
    obj.push_str(QUADS);
    for i in 0..12 {
        obj.push_str(&format!("usemtl m{i}\nf 1 2 3 4\n"));
    }
    write(&dir, "many.obj", &obj);
    let summary = import_model(&dir.path("many.obj")).unwrap().summary;
    assert_eq!((summary.materials, summary.unresolved_materials), (8, 4));
}

/// Not a test: writes a painted cube into `$SPACE3D_SAMPLE_DIR` for other programs to read
/// (`cargo test -p space3d-io --test obj_materials -- --ignored`).
#[test]
#[ignore = "writes files for external tools"]
fn write_painted_obj_for_external_tools() {
    let dir = std::env::var("SPACE3D_SAMPLE_DIR").expect("set SPACE3D_SAMPLE_DIR");
    let (scene, _) = two_tone();
    export_model(&std::path::Path::new(&dir).join("painted.obj"), &scene).unwrap();
}
