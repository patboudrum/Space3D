//! Materials, normals and UVs in glTF: what is written, and what comes back.

mod common;

use common::{TempDir, add, f32s, write_glb};
use glam::DVec3;
use serde_json::{Value, json};
use space3d_core::{
    AddMaterial, ArrayParams, AssignMaterial, BooleanOp, BooleanParams, History, ImportNodes,
    Material, MaterialId, MaterialTarget, Modifier, ModifierKind, NodeId, NodeKind, PrimitiveKind,
    Scene, SetModifiers, Transform,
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

fn cube(scene: &mut Scene, history: &mut History, name: &str) -> NodeId {
    add(
        scene,
        history,
        name,
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::IDENTITY,
    )
}

/// A glossy, glowing, tinted material that uses every field glTF can carry.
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

fn plain(name: &str, color: [f32; 3]) -> Material {
    let mut m = Material::new(name);
    m.base_color = color;
    m
}

/// A cube painted `outer` everywhere except its face 2, which is `inner`.
fn two_tone() -> (Scene, NodeId, [MaterialId; 2]) {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let node = cube(&mut scene, &mut history, "box");
    let outer = paint(&mut scene, &mut history, plain("outer", [1.0, 0.0, 0.0]));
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
    (scene, node, [outer, inner])
}

fn glb(scene: &Scene, dir: &TempDir, file: &str) -> (Value, std::path::PathBuf) {
    let path = dir.path(file);
    export_model(&path, scene).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    (
        serde_json::from_slice(&bytes[20..20 + json_len]).unwrap(),
        path,
    )
}

fn index_count(json: &Value, primitive: &Value) -> u64 {
    let accessor = primitive["indices"].as_u64().unwrap() as usize;
    json["accessors"][accessor]["count"].as_u64().unwrap()
}

#[test]
fn export_writes_normals_and_uvs_like_the_viewport_shows_them() {
    let dir = TempDir::new("attributes");
    let (scene, node, _) = two_tone();
    let (json, path) = glb(&scene, &dir, "attrs.glb");
    let attributes = &json["meshes"][0]["primitives"][0]["attributes"];
    let flat = scene.node(node).unwrap().mesh().unwrap().flat_mesh();
    for name in ["POSITION", "NORMAL", "TEXCOORD_0"] {
        let accessor = attributes[name].as_u64().unwrap() as usize;
        assert_eq!(
            json["accessors"][accessor]["count"].as_u64().unwrap() as usize,
            flat.positions.len(),
            "{name}: one entry per corner"
        );
    }
    assert_eq!(
        json["accessors"][attributes["NORMAL"].as_u64().unwrap() as usize]["type"],
        "VEC3"
    );
    assert_eq!(
        json["accessors"][attributes["TEXCOORD_0"].as_u64().unwrap() as usize]["type"],
        "VEC2"
    );

    // Read it back with the real reader: the values are the flat mesh's.
    let (document, buffers, _) = {
        let bytes = std::fs::read(&path).unwrap();
        let parsed = gltf::Gltf::from_slice(&bytes).unwrap();
        let blob = parsed.blob.clone().unwrap();
        (parsed.document, vec![blob], ())
    };
    let primitive = document
        .meshes()
        .next()
        .unwrap()
        .primitives()
        .next()
        .unwrap();
    let reader = primitive.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
    let normals: Vec<[f32; 3]> = reader.read_normals().unwrap().collect();
    let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).unwrap().into_f32().collect();
    assert_eq!(normals, flat.normals);
    // The mesh keeps `v` upwards, glTF counts it from the top of the image.
    let expected: Vec<[f32; 2]> = flat.uvs.iter().map(|&[u, v]| [u, 1.0 - v]).collect();
    assert_eq!(uvs, expected);
    for n in normals {
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((length - 1.0).abs() < 1e-6, "unit normals, got {length}");
    }
}

#[test]
fn export_writes_one_primitive_per_material_with_its_parameters() {
    let dir = TempDir::new("primitives");
    let (scene, _, _) = two_tone();
    let (json, _) = glb(&scene, &dir, "two.glb");
    let primitives = json["meshes"][0]["primitives"].as_array().unwrap();
    assert_eq!(primitives.len(), 2);
    let mut by_name = std::collections::BTreeMap::new();
    for primitive in primitives {
        let material = &json["materials"][primitive["material"].as_u64().unwrap() as usize];
        by_name.insert(
            material["name"].as_str().unwrap().to_owned(),
            (index_count(&json, primitive), material.clone()),
        );
    }
    // A cube is 6 quads = 12 triangles: the painted face is 2 of them.
    assert_eq!(by_name["outer"].0, 5 * 2 * 3);
    assert_eq!(by_name["lacquer"].0, 2 * 3);

    let outer = &by_name["outer"].1;
    assert_eq!(
        outer["pbrMetallicRoughness"]["baseColorFactor"],
        json!([1.0, 0.0, 0.0, 1.0])
    );
    assert!(outer.get("extensions").is_none() && outer.get("emissiveFactor").is_none());

    let lacquer = &by_name["lacquer"].1;
    assert_eq!(lacquer["pbrMetallicRoughness"]["metallicFactor"], 0.75);
    assert_eq!(lacquer["pbrMetallicRoughness"]["roughnessFactor"], 0.375);
    assert_eq!(lacquer["emissiveFactor"], json!([0.5, 0.25, 0.0]));
    assert_eq!(
        lacquer["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"],
        12.0
    );
    assert_eq!(
        lacquer["extensions"]["KHR_materials_specular"]["specularFactor"],
        1.5
    );
    assert_eq!(
        lacquer["extensions"]["KHR_materials_clearcoat"]["clearcoatFactor"],
        0.875
    );
    assert_eq!(
        json["extensionsUsed"],
        json!([
            "KHR_materials_clearcoat",
            "KHR_materials_emissive_strength",
            "KHR_materials_specular"
        ])
    );
}

#[test]
fn a_scene_without_materials_writes_none() {
    let dir = TempDir::new("none");
    let (mut scene, mut history) = (Scene::new(), History::default());
    cube(&mut scene, &mut history, "plain");
    let (json, _) = glb(&scene, &dir, "plain.glb");
    assert!(json.get("materials").is_none() && json.get("extensionsUsed").is_none());
    assert!(json["meshes"][0]["primitives"][0].get("material").is_none());
    assert_eq!(json["meshes"][0]["primitives"].as_array().unwrap().len(), 1);
}

#[test]
fn objects_share_a_gltf_mesh_only_when_their_materials_agree() {
    let dir = TempDir::new("sharing");
    let (mut scene, mut history) = (Scene::new(), History::default());
    let a = cube(&mut scene, &mut history, "a");
    let b = cube(&mut scene, &mut history, "b");
    let c = cube(&mut scene, &mut history, "c");
    let red = paint(&mut scene, &mut history, plain("red", [1.0, 0.0, 0.0]));
    let blue = paint(&mut scene, &mut history, plain("blue", [0.0, 0.0, 1.0]));
    assign(&mut scene, &mut history, MaterialTarget::object(a), red);
    assign(&mut scene, &mut history, MaterialTarget::object(b), red);
    assign(&mut scene, &mut history, MaterialTarget::object(c), blue);
    let (json, _) = glb(&scene, &dir, "share.glb");
    assert_eq!(json["meshes"].as_array().unwrap().len(), 2);
    assert_eq!(json["nodes"][0]["mesh"], json["nodes"][1]["mesh"]);
    assert_ne!(json["nodes"][0]["mesh"], json["nodes"][2]["mesh"]);
    assert_eq!(
        json["materials"].as_array().unwrap().len(),
        2,
        "each material once"
    );
}

#[test]
fn modifier_copies_keep_the_material_of_their_source_face() {
    let dir = TempDir::new("copies");
    let (mut scene, mut history) = (Scene::new(), History::default());
    let node = cube(&mut scene, &mut history, "row");
    let paint_id = paint(&mut scene, &mut history, plain("accent", [0.0, 1.0, 0.0]));
    assign(
        &mut scene,
        &mut history,
        MaterialTarget::face(node, 0),
        paint_id,
    );
    history
        .execute(
            &mut scene,
            SetModifiers::new(
                node,
                vec![Modifier::new(ModifierKind::Array(ArrayParams {
                    count: 3,
                    relative: DVec3::X * 3.0,
                    constant: DVec3::ZERO,
                    ..ArrayParams::default()
                }))],
            ),
        )
        .unwrap();
    let (json, _) = glb(&scene, &dir, "row.glb");
    let primitives = json["meshes"][0]["primitives"].as_array().unwrap();
    let painted = primitives
        .iter()
        .find(|p| p.get("material").is_some())
        .unwrap();
    assert_eq!(
        index_count(&json, painted),
        3 * 2 * 3,
        "face 0 of each of the 3 copies"
    );
}

/// The material name on the triangle of the cube node `id` that lies on the face plane
/// `normal · x = 1` (a cube spans -1..1).
fn name_on_side(scene: &Scene, id: NodeId, normal: DVec3) -> Vec<String> {
    let node = scene.node(id).unwrap();
    let mesh = node.mesh().unwrap();
    mesh.faces()
        .filter(|&f| (mesh.face_centroid(f).dot(normal) - 1.0).abs() < 1e-5)
        .map(|f| match node.material_of_face(f.index() as u32) {
            Some(m) => scene.material(m).unwrap().name.clone(),
            None => "-".into(),
        })
        .collect()
}

#[test]
fn materials_survive_a_gltf_round_trip() {
    let dir = TempDir::new("round-trip");
    let (source, _, ids) = two_tone();
    let path = dir.path("two.glb");
    export_model(&path, &source).unwrap();
    let model = import_model(&path).unwrap();
    assert_eq!((model.materials.len(), model.summary.materials), (2, 2));

    let (mut scene, mut history) = (Scene::new(), History::default());
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    let root = command.first_root().unwrap();
    history.execute(&mut scene, command).unwrap();

    // Every carried parameter is exact (the values were chosen to be exact in f32).
    let original = source.material(ids[1]).unwrap();
    let back = scene
        .materials()
        .map(|(_, m)| m)
        .find(|m| m.name == "lacquer")
        .unwrap();
    for (got, want) in [
        (back.base_color.to_vec(), original.base_color.to_vec()),
        (back.emission.to_vec(), original.emission.to_vec()),
        (
            vec![back.metallic, back.roughness, back.emission_strength],
            vec![
                original.metallic,
                original.roughness,
                original.emission_strength,
            ],
        ),
        (
            vec![back.specular, back.clearcoat, back.clearcoat_roughness],
            vec![
                original.specular,
                original.clearcoat,
                original.clearcoat_roughness,
            ],
        ),
    ] {
        assert_eq!(got, want);
    }

    // The painted face is the same one (the cube's face 2 is the +side whose normal says so).
    let src_node = source.walk()[0].0;
    let mesh = source.node(src_node).unwrap().mesh().unwrap();
    let painted_normal = mesh.face_normal(space3d_mesh::FaceId::from_index(2));
    let side = painted_normal * 1.0;
    for sign in [
        DVec3::X,
        DVec3::NEG_X,
        DVec3::Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
    ] {
        let want = name_on_side(&source, src_node, sign);
        let got = name_on_side(&scene, root, sign);
        // A quad comes back as two triangles carrying the same material.
        let want_name = &want[0];
        assert!(
            got.iter().all(|n| n == want_name),
            "side {sign}: {got:?} vs {want:?}"
        );
        assert_eq!(got.len(), 2 * want.len());
    }
    assert!(
        name_on_side(&scene, root, side)
            .iter()
            .all(|n| n == "lacquer")
    );

    // One undo step takes the model *and* its materials away; redo brings them back.
    history.undo(&mut scene).unwrap();
    assert!(scene.is_empty() && scene.material_count() == 0);
    history.redo(&mut scene).unwrap();
    assert_eq!(scene.material_count(), 2);
}

/// A one-triangle-per-primitive GLB: `materials` and, for each primitive, its material index.
fn two_primitives(
    materials: Value,
    primitive_materials: [Option<usize>; 2],
    first: [u16; 3],
) -> (Value, Vec<u8>) {
    let mut bin = f32s(&[0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1.]);
    for i in first.into_iter().chain([0u16, 3, 1]) {
        bin.extend(i.to_le_bytes());
    }
    let primitive = |first_index: usize, material: Option<usize>| {
        let mut p = json!({"attributes": {"POSITION": 0}, "indices": 1 + first_index / 3});
        if let Some(m) = material {
            p["material"] = json!(m);
        }
        p
    };
    let doc = json!({
        "asset": {"version": "2.0"},
        "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [
            primitive(0, primitive_materials[0]), primitive(3, primitive_materials[1]),
        ]}],
        "materials": materials,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
             "min": [0, 0, 0], "max": [1, 1, 1]},
            {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"},
            {"bufferView": 2, "componentType": 5123, "count": 3, "type": "SCALAR"},
        ],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 48},
            {"buffer": 0, "byteOffset": 48, "byteLength": 6},
            {"buffer": 0, "byteOffset": 54, "byteLength": 6},
        ],
    });
    (doc, bin)
}

fn import_two(dir: &TempDir, materials: Value, which: [Option<usize>; 2]) -> (Scene, NodeId) {
    import_with(dir, materials, which, [0, 1, 2])
}

fn import_with(
    dir: &TempDir,
    materials: Value,
    which: [Option<usize>; 2],
    first: [u16; 3],
) -> (Scene, NodeId) {
    let (doc, bin) = two_primitives(materials, which, first);
    let path = dir.path("hand.glb");
    write_glb(&path, doc, &bin);
    let model = import_model(&path).unwrap();
    let mut scene = Scene::new();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    let root = command.first_root().unwrap();
    History::default().execute(&mut scene, command).unwrap();
    (scene, root)
}

#[test]
fn a_primitive_without_material_leaves_its_faces_unpainted() {
    let dir = TempDir::new("mixed");
    let (scene, root) = import_two(&dir, json!([{"name": "steel"}]), [Some(0), None]);
    let node = scene.node(root).unwrap();
    assert_eq!(
        node.material, None,
        "an object material would paint the bare faces too"
    );
    assert_eq!(node.face_materials.len(), 1);
    let (&face, &id) = node.face_materials.iter().next().unwrap();
    assert_eq!(scene.material(id).unwrap().name, "steel");
    assert_eq!(face, 0, "the first triangle's face");
    assert_eq!(node.material_of_face(1), None);
}

#[test]
fn one_material_for_every_face_goes_on_the_object() {
    let dir = TempDir::new("uniform");
    let (scene, root) = import_two(
        &dir,
        json!([{"name": "a"}, {"name": "b"}]),
        [Some(1), Some(1)],
    );
    let node = scene.node(root).unwrap();
    assert!(node.face_materials.is_empty());
    assert_eq!(scene.material(node.material.unwrap()).unwrap().name, "b");
    assert_eq!(
        scene.material_count(),
        1,
        "only materials that are used are imported"
    );
}

#[test]
fn hostile_material_values_are_clamped_and_named_safely() {
    let dir = TempDir::new("hostile");
    let long = "x".repeat(500);
    let materials = json!([{
        "name": long,
        "pbrMetallicRoughness": {
            "baseColorFactor": [7.0, -3.0, 0.5, 1.0], "metallicFactor": 9.0, "roughnessFactor": -1.0,
        },
        "emissiveFactor": [2.0, 0.0, 0.0],
        "extensions": {
            "KHR_materials_emissive_strength": {"emissiveStrength": 1.0e30},
            "KHR_materials_specular": {"specularFactor": 80.0},
            "KHR_materials_clearcoat": {"clearcoatFactor": 4.0, "clearcoatRoughnessFactor": "x"},
        },
    }, {"extensions": {"KHR_materials_emissive_strength": "nonsense", "KHR_materials_clearcoat": 3}}]);
    let (scene, _) = import_two(&dir, materials, [Some(0), Some(1)]);
    assert_eq!(scene.material_count(), 2);
    for (_, material) in scene.materials() {
        assert_eq!(material.validate(), Ok(()), "{}", material.name);
    }
    let first = scene
        .materials()
        .map(|(_, m)| m)
        .find(|m| m.name.starts_with('x'))
        .unwrap();
    assert_eq!(first.name.chars().count(), space3d_core::MAX_MATERIAL_NAME);
    assert_eq!(first.base_color, [1.0, 0.0, 0.5]);
    assert_eq!((first.metallic, first.roughness), (1.0, 0.0));
    assert_eq!(first.emission, [1.0, 0.0, 0.0]);
    assert_eq!(first.emission_strength, space3d_core::MAX_EMISSION_STRENGTH);
    assert_eq!((first.specular, first.clearcoat), (1.0, 1.0));
    assert_eq!(
        first.clearcoat_roughness, 0.0,
        "a malformed factor means glTF's default"
    );
    let unnamed = scene
        .materials()
        .map(|(_, m)| m)
        .find(|m| m.name == "Material 1")
        .unwrap();
    assert_eq!(
        unnamed.emission_strength, 1.0,
        "a malformed extension means the default"
    );
}

#[test]
fn dropping_a_degenerate_face_does_not_shift_the_materials() {
    let dir = TempDir::new("degenerate");
    // The first primitive's only triangle is degenerate and has material 0; the second has 1.
    let (scene, root) = import_with(
        &dir,
        json!([{"name": "gone"}, {"name": "kept"}]),
        [Some(0), Some(1)],
        [0, 0, 1],
    );
    let node = scene.node(root).unwrap();
    assert_eq!(node.base_mesh().unwrap().face_count(), 1);
    assert_eq!(scene.material(node.material.unwrap()).unwrap().name, "kept");
    assert_eq!(
        scene.material_count(),
        2,
        "the dropped face's material is still imported"
    );
}

#[test]
fn a_face_override_is_enough_to_stop_two_objects_sharing_a_gltf_mesh() {
    let dir = TempDir::new("override-sharing");
    let (mut scene, mut history) = (Scene::new(), History::default());
    let a = cube(&mut scene, &mut history, "a");
    cube(&mut scene, &mut history, "b");
    let red = paint(&mut scene, &mut history, plain("red", [1.0, 0.0, 0.0]));
    assign(&mut scene, &mut history, MaterialTarget::face(a, 1), red);
    let (json, _) = glb(&scene, &dir, "ov.glb");
    assert_eq!(json["meshes"].as_array().unwrap().len(), 2);
    assert_ne!(json["nodes"][0]["mesh"], json["nodes"][1]["mesh"]);
}

#[test]
fn faces_a_boolean_builds_take_the_object_material() {
    let dir = TempDir::new("boolean");
    let (mut scene, mut history) = (Scene::new(), History::default());
    let body = cube(&mut scene, &mut history, "body");
    let tool = add(
        &mut scene,
        &mut history,
        "tool",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::from_translation(DVec3::new(1.5, 0.0, 0.0)),
    );
    let steel = paint(&mut scene, &mut history, plain("steel", [0.5, 0.5, 0.5]));
    assign(
        &mut scene,
        &mut history,
        MaterialTarget::object(body),
        steel,
    );
    let cut = Modifier::new(ModifierKind::Boolean(BooleanParams {
        op: BooleanOp::Difference,
        tool: tool.raw(),
    }));
    history
        .execute(&mut scene, SetModifiers::new(body, vec![cut]))
        .unwrap();
    let shown = scene.node(body).unwrap();
    let evaluated = shown.evaluated.as_ref().expect("the boolean was evaluated");
    let has_new_faces =
        (0..shown.mesh().unwrap().face_count() as u32).any(|f| evaluated.base_face(f).is_none());
    assert!(has_new_faces, "the cut makes faces no base face produced");

    let (json, _) = glb(&scene, &dir, "cut.glb");
    // The body's mesh is the first one written; it has one primitive
    // (steel everywhere, cut faces included).
    let primitives = json["meshes"][0]["primitives"].as_array().unwrap();
    assert_eq!(primitives.len(), 1);
    assert!(
        primitives[0].get("material").is_some(),
        "cut faces are painted too"
    );
}

#[test]
fn a_hostile_number_of_materials_is_capped() {
    let dir = TempDir::new("flood");
    let count = space3d_core::MAX_MATERIALS + 4;
    let mut bin = f32s(&[0., 0., 0., 1., 0., 0., 0., 1., 0.]);
    bin.extend([0u16, 1, 2].into_iter().flat_map(u16::to_le_bytes));
    let primitives: Vec<Value> = (0..count)
        .map(|m| json!({"attributes": {"POSITION": 0}, "indices": 1, "material": m}))
        .collect();
    let doc = json!({
        "asset": {"version": "2.0"},
        "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": primitives}],
        "materials": (0..count).map(|m| json!({"name": format!("m{m}")})).collect::<Vec<_>>(),
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
             "min": [0, 0, 0], "max": [1, 1, 0]},
            {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"},
        ],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 36},
            {"buffer": 0, "byteOffset": 36, "byteLength": 6},
        ],
    });
    let path = dir.path("flood.glb");
    write_glb(&path, doc, &bin);
    let model = import_model(&path).unwrap();
    assert_eq!(model.materials.len(), space3d_core::MAX_MATERIALS);
    let mut scene = Scene::new();
    assert!(ImportNodes::new(&mut scene, model.roots, model.materials).is_ok());
}

/// Not a test: writes a painted cube into `$SPACE3D_SAMPLE_DIR` for other programs to read
/// (`cargo test -p space3d-io --test materials -- --ignored`).
#[test]
#[ignore = "writes files for external tools"]
fn write_painted_sample_for_external_tools() {
    let dir = std::env::var("SPACE3D_SAMPLE_DIR").expect("set SPACE3D_SAMPLE_DIR");
    let (scene, _, _) = two_tone();
    for file in ["painted.glb", "painted.gltf"] {
        export_model(&std::path::Path::new(&dir).join(file), &scene).unwrap();
    }
}
