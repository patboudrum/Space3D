//! Materials: library commands (undo/redo, atomic refusals), per-object / per-face assignment,
//! interaction with modifiers and booleans, and the project format.

use serde_json::{Value, json};
use space3d_core::{
    AddMaterial, AddNode, ArrayParams, AssignMaterial, BooleanNodes, BooleanOp, History, Material,
    MaterialId, MaterialTarget, Modifier, ModifierKind, NodeId, NodeKind, PROJECT_VERSION,
    PrimitiveKind, RemoveMaterial, Scene, SceneError, SetMaterial, SetModifiers, Transform,
    scene_from_json, scene_to_json,
};

struct World {
    scene: Scene,
    history: History,
}

impl World {
    fn new() -> Self {
        Self {
            scene: Scene::new(),
            history: History::default(),
        }
    }

    fn mesh(&mut self, kind: PrimitiveKind) -> NodeId {
        let id = self.scene.allocate_id();
        let add = AddNode::new(id, "Obj", NodeKind::Mesh(kind));
        self.history.execute(&mut self.scene, add).unwrap();
        id
    }

    fn cube(&mut self) -> NodeId {
        self.mesh(PrimitiveKind::Cube)
    }

    fn material(&mut self, name: &str) -> MaterialId {
        let id = self.scene.allocate_material_id();
        let add = AddMaterial::new(id, Material::new(name));
        self.history.execute(&mut self.scene, add).unwrap();
        id
    }

    fn assign(&mut self, target: MaterialTarget, id: Option<MaterialId>) -> Result<(), SceneError> {
        let command = AssignMaterial::new(target, id);
        self.history.execute(&mut self.scene, command)
    }
}

#[test]
fn adding_a_material_is_undoable_and_ids_are_never_reused() {
    let mut w = World::new();
    let empty = w.scene.clone();
    let a = w.material("A");
    assert_eq!(w.scene.material(a).unwrap().name, "A");
    assert_eq!(w.scene.material_count(), 1);
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.material_count(), 0);
    w.history.redo(&mut w.scene).unwrap();
    assert!(w.scene.material(a).is_some());
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.materials().count(), empty.materials().count());
    let b = w.material("B");
    assert_ne!(a, b, "an undone material's id is not handed out again");
}

#[test]
fn a_new_material_can_be_assigned_in_the_same_step() {
    let mut w = World::new();
    let cube = w.cube();
    let before = w.scene.clone();
    let id = w.scene.allocate_material_id();
    let add =
        AddMaterial::new(id, Material::new("Hull")).assigned_to(MaterialTarget::face(cube, 2));
    w.history.execute(&mut w.scene, add).unwrap();
    let node = w.scene.node(cube).unwrap();
    assert_eq!(node.face_materials.get(&2), Some(&id));
    assert_eq!(node.material, None);

    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(
        w.scene.node(cube),
        before.node(cube),
        "one step undoes both"
    );
    assert_eq!(w.scene.material_count(), 0);
    w.history.redo(&mut w.scene).unwrap();
    assert_eq!(
        w.scene.material_in_slot(MaterialTarget::face(cube, 2)),
        Some(id)
    );
}

#[test]
fn objects_and_faces_are_assigned_independently_with_fallback() {
    let mut w = World::new();
    let cube = w.cube();
    let (red, blue) = (w.material("Red"), w.material("Blue"));
    w.assign(MaterialTarget::object(cube), Some(red)).unwrap();
    w.assign(MaterialTarget::face(cube, 3), Some(blue)).unwrap();

    let node = w.scene.node(cube).unwrap();
    assert_eq!(
        node.material_of_face(0),
        Some(red),
        "falls back to the object"
    );
    assert_eq!(node.material_of_face(3), Some(blue), "the override wins");
    assert_eq!(
        w.scene.material_uses(red),
        vec![MaterialTarget::object(cube)]
    );
    assert_eq!(
        w.scene.material_uses(blue),
        vec![MaterialTarget::face(cube, 3)]
    );

    // Clearing the face override falls back to the object's material again; undo brings it back.
    w.assign(MaterialTarget::face(cube, 3), None).unwrap();
    assert_eq!(w.scene.node(cube).unwrap().material_of_face(3), Some(red));
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.node(cube).unwrap().material_of_face(3), Some(blue));
    // Replacing a slot undoes to the previous material, not to nothing.
    w.assign(MaterialTarget::object(cube), Some(blue)).unwrap();
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.node(cube).unwrap().material, Some(red));
}

#[test]
fn editing_a_material_is_one_undo_step_and_everything_follows() {
    let mut w = World::new();
    let cube = w.cube();
    let m = w.material("M");
    w.assign(MaterialTarget::object(cube), Some(m)).unwrap();
    let mut edited = w.scene.material(m).unwrap().clone();
    edited.base_color = [1.0, 0.0, 0.0];
    edited.metallic = 1.0;
    edited.name = "Red metal".into();
    w.history
        .execute(&mut w.scene, SetMaterial::new(m, edited.clone()))
        .unwrap();
    assert_eq!(w.scene.material(m), Some(&edited));
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.material(m).unwrap().name, "M");
    assert_eq!(w.scene.node(cube).unwrap().material, Some(m));
}

#[test]
fn removing_a_material_unassigns_it_and_undo_restores_every_use() {
    let mut w = World::new();
    let (a, b) = (w.cube(), w.cube());
    let m = w.material("M");
    let other = w.material("Other");
    w.assign(MaterialTarget::object(a), Some(m)).unwrap();
    w.assign(MaterialTarget::face(a, 1), Some(m)).unwrap();
    w.assign(MaterialTarget::face(b, 4), Some(m)).unwrap();
    w.assign(MaterialTarget::object(b), Some(other)).unwrap();
    let before = w.scene.clone();

    w.history
        .execute(&mut w.scene, RemoveMaterial::new(m))
        .unwrap();
    assert!(w.scene.material(m).is_none());
    assert!(w.scene.material_uses(m).is_empty());
    assert_eq!(w.scene.node(a).unwrap().material, None);
    assert_eq!(
        w.scene.node(b).unwrap().material,
        Some(other),
        "others untouched"
    );

    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene, before, "scene restored exactly");
    w.history.redo(&mut w.scene).unwrap();
    assert!(w.scene.material(m).is_none());
}

#[test]
fn refused_edits_leave_no_trace() {
    let mut w = World::new();
    let cube = w.cube();
    let group = {
        let id = w.scene.allocate_id();
        let add = AddNode::new(id, "G", NodeKind::Group);
        w.history.execute(&mut w.scene, add).unwrap();
        id
    };
    let m = w.material("M");
    let before = w.scene.clone();
    let depth = w.history.undo_len();

    let mut bad = Material::new("bad");
    bad.roughness = 3.0;
    // Ids that were reserved but never added.
    let ghost = w.scene.allocate_material_id();
    let missing_node = w.scene.allocate_id();
    let fresh = w.scene.allocate_material_id();
    let results = [
        w.history
            .execute(&mut w.scene, AddMaterial::new(fresh, bad.clone())),
        w.history
            .execute(&mut w.scene, AddMaterial::new(m, Material::new("dup"))),
        w.history.execute(
            &mut w.scene,
            AddMaterial::new(fresh, Material::new("x")).assigned_to(MaterialTarget::face(cube, 99)),
        ),
        w.history.execute(
            &mut w.scene,
            AddMaterial::new(fresh, Material::new("x")).assigned_to(MaterialTarget::object(group)),
        ),
        w.history.execute(&mut w.scene, SetMaterial::new(m, bad)),
        w.history
            .execute(&mut w.scene, SetMaterial::new(ghost, Material::new("x"))),
        w.history.execute(&mut w.scene, RemoveMaterial::new(ghost)),
        w.history.execute(
            &mut w.scene,
            AssignMaterial::new(MaterialTarget::object(cube), Some(ghost)),
        ),
        w.history.execute(
            &mut w.scene,
            AssignMaterial::new(MaterialTarget::face(cube, 6), Some(m)),
        ),
        w.history.execute(
            &mut w.scene,
            AssignMaterial::new(MaterialTarget::object(group), Some(m)),
        ),
        w.history.execute(
            &mut w.scene,
            AssignMaterial::new(MaterialTarget::object(missing_node), Some(m)),
        ),
    ];
    for (i, result) in results.iter().enumerate() {
        assert!(result.is_err(), "case {i} was accepted");
    }
    assert_eq!(w.scene.materials().count(), before.materials().count());
    assert_eq!(w.scene.node(cube), before.node(cube));
    assert_eq!(w.history.undo_len(), depth, "no history entry");
}

#[test]
fn modifier_copies_share_the_material_of_their_source_face() {
    let mut w = World::new();
    let cube = w.cube();
    let m = w.material("M");
    w.assign(MaterialTarget::face(cube, 0), Some(m)).unwrap();
    let array = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 3,
        ..ArrayParams::default()
    }));
    w.history
        .execute(&mut w.scene, SetModifiers::new(cube, vec![array]))
        .unwrap();
    let node = w.scene.node(cube).unwrap();
    let shown = node.mesh().unwrap().face_count();
    assert_eq!(shown, 18, "3 copies of a cube");
    let painted = (0..shown as u32)
        .filter(|&f| node.material_of_face(node.base_face(f).unwrap()) == Some(m))
        .count();
    assert_eq!(painted, 3, "face 0 of each copy");
}

#[test]
fn a_boolean_keeps_the_object_material_and_forgets_face_overrides_until_undone() {
    let mut w = World::new();
    let target = w.cube();
    let tool = w.cube();
    {
        let node = w.scene.node(tool).unwrap().transform;
        assert_eq!(node, Transform::IDENTITY);
    }
    let move_tool = space3d_core::SetTransform::new(
        tool,
        Transform::from_translation(glam::DVec3::new(0.5, 0.5, 0.5)),
    );
    w.history.execute(&mut w.scene, move_tool).unwrap();
    let m = w.material("M");
    w.assign(MaterialTarget::object(target), Some(m)).unwrap();
    w.assign(MaterialTarget::face(target, 1), Some(m)).unwrap();
    let before = w.scene.clone();

    w.history
        .execute(
            &mut w.scene,
            BooleanNodes::new(target, tool, BooleanOp::Union),
        )
        .unwrap();
    let node = w.scene.node(target).unwrap();
    assert_eq!(node.material, Some(m));
    assert!(node.face_materials.is_empty());

    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene, before);
}

fn sample() -> Scene {
    let mut w = World::new();
    let a = w.cube();
    let b = w.mesh(PrimitiveKind::Sphere);
    let red = w.material("Rouge \"é\" 🚀");
    let blue = w.material("Blue");
    let ghost = w.material("ghost");
    w.history.undo(&mut w.scene).unwrap(); // leaves a hole in the id counter
    assert!(w.scene.material(ghost).is_none());
    let mut metal = Material::new("Metal");
    metal.base_color = [0.1, 0.2, 0.3];
    metal.metallic = 0.999;
    metal.roughness = 0.123_456_79;
    metal.emission = [0.25, 0.5, 0.75];
    metal.emission_strength = 12.5;
    metal.checker = true;
    metal.uv_scale = 3.5;
    w.history
        .execute(&mut w.scene, SetMaterial::new(red, metal))
        .unwrap();
    w.assign(MaterialTarget::object(a), Some(red)).unwrap();
    w.assign(MaterialTarget::face(a, 0), Some(blue)).unwrap();
    w.assign(MaterialTarget::face(a, 5), Some(red)).unwrap();
    w.assign(MaterialTarget::face(b, 7), Some(blue)).unwrap();
    w.scene
}

#[test]
fn materials_round_trip_exactly_through_the_project_file() {
    let scene = sample();
    let text = scene_to_json(&scene).unwrap();
    let loaded = scene_from_json(&text).unwrap();
    assert_eq!(loaded, scene);
    assert_eq!(scene_to_json(&loaded).unwrap(), text, "stable text");
    // The counter survives the reload: the id freed by the undo is still not reused.
    let mut loaded = loaded;
    let next = loaded.allocate_material_id();
    assert!(scene.materials().all(|(id, _)| id < next));
    assert!(next.raw() >= 3, "hole in the counter kept: {}", next.raw());
}

#[test]
fn files_without_materials_write_nothing_and_version_3_files_still_load() {
    let mut w = World::new();
    w.cube();
    let text = scene_to_json(&w.scene).unwrap();
    let mut doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["version"], PROJECT_VERSION);
    assert!(doc["scene"].get("materials").is_none());
    assert!(doc["scene"].get("next_material").is_none());
    assert!(doc["scene"]["nodes"][0].get("material").is_none());
    assert!(doc["scene"]["nodes"][0].get("face_materials").is_none());
    doc["version"] = json!(3);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert_eq!(loaded.material_count(), 0);
    assert_eq!(loaded.len(), 1);
}

#[test]
fn inconsistent_material_data_is_rejected() {
    let good: Value = serde_json::from_str(&scene_to_json(&sample()).unwrap()).unwrap();
    type Change = Box<dyn Fn(&mut Value)>;
    let broken: Vec<(&str, Change)> = vec![
        (
            "unknown object material",
            Box::new(|d| d["scene"]["nodes"][0]["material"] = json!(99)),
        ),
        (
            "unknown face material",
            Box::new(|d| d["scene"]["nodes"][0]["face_materials"][0] = json!([0, 99])),
        ),
        (
            "face painted twice",
            Box::new(|d| d["scene"]["nodes"][0]["face_materials"][1] = json!([0, 0])),
        ),
        (
            "duplicate id",
            Box::new(|d| {
                d["scene"]["materials"][1]["id"] = d["scene"]["materials"][0]["id"].clone()
            }),
        ),
        (
            "colour out of range",
            Box::new(|d| d["scene"]["materials"][0]["base_color"] = json!([2.0, 0.0, 0.0])),
        ),
        (
            "negative roughness",
            Box::new(|d| d["scene"]["materials"][0]["roughness"] = json!(-1.0)),
        ),
        (
            "wrong type",
            Box::new(|d| d["scene"]["materials"][0]["metallic"] = json!("high")),
        ),
        (
            "missing field",
            Box::new(|d| {
                d["scene"]["materials"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("uv_scale");
            }),
        ),
    ];
    for (name, change) in broken {
        let mut doc = good.clone();
        change(&mut doc);
        assert!(
            scene_from_json(&doc.to_string()).is_err(),
            "{name} was accepted"
        );
    }
    assert!(scene_from_json(&good.to_string()).is_ok());
}

#[test]
fn a_group_cannot_carry_a_material_in_a_file() {
    let mut w = World::new();
    let id = w.scene.allocate_id();
    let add = AddNode::new(id, "G", NodeKind::Group);
    w.history.execute(&mut w.scene, add).unwrap();
    w.material("M");
    let mut doc: Value = serde_json::from_str(&scene_to_json(&w.scene).unwrap()).unwrap();
    doc["scene"]["nodes"][0]["material"] = json!(0);
    assert!(scene_from_json(&doc.to_string()).is_err());
}

fn face_slots(w: &World, cube: NodeId) -> Vec<(u32, MaterialId)> {
    let node = w.scene.node(cube).unwrap();
    node.face_materials.iter().map(|(&f, &m)| (f, m)).collect()
}

#[test]
fn several_faces_get_a_material_in_one_undo_step_and_undo_restores_each() {
    let mut w = World::new();
    let cube = w.cube();
    let (old, new) = (w.material("Old"), w.material("New"));
    w.assign(MaterialTarget::face(cube, 1), Some(old)).unwrap();
    let before = w.scene.clone();
    let steps = w.history.undo_len();

    let faces = [0, 1, 4].map(|f| MaterialTarget::face(cube, f));
    let command = AssignMaterial::many(faces.to_vec(), Some(new));
    w.history.execute(&mut w.scene, command).unwrap();
    assert_eq!(w.history.undo_len(), steps + 1, "one step for three faces");
    assert_eq!(face_slots(&w, cube), [(0, new), (1, new), (4, new)]);

    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(
        face_slots(&w, cube),
        [(1, old)],
        "face 1 got its old material back"
    );
    assert_eq!(w.scene, before);
    w.history.redo(&mut w.scene).unwrap();
    assert_eq!(face_slots(&w, cube).len(), 3);
}

#[test]
fn a_face_listed_twice_and_clearing_several_faces_undo_cleanly() {
    let mut w = World::new();
    let cube = w.cube();
    let (a, b) = (w.material("A"), w.material("B"));
    w.assign(MaterialTarget::face(cube, 2), Some(a)).unwrap();
    let before = w.scene.clone();

    let twice = vec![MaterialTarget::face(cube, 2), MaterialTarget::face(cube, 2)];
    w.history
        .execute(&mut w.scene, AssignMaterial::many(twice, Some(b)))
        .unwrap();
    assert_eq!(face_slots(&w, cube), [(2, b)]);
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(
        w.scene, before,
        "the original material comes back, not the duplicate's"
    );

    let both = vec![MaterialTarget::face(cube, 2), MaterialTarget::face(cube, 3)];
    w.history
        .execute(&mut w.scene, AssignMaterial::many(both, None))
        .unwrap();
    assert!(face_slots(&w, cube).is_empty());
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene, before);
}

#[test]
fn assigning_to_several_faces_is_all_or_nothing() {
    let mut w = World::new();
    let cube = w.cube();
    let m = w.material("M");
    let before = w.scene.clone();
    let steps = w.history.undo_len();
    let with_bad_face = vec![
        MaterialTarget::face(cube, 0),
        MaterialTarget::face(cube, 99),
    ];
    let result = w
        .history
        .execute(&mut w.scene, AssignMaterial::many(with_bad_face, Some(m)));
    assert!(result.is_err());
    assert_eq!(w.scene, before, "face 0 was not painted");
    assert_eq!(w.history.undo_len(), steps);

    let id = w.scene.allocate_material_id();
    let add = AddMaterial::new(id, Material::new("X")).assigned_to_all([
        MaterialTarget::face(cube, 0),
        MaterialTarget::face(cube, 99),
    ]);
    assert!(w.history.execute(&mut w.scene, add).is_err());
    assert_eq!(w.scene.materials().count(), before.materials().count());
    assert_eq!(w.scene.node(cube), before.node(cube));
}

#[test]
fn a_new_material_goes_to_every_selected_face_in_one_step() {
    let mut w = World::new();
    let cube = w.cube();
    let before = w.scene.clone();
    let id = w.scene.allocate_material_id();
    let add = AddMaterial::new(id, Material::new("Hull"))
        .assigned_to_all([1, 2, 5].map(|f| MaterialTarget::face(cube, f)));
    w.history.execute(&mut w.scene, add).unwrap();
    assert_eq!(face_slots(&w, cube), [(1, id), (2, id), (5, id)]);
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.node(cube), before.node(cube));
    assert_eq!(w.scene.material_count(), 0);
}
