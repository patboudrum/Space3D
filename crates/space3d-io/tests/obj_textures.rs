//! Base colour pictures in OBJ (`map_Kd`): what is written next to the file, what comes back,
//! and what a hostile `.mtl` can do.

mod common;

use std::path::Path;

use common::{TempDir, add};
use space3d_core::{
    AddImage, AddMaterial, AssignMaterial, History, ImportNodes, MAX_IMAGES, Material,
    MaterialTarget, NodeKind, PrimitiveKind, Scene, SceneImage, Transform,
};
use space3d_io::{ImportedModel, export_model, import_model};

/// A 3 × 2 picture with a distinct colour, and a see-through one, in every pixel.
fn picture(name: &str, seed: u8) -> SceneImage {
    let rgba: Vec<u8> = (0..6u8)
        .flat_map(|i| {
            [
                seed.wrapping_add(40 * i),
                200 - 30 * i,
                7 * i,
                if i == 4 { 99 } else { 255 },
            ]
        })
        .collect();
    SceneImage::new(name, 3, 2, rgba).unwrap()
}

/// A scene with one cube per `(material name, picture)`, each painted with its own material.
fn cubes(parts: &[(&str, &SceneImage)]) -> Scene {
    let (mut scene, mut history) = (Scene::new(), History::default());
    for (name, image) in parts {
        let cube = add(
            &mut scene,
            &mut history,
            name,
            NodeKind::Mesh(PrimitiveKind::Cube),
            None,
            Transform::IDENTITY,
        );
        let material = scene.allocate_material_id();
        let mut look = Material::new(*name);
        look.base_color = [0.5, 0.25, 1.0];
        history
            .execute(&mut scene, AddMaterial::new(material, look))
            .unwrap();
        let id = scene.allocate_image_id();
        history
            .execute(
                &mut scene,
                AddImage::new(id, (*image).clone()).used_by(material),
            )
            .unwrap();
        history
            .execute(
                &mut scene,
                AssignMaterial::new(MaterialTarget::object(cube), Some(material)),
            )
            .unwrap();
    }
    scene
}

fn load(model: ImportedModel) -> (Scene, History) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let command = ImportNodes::new(&mut scene, model.roots, model.materials)
        .unwrap()
        .with_images(&mut scene, model.images, &model.base_maps);
    history.execute(&mut scene, command).unwrap();
    (scene, history)
}

fn png(image: &SceneImage) -> Vec<u8> {
    image.to_png().unwrap()
}

/// A one-triangle OBJ using `material`, with `library` as the text of `lib.mtl`.
fn write_obj(dir: &TempDir, library: &str) -> std::path::PathBuf {
    std::fs::write(dir.path("lib.mtl"), library).unwrap();
    let path = dir.path("tri.obj");
    std::fs::write(
        &path,
        "mtllib lib.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\n\
         usemtl m\nf 1/1 2/2 3/3\n",
    )
    .unwrap();
    path
}

fn picture_count(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "png")
        })
        .count()
}

#[test]
fn a_base_map_survives_an_obj_round_trip() {
    let dir = TempDir::new("objtex-round-trip");
    let image = picture("bricks.png", 10);
    let source = cubes(&[("skin", &image)]);
    let path = dir.path("model.obj");
    let written = export_model(&path, &source).unwrap();
    assert_eq!(written.images, 1);

    let file = dir.path("model_bricks.png");
    assert_eq!(
        std::fs::read(&file).unwrap(),
        png(&image),
        "next to the .obj"
    );
    let mtl = std::fs::read_to_string(dir.path("model.mtl")).unwrap();
    assert!(mtl.contains("map_Kd model_bricks.png\n"), "{mtl}");

    let model = import_model(&path).unwrap();
    assert_eq!((model.summary.images, model.summary.skipped_images), (1, 0));
    let (mut scene, mut history) = load(model);
    let (id, back) = scene.images().next().unwrap();
    // The picture comes back under the name of its file.
    assert_eq!(back.name, "model_bricks.png");
    assert_eq!(
        (back.width(), back.height(), back.rgba()),
        (3, 2, image.rgba()),
        "same pixels, alpha included"
    );
    let (_, material) = scene.materials().next().unwrap();
    assert_eq!(material.base_map, Some(id));
    assert_eq!(material.base_color, [0.5, 0.25, 1.0], "the tint stays");

    history.undo(&mut scene).unwrap();
    assert_eq!((scene.image_count(), scene.material_count()), (0, 0));
    history.redo(&mut scene).unwrap();
    assert_eq!(scene.image_count(), 1);
}

#[test]
fn two_pictures_with_one_name_get_two_files_and_a_shared_one_is_written_once() {
    let dir = TempDir::new("objtex-names");
    let (a, b) = (picture("skin.png", 10), picture("skin.jpg", 90));
    let source = cubes(&[("one", &a), ("two", &b)]);
    let path = dir.path("m.obj");
    assert_eq!(export_model(&path, &source).unwrap().images, 2);
    assert_eq!(std::fs::read(dir.path("m_skin.png")).unwrap(), png(&a));
    assert_eq!(std::fs::read(dir.path("m_skin_2.png")).unwrap(), png(&b));
    let model = import_model(&path).unwrap();
    assert_eq!(model.images.len(), 2);

    // Two materials naming the same file read it once.
    let dir = TempDir::new("objtex-shared");
    std::fs::write(dir.path("wood.png"), png(&a)).unwrap();
    let path = write_obj(
        &dir,
        "newmtl m\nmap_Kd wood.png\nnewmtl n\nmap_Kd wood.png\n",
    );
    std::fs::write(
        &path,
        "mtllib lib.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl m\nf 1 2 3\nusemtl n\nf 3 2 1\n",
    )
    .unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!(model.images.len(), 1);
    assert_eq!(model.base_maps, vec![Some(0), Some(0)]);
}

#[test]
fn nothing_is_written_when_no_picture_is_used() {
    let dir = TempDir::new("objtex-none");
    let mut scene = Scene::new();
    let mut history = History::default();
    let cube = add(
        &mut scene,
        &mut history,
        "cube",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    let id = scene.allocate_material_id();
    history
        .execute(&mut scene, AddMaterial::new(id, Material::new("plain")))
        .unwrap();
    history
        .execute(
            &mut scene,
            AssignMaterial::new(MaterialTarget::object(cube), Some(id)),
        )
        .unwrap();
    // An image nobody uses is not written either.
    let unused = scene.allocate_image_id();
    history
        .execute(&mut scene, AddImage::new(unused, picture("idle.png", 1)))
        .unwrap();
    let path = dir.path("p.obj");
    assert_eq!(export_model(&path, &scene).unwrap().images, 0);
    assert_eq!(picture_count(&dir.path("")), 0);
    assert!(
        !std::fs::read_to_string(dir.path("p.mtl"))
            .unwrap()
            .contains("map_Kd")
    );
}

#[test]
fn a_picture_is_read_from_a_hand_written_library() {
    let dir = TempDir::new("objtex-hand");
    let image = picture("x", 30);
    std::fs::create_dir_all(dir.path("maps")).unwrap();
    std::fs::write(dir.path("maps/my skin.png"), png(&image)).unwrap();
    // Options, a space in the name, a Windows separator and a `./`.
    let path = write_obj(
        &dir,
        "newmtl m\nKd 0.5 0.5 0.5\nmap_Kd -s 2 2 1 -clamp on .\\maps\\my skin.png\n",
    );
    let model = import_model(&path).unwrap();
    assert_eq!(model.summary.images, 1);
    assert_eq!(model.images[0].name, "my skin.png");
    assert_eq!(model.images[0], {
        let mut same = image.clone();
        same.name = "my skin.png".into();
        same
    });
    assert_eq!(model.materials[0].base_color, [0.5; 3]);
}

#[test]
fn a_library_in_a_subfolder_looks_next_to_itself() {
    let dir = TempDir::new("objtex-sub");
    std::fs::create_dir_all(dir.path("lib")).unwrap();
    std::fs::write(dir.path("lib/t.png"), png(&picture("t", 5))).unwrap();
    std::fs::write(dir.path("lib/lib.mtl"), "newmtl m\nmap_Kd t.png\n").unwrap();
    let path = dir.path("tri.obj");
    std::fs::write(
        &path,
        "mtllib lib/lib.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl m\nf 1 2 3\n",
    )
    .unwrap();
    assert_eq!(import_model(&path).unwrap().summary.images, 1);
}

#[test]
fn an_absolute_path_falls_back_to_its_file_name() {
    let dir = TempDir::new("objtex-absolute");
    std::fs::write(dir.path("wood.png"), png(&picture("w", 5))).unwrap();
    for name in [
        r"C:\Users\someone\textures\wood.png",
        "/home/other/wood.png",
    ] {
        let path = write_obj(&dir, &format!("newmtl m\nmap_Kd {name}\n"));
        let model = import_model(&path).unwrap();
        assert_eq!(model.summary.images, 1, "{name}");
        assert_eq!(model.images[0].name, "wood.png");
    }
}

#[test]
fn what_cannot_be_used_leaves_a_plain_material() {
    let dir = TempDir::new("objtex-refused");
    let outside = TempDir::new("objtex-outside");
    std::fs::write(outside.path("secret.png"), png(&picture("s", 1))).unwrap();
    let good = png(&picture("g", 1));
    std::fs::write(dir.path("truncated.png"), &good[..good.len() / 2]).unwrap();
    std::fs::write(dir.path("photo.png"), b"\xff\xd8\xff\xe0 a jpeg, in fact").unwrap();
    std::fs::create_dir_all(dir.path("folder.png")).unwrap();
    let escape = format!(
        "../{}/secret.png",
        outside.path("").file_name().unwrap().to_string_lossy()
    );
    for (what, name) in [
        ("missing", "nowhere.png"),
        ("truncated", "truncated.png"),
        ("not a PNG", "photo.png"),
        ("a folder", "folder.png"),
        ("leaves the folder", escape.as_str()),
        ("leaves the folder (windows)", r"..\secret.png"),
    ] {
        let path = write_obj(&dir, &format!("newmtl m\nKd 0.5 0.5 0.5\nmap_Kd {name}\n"));
        let model = import_model(&path).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(model.summary.images, 0, "{what}");
        assert_eq!(model.summary.skipped_images, 1, "{what}");
        assert_eq!(model.base_maps, vec![None], "{what}");
        assert_eq!(model.materials[0].base_color, [0.5; 3], "{what}");
    }
}

#[test]
fn a_map_line_without_a_file_names_no_picture() {
    let dir = TempDir::new("objtex-nameless");
    let path = write_obj(&dir, "newmtl m\nmap_Kd -s 1 1 1\n");
    let model = import_model(&path).unwrap();
    assert_eq!((model.summary.images, model.summary.skipped_images), (0, 0));
}

#[test]
fn a_picture_of_an_unused_material_is_not_read() {
    let dir = TempDir::new("objtex-unused");
    std::fs::write(dir.path("a.png"), png(&picture("a", 1))).unwrap();
    let path = write_obj(&dir, "newmtl idle\nmap_Kd a.png\nnewmtl m\nKd 1 0 0\n");
    let model = import_model(&path).unwrap();
    assert_eq!((model.summary.images, model.summary.skipped_images), (0, 0));
}

#[test]
fn an_import_keeps_at_most_max_images_pictures() {
    let dir = TempDir::new("objtex-many");
    let mut library = String::new();
    let mut body = String::from("mtllib lib.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\n");
    let extra = 3;
    for i in 0..MAX_IMAGES + extra {
        std::fs::write(dir.path(&format!("t{i}.png")), png(&picture("t", i as u8))).unwrap();
        library += &format!("newmtl m{i}\nmap_Kd t{i}.png\n");
        body += &format!("usemtl m{i}\nf 1 2 3\n");
    }
    std::fs::write(dir.path("lib.mtl"), library).unwrap();
    let path = dir.path("many.obj");
    std::fs::write(&path, body).unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!(model.images.len(), MAX_IMAGES);
    assert_eq!(model.summary.skipped_images, extra);
    assert_eq!(
        model.base_maps.iter().filter(|m| m.is_some()).count(),
        MAX_IMAGES
    );
}

#[test]
fn a_picture_two_materials_share_is_written_once() {
    let dir = TempDir::new("objtex-export-shared");
    let image = picture("sky.png", 3);
    let mut scene = cubes(&[("one", &image)]);
    let mut history = History::default();
    // A second material over the same library image.
    let (shared, _) = scene
        .images()
        .next()
        .map(|(id, i)| (id, i.clone()))
        .unwrap();
    let cube = add(
        &mut scene,
        &mut history,
        "two",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    let material = scene.allocate_material_id();
    let mut look = Material::new("second");
    look.base_map = Some(shared);
    history
        .execute(&mut scene, AddMaterial::new(material, look))
        .unwrap();
    history
        .execute(
            &mut scene,
            AssignMaterial::new(MaterialTarget::object(cube), Some(material)),
        )
        .unwrap();
    let path = dir.path("s.obj");
    assert_eq!(export_model(&path, &scene).unwrap().images, 1);
    assert_eq!(picture_count(&dir.path("")), 1);
    let mtl = std::fs::read_to_string(dir.path("s.mtl")).unwrap();
    assert_eq!(mtl.matches("map_Kd s_sky.png").count(), 2, "{mtl}");
    let model = import_model(&path).unwrap();
    assert_eq!(
        (model.images.len(), model.base_maps),
        (1, vec![Some(0), Some(0)])
    );
}
