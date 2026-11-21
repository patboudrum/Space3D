//! Base colour textures in glTF: what is written, what comes back, and what a hostile file can do.

mod common;

use common::{TempDir, add, quad_doc, write_glb};
use serde_json::{Value, json};
use space3d_core::{
    AddImage, AddMaterial, AssignMaterial, History, ImportNodes, MAX_IMAGES, Material, MaterialId,
    MaterialTarget, NodeId, NodeKind, PrimitiveKind, Scene, SceneImage, Transform, base64,
};
use space3d_io::{ImportedModel, export_model, import_model};

/// A 3 × 2 picture with a distinct colour, and a see-through one, in every pixel.
fn picture(name: &str) -> SceneImage {
    let rgba: Vec<u8> = (0..6u8)
        .flat_map(|i| {
            [
                10 + 40 * i,
                200 - 30 * i,
                7 * i,
                if i == 4 { 99 } else { 255 },
            ]
        })
        .collect();
    SceneImage::new(name, 3, 2, rgba).unwrap()
}

/// A scene with one cube painted with a tinted material whose base map is `image`.
fn painted_cube(image: &SceneImage) -> (Scene, MaterialId) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let cube = add(
        &mut scene,
        &mut history,
        "cube",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    let material = scene.allocate_material_id();
    let mut look = Material::new("skin");
    look.base_color = [0.5, 0.25, 1.0];
    history
        .execute(&mut scene, AddMaterial::new(material, look))
        .unwrap();
    let id = scene.allocate_image_id();
    history
        .execute(
            &mut scene,
            AddImage::new(id, image.clone()).used_by(material),
        )
        .unwrap();
    history
        .execute(
            &mut scene,
            AssignMaterial::new(MaterialTarget::object(cube), Some(material)),
        )
        .unwrap();
    (scene, material)
}

/// Adds an imported model to a fresh scene the way the application does.
fn load(model: ImportedModel) -> (Scene, History) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let command = ImportNodes::new(&mut scene, model.roots, model.materials)
        .unwrap()
        .with_images(&mut scene, model.images, &model.base_maps);
    history.execute(&mut scene, command).unwrap();
    (scene, history)
}

#[test]
fn a_base_map_survives_a_round_trip_in_glb_and_gltf() {
    let dir = TempDir::new("tex-round-trip");
    let image = picture("bricks.png");
    let (source, _) = painted_cube(&image);
    for file in ["tex.glb", "tex.gltf"] {
        let path = dir.path(file);
        let written = export_model(&path, &source).unwrap();
        assert_eq!(written.images, 1, "{file}");
        let model = import_model(&path).unwrap();
        assert_eq!(
            (model.summary.images, model.summary.skipped_images),
            (1, 0),
            "{file}"
        );
        let (mut scene, mut history) = load(model);
        assert_eq!(scene.image_count(), 1);
        let (id, back) = scene.images().next().unwrap();
        // Same pixels, alpha included, and the picture keeps its name.
        assert_eq!(back, &image, "{file}");
        let (_, material) = scene.materials().next().unwrap();
        assert_eq!(material.base_map, Some(id), "{file}");
        assert_eq!(material.base_color, [0.5, 0.25, 1.0], "the tint stays");

        // One undo step removes the picture with its model; redo brings both back.
        history.undo(&mut scene).unwrap();
        assert_eq!((scene.image_count(), scene.material_count()), (0, 0));
        history.redo(&mut scene).unwrap();
        assert_eq!(scene.image_count(), 1);
        assert_eq!(scene.materials().next().unwrap().1.base_map, Some(id));
    }
}

#[test]
fn a_picture_shared_by_two_materials_is_written_and_read_once() {
    let dir = TempDir::new("tex-shared");
    let (mut scene, mut history) = (Scene::new(), History::default());
    let image_id = scene.allocate_image_id();
    history
        .execute(&mut scene, AddImage::new(image_id, picture("a.png")))
        .unwrap();
    for (i, name) in ["left", "right"].into_iter().enumerate() {
        let node = add(
            &mut scene,
            &mut history,
            name,
            NodeKind::Mesh(PrimitiveKind::Cube),
            None,
            Transform::IDENTITY,
        );
        let id = scene.allocate_material_id();
        let mut look = Material::new(name);
        look.base_color = [0.25 * (i + 1) as f32; 3];
        look.base_map = Some(image_id);
        history
            .execute(&mut scene, AddMaterial::new(id, look))
            .unwrap();
        history
            .execute(
                &mut scene,
                AssignMaterial::new(MaterialTarget::object(node), Some(id)),
            )
            .unwrap();
    }
    let path = dir.path("two.glb");
    assert_eq!(export_model(&path, &scene).unwrap().images, 1);
    let model = import_model(&path).unwrap();
    assert_eq!((model.images.len(), model.materials.len()), (1, 2));
    assert_eq!(model.base_maps, vec![Some(0), Some(0)]);
}

#[test]
fn an_image_no_material_uses_is_not_written() {
    let dir = TempDir::new("tex-unused");
    let (mut scene, mut history) = (Scene::new(), History::default());
    add(
        &mut scene,
        &mut history,
        "cube",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    );
    let id = scene.allocate_image_id();
    history
        .execute(&mut scene, AddImage::new(id, picture("lonely.png")))
        .unwrap();
    let path = dir.path("plain.glb");
    assert_eq!(export_model(&path, &scene).unwrap().images, 0);
    let model = import_model(&path).unwrap();
    assert!(model.images.is_empty());
}

/// The JSON chunk of a GLB.
fn glb_json(path: &std::path::Path) -> Value {
    let bytes = std::fs::read(path).unwrap();
    let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + len]).unwrap()
}

#[test]
fn the_exported_document_describes_the_picture_as_gltf_wants() {
    let dir = TempDir::new("tex-document");
    let (source, _) = painted_cube(&picture("bricks.png"));
    let path = dir.path("doc.glb");
    export_model(&path, &source).unwrap();
    let doc = glb_json(&path);
    assert_eq!(doc["images"][0]["mimeType"], "image/png");
    assert_eq!(doc["images"][0]["name"], "bricks.png");
    assert_eq!(doc["textures"][0]["source"], 0);
    assert_eq!(
        doc["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"],
        0
    );
    let views = doc["bufferViews"].as_array().unwrap();
    let view = &views[doc["images"][0]["bufferView"].as_u64().unwrap() as usize];
    assert!(view.get("target").is_none(), "{view}");
    // Every view starts on a multiple of 4 bytes, whatever the size of the file before it.
    for width in 1..=5u32 {
        let rgba: Vec<u8> = (0..width * 4).map(|i| (i * 37) as u8).collect();
        let (mut source, _) = painted_cube(&SceneImage::new("w", width, 1, rgba).unwrap());
        // A second, unpainted object: its views come after the picture's.
        let kind = NodeKind::Mesh(PrimitiveKind::Cube);
        let name = "after";
        add(
            &mut source,
            &mut History::default(),
            name,
            kind,
            None,
            Transform::IDENTITY,
        );
        export_model(&path, &source).unwrap();
        for v in glb_json(&path)["bufferViews"].as_array().unwrap() {
            assert_eq!(
                v["byteOffset"].as_u64().unwrap() % 4,
                0,
                "width {width}: {v}"
            );
        }
    }
    // A plain scene writes neither `images` nor `textures` (glTF forbids empty arrays).
    let (plain, _) = painted_cube(&picture("x.png"));
    let mut plain = plain;
    let (id, _) = plain.images().next().map(|(i, _)| (i, ())).unwrap();
    let mut history = History::default();
    history
        .execute(&mut plain, space3d_core::RemoveImage::new(id))
        .unwrap();
    let path = dir.path("none.glb");
    assert_eq!(export_model(&path, &plain).unwrap().images, 0);
    let doc = glb_json(&path);
    assert!(doc.get("images").is_none() && doc.get("textures").is_none());
    assert!(
        doc["materials"][0]["pbrMetallicRoughness"]
            .get("baseColorTexture")
            .is_none()
    );
}

/// A hand-made GLB: a quad whose material has `texture` as base colour texture. `files` are
/// appended to the binary buffer, each as a view (indices 2, 3, …).
fn textured(texture: Value, images: Value, textures: Value, files: &[&[u8]]) -> (Value, Vec<u8>) {
    let (mut doc, mut bin) = quad_doc(4, &[0, 1, 2, 0, 2, 3]);
    doc["meshes"][0]["primitives"][0]["material"] = json!(0);
    doc["materials"] = json!([{
        "name": "m",
        "pbrMetallicRoughness": {"baseColorFactor": [1, 0.5, 0.25, 1], "baseColorTexture": texture},
    }]);
    doc["images"] = images;
    doc["textures"] = textures;
    for file in files {
        bin.resize(bin.len().next_multiple_of(4), 0);
        let view = json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": file.len()});
        bin.extend_from_slice(file);
        doc["bufferViews"].as_array_mut().unwrap().push(view);
    }
    (doc, bin)
}

fn import_hand(dir: &TempDir, doc: Value, bin: &[u8]) -> ImportedModel {
    let path = dir.path("hand.glb");
    write_glb(&path, doc, bin);
    import_model(&path).unwrap()
}

/// A PNG image stored in buffer view `view`.
fn view_image(view: usize) -> Value {
    json!({"bufferView": view, "mimeType": "image/png"})
}

fn png() -> Vec<u8> {
    picture("p").to_png().unwrap()
}

#[test]
fn a_png_in_a_buffer_view_is_read() {
    let dir = TempDir::new("tex-view");
    let png = png();
    let (doc, bin) = textured(
        json!({"index": 0}),
        json!([view_image(2)]),
        json!([{"source": 0}]),
        &[&png],
    );
    let model = import_hand(&dir, doc, &bin);
    assert_eq!(model.images, vec![picture("Image 0")]);
    assert_eq!(model.base_maps, vec![Some(0)]);
    assert_eq!(model.materials[0].base_color, [1.0, 0.5, 0.25]);
    assert_eq!(model.summary.images, 1);
}

#[test]
fn a_png_in_a_data_uri_and_in_a_sibling_file_are_read() {
    let dir = TempDir::new("tex-uri");
    std::fs::write(dir.path("my skin.png"), png()).unwrap();
    let data = format!("data:image/png;base64,{}", base64::encode(&png()));
    for (uri, name) in [
        (data.as_str(), "Image 0"),
        ("my%20skin.png", "my%20skin.png"),
    ] {
        let (doc, bin) = textured(
            json!({"index": 0}),
            json!([{"uri": uri}]),
            json!([{"source": 0}]),
            &[],
        );
        let model = import_hand(&dir, doc, &bin);
        assert_eq!(model.images.len(), 1, "{uri}");
        assert_eq!(model.images[0].name, name);
        assert_eq!(model.images[0].rgba(), picture("x").rgba());
    }
}

#[test]
fn a_picture_that_cannot_be_used_leaves_a_plain_material_and_is_counted() {
    let dir = TempDir::new("tex-skipped");
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F', 0];
    let mut truncated = png();
    truncated.truncate(30);
    let cases: Vec<(&str, Value, Value, Vec<u8>)> = vec![
        (
            "jpeg",
            json!({"index": 0}),
            json!([view_image(2)]),
            jpeg.to_vec(),
        ),
        (
            "truncated png",
            json!({"index": 0}),
            json!([view_image(2)]),
            truncated,
        ),
        (
            "second UV set",
            json!({"index": 0, "texCoord": 1}),
            json!([view_image(2)]),
            png(),
        ),
        (
            "view without a mime type",
            json!({"index": 0}),
            json!([{"bufferView": 2}]),
            png(),
        ),
        (
            "missing file",
            json!({"index": 0}),
            json!([{"uri": "nowhere.png"}]),
            png(),
        ),
        (
            "outside the folder",
            json!({"index": 0}),
            json!([{"uri": "../escape.png"}]),
            png(),
        ),
        (
            "bad data uri",
            json!({"index": 0}),
            json!([{"uri": "data:image/png,abc"}]),
            png(),
        ),
    ];
    std::fs::write(dir.path("../escape.png"), png()).ok();
    for (what, texture, images, file) in cases {
        let (doc, bin) = textured(texture, images, json!([{"source": 0}]), &[&file]);
        let model = import_hand(&dir, doc, &bin);
        assert!(model.images.is_empty(), "{what}");
        assert_eq!(model.base_maps, vec![None], "{what}");
        assert_eq!(
            (model.summary.skipped_images, model.summary.materials),
            (1, 1),
            "{what}"
        );
        assert_eq!(model.summary.meshes, 1, "{what}: the model itself is kept");
    }
    let _ = std::fs::remove_file(dir.path("../escape.png"));
}

#[test]
fn a_view_that_runs_past_its_buffer_skips_the_texture() {
    let dir = TempDir::new("tex-long-view");
    let png = png();
    let (mut doc, bin) = textured(
        json!({"index": 0}),
        json!([view_image(2)]),
        json!([{"source": 0}]),
        &[&png],
    );
    doc["bufferViews"][2]["byteLength"] = json!(1 << 20);
    let model = import_hand(&dir, doc, &bin);
    assert!(model.images.is_empty());
    assert_eq!(model.summary.skipped_images, 1);
}

#[test]
fn a_dangling_texture_index_is_a_refusal_not_a_panic() {
    let dir = TempDir::new("tex-dangling");
    let (doc, bin) = textured(json!({"index": 5}), json!([]), json!([]), &[]);
    write_glb(&dir.path("bad.glb"), doc, &bin);
    // The parser checks the index: the file is refused, with a reason, and nothing panics.
    let err = import_model(&dir.path("bad.glb")).unwrap_err();
    assert!(
        matches!(err, space3d_io::ModelIoError::Invalid { .. }),
        "{err}"
    );
}

#[test]
fn too_many_pictures_keep_the_first_ones_and_count_the_rest() {
    let dir = TempDir::new("tex-many");
    let n = MAX_IMAGES + 3;
    let png = png();
    let (mut doc, bin) = textured(
        json!({"index": 0}),
        json!([view_image(2)]),
        json!([{"source": 0}]),
        &[&png],
    );
    doc["images"] = json!((0..n).map(|_| view_image(2)).collect::<Vec<_>>());
    doc["textures"] = json!((0..n).map(|i| json!({"source": i})).collect::<Vec<_>>());
    doc["materials"] = json!(
        (0..n)
            .map(|i| json!({"pbrMetallicRoughness": {"baseColorTexture": {"index": i}}}))
            .collect::<Vec<_>>()
    );
    // One primitive per material.
    let primitive = doc["meshes"][0]["primitives"][0].clone();
    doc["meshes"][0]["primitives"] = json!(
        (0..n)
            .map(|i| {
                let mut p = primitive.clone();
                p["material"] = json!(i);
                p
            })
            .collect::<Vec<_>>()
    );
    let model = import_hand(&dir, doc, &bin);
    assert_eq!(model.images.len(), MAX_IMAGES);
    assert_eq!(model.summary.skipped_images, 3);
    assert_eq!(
        model.base_maps.iter().filter(|m| m.is_none()).count(),
        3,
        "the materials past the limit keep a plain colour"
    );
}

#[test]
fn a_full_library_drops_the_pictures_it_cannot_hold_and_says_so() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    for i in 0..MAX_IMAGES - 1 {
        let id = scene.allocate_image_id();
        history
            .execute(&mut scene, AddImage::new(id, picture(&format!("{i}"))))
            .unwrap();
    }
    let mut model = {
        let dir = TempDir::new("tex-full");
        let (source, _) = painted_cube(&picture("a.png"));
        let path = dir.path("a.glb");
        export_model(&path, &source).unwrap();
        import_model(&path).unwrap()
    };
    // Two pictures for one free place: the second material's picture does not fit.
    model.images.push(picture("extra"));
    model.materials.push(Material::new("second"));
    model.base_maps.push(Some(1));
    let command = ImportNodes::new(&mut scene, model.roots, model.materials)
        .unwrap()
        .with_images(&mut scene, model.images, &model.base_maps);
    assert_eq!(command.dropped_images(), 1);
    history.execute(&mut scene, command).unwrap();
    assert_eq!(scene.image_count(), MAX_IMAGES);
    let maps: Vec<bool> = scene
        .materials()
        .map(|(_, m)| m.base_map.is_some())
        .collect();
    assert_eq!(maps.iter().filter(|&&m| m).count(), 1);
}

#[test]
fn imported_picture_ids_do_not_clash_with_later_ones() {
    let dir = TempDir::new("tex-ids");
    let (source, _) = painted_cube(&picture("a.png"));
    let path = dir.path("a.glb");
    export_model(&path, &source).unwrap();
    let (mut scene, _) = load(import_model(&path).unwrap());
    let (taken, _) = scene.images().next().unwrap();
    assert_ne!(scene.allocate_image_id(), taken);
    let _: NodeId = scene.walk()[0].0;
}
