//! Generated objects: creation, re-generation, detaching on hand edits, and the project format.

use serde_json::{Value, json};
use space3d_core::{
    AddMaterial, AddNode, ArrayParams, AssignMaterial, BooleanNodes, BooleanOp, History, Material,
    MaterialTarget, Modifier, ModifierKind, NodeId, NodeKind, ParamValue, PrimitiveKind,
    ProjectError, Recipe, Scene, SceneError, SetGenerated, SetMesh, SetModifiers, generate_mesh,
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

    fn generated(&mut self, recipe: &Recipe) -> NodeId {
        let id = self.scene.allocate_id();
        let mesh = generate_mesh(recipe).unwrap();
        let add = AddNode::new(id, "Pylon", NodeKind::Mesh(PrimitiveKind::Cube))
            .with_generated(recipe.clone(), mesh);
        self.history.execute(&mut self.scene, add).unwrap();
        id
    }

    fn regenerate(&mut self, id: NodeId, recipe: &Recipe) -> Result<(), SceneError> {
        let mesh = generate_mesh(recipe)?;
        self.history
            .execute(&mut self.scene, SetGenerated::new(id, recipe.clone(), mesh))
    }
}

fn recipe(seed: u64) -> Recipe {
    Recipe::new("pylon", seed).unwrap()
}

fn polygons(scene: &Scene, id: NodeId) -> (Vec<glam::DVec3>, Vec<Vec<u32>>) {
    scene.node(id).unwrap().base_mesh().unwrap().to_polygons()
}

#[test]
fn adding_a_generated_node_is_one_undoable_step() {
    let mut w = World::new();
    let r = recipe(1);
    let id = w.generated(&r);
    let node = w.scene.node(id).unwrap();
    assert_eq!(node.generator.as_ref(), Some(&r));
    assert_eq!(
        node.base_mesh().unwrap().to_polygons(),
        r.generate().unwrap().to_polygons()
    );
    let added = w.scene.clone();

    w.history.undo(&mut w.scene).unwrap();
    assert!(w.scene.node(id).is_none() && w.scene.is_empty());
    w.history.redo(&mut w.scene).unwrap();
    assert_eq!(w.scene, added);
}

#[test]
fn only_a_mesh_node_can_be_generated() {
    let mut w = World::new();
    let id = w.scene.allocate_id();
    let r = recipe(1);
    let add = AddNode::new(id, "G", NodeKind::Group)
        .with_generated(r.clone(), generate_mesh(&r).unwrap());
    let before = w.scene.clone();
    assert_eq!(
        w.history.execute(&mut w.scene, add),
        Err(SceneError::NotAMesh(id))
    );
    assert_eq!(w.scene, before);
    assert_eq!(w.history.undo_len(), 0);
}

#[test]
fn regenerating_replaces_the_mesh_and_undo_restores_everything() {
    let mut w = World::new();
    let id = w.generated(&recipe(1));
    let steel = w.scene.allocate_material_id();
    w.history
        .execute(
            &mut w.scene,
            AddMaterial::new(steel, Material::new("Steel")).assigned_to(MaterialTarget::object(id)),
        )
        .unwrap();
    w.history
        .execute(
            &mut w.scene,
            AssignMaterial::new(MaterialTarget::face(id, 2), Some(steel)),
        )
        .unwrap();
    let array = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 2,
        ..ArrayParams::default()
    }));
    w.history
        .execute(&mut w.scene, SetModifiers::new(id, vec![array]))
        .unwrap();
    let before = w.scene.clone();

    let next = recipe(1).reroll().unwrap();
    w.regenerate(id, &next).unwrap();
    let node = w.scene.node(id).unwrap();
    assert_eq!(node.generator.as_ref(), Some(&next));
    assert_eq!(
        polygons(&w.scene, id),
        next.generate().unwrap().to_polygons()
    );
    assert_eq!(node.material, Some(steel), "the object keeps its material");
    assert!(
        node.face_materials.is_empty(),
        "face indices of the old mesh mean nothing now"
    );
    assert_ne!(w.scene, before);
    let after = w.scene.clone();

    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene, before);
    w.history.redo(&mut w.scene).unwrap();
    // Redo re-evaluates the modifiers, which gives the evaluated mesh a new GPU identity:
    // compare what the user sees, not that identity.
    let (redone, expected) = (w.scene.node(id).unwrap(), after.node(id).unwrap());
    assert_eq!(redone.generator, expected.generator);
    assert_eq!(redone.edited, expected.edited);
    assert_eq!(redone.modifiers, expected.modifiers);
    assert_eq!(
        redone.mesh().unwrap().to_polygons(),
        expected.mesh().unwrap().to_polygons()
    );
}

#[test]
fn regenerating_a_hand_made_node_is_refused_without_a_trace() {
    let mut w = World::new();
    let id = w.scene.allocate_id();
    w.history
        .execute(
            &mut w.scene,
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    // An id that existed and was removed: stable ids are never reused.
    let ghost = w.scene.allocate_id();
    let before = w.scene.clone();
    let steps = w.history.undo_len();
    assert!(matches!(
        w.regenerate(id, &recipe(1)),
        Err(SceneError::Generation(_))
    ));
    assert!(matches!(
        w.regenerate(ghost, &recipe(1)),
        Err(SceneError::NotFound(_))
    ));
    assert_eq!(w.scene, before);
    assert_eq!(w.history.undo_len(), steps);
}

#[test]
fn a_bad_recipe_never_reaches_the_scene() {
    let mut bad = recipe(1);
    bad.params.set("tiers", ParamValue::Int(500));
    assert!(matches!(
        generate_mesh(&bad),
        Err(SceneError::Generation(_))
    ));
    bad.generator = "nope".into();
    assert!(matches!(
        generate_mesh(&bad),
        Err(SceneError::Generation(_))
    ));
}

#[test]
fn editing_the_mesh_by_hand_detaches_the_generator_and_undo_reattaches_it() {
    let mut w = World::new();
    let id = w.generated(&recipe(3));
    let before = w.scene.clone();
    let moved = w.scene.node(id).unwrap().base_mesh().unwrap().clone();
    w.history
        .execute(
            &mut w.scene,
            SetMesh::new(id, space3d_core::SharedMesh::new(moved)),
        )
        .unwrap();
    assert!(w.scene.node(id).unwrap().generator.is_none());
    // Nothing left to re-roll: regenerating is refused rather than overwriting the edit.
    assert!(w.regenerate(id, &recipe(4)).is_err());
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene, before);
}

#[test]
fn a_boolean_detaches_the_generator_and_undo_reattaches_it() {
    let mut w = World::new();
    // One tier, no fins: two shells that only touch, which the boolean kernel accepts.
    let mut r = recipe(3);
    r.params.set("tiers", ParamValue::Int(1));
    r.params.set("fins", ParamValue::Bool(false));
    let id = w.generated(&r);
    let tool = w.scene.allocate_id();
    w.history
        .execute(
            &mut w.scene,
            AddNode::new(tool, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    let before = w.scene.clone();
    w.history
        .execute(&mut w.scene, BooleanNodes::new(id, tool, BooleanOp::Union))
        .unwrap();
    assert!(w.scene.node(id).unwrap().generator.is_none());
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene, before);
}

#[test]
fn the_project_round_trips_recipes_exactly_and_regenerates_the_same_mesh() {
    let mut w = World::new();
    let mut r = recipe(u64::MAX - 1).reroll().unwrap();
    r.locked.insert("twist".into());
    r.seed_locked = true;
    let id = w.generated(&r);
    let text = scene_to_json(&w.scene).unwrap();
    let back = scene_from_json(&text).unwrap();
    assert_eq!(back.node(id).unwrap().generator.as_ref(), Some(&r));
    assert_eq!(polygons(&back, id), polygons(&w.scene, id));
    assert_eq!(scene_to_json(&back).unwrap(), text);
    // The recipe still describes the stored mesh: re-rolling after a reload is meaningful.
    assert_eq!(
        back.node(id)
            .unwrap()
            .generator
            .as_ref()
            .unwrap()
            .generate()
            .unwrap()
            .to_polygons(),
        polygons(&back, id)
    );
}

#[test]
fn the_same_recipe_gives_the_same_project_text() {
    let build = || {
        let mut w = World::new();
        w.generated(&recipe(77));
        scene_to_json(&w.scene).unwrap()
    };
    assert_eq!(build(), build());
}

fn tampered(edit: impl FnOnce(&mut Value)) -> Result<Scene, ProjectError> {
    let mut w = World::new();
    w.generated(&recipe(5));
    let mut doc: Value = serde_json::from_str(&scene_to_json(&w.scene).unwrap()).unwrap();
    edit(&mut doc["scene"]["nodes"][0]);
    scene_from_json(&doc.to_string())
}

#[test]
fn inconsistent_generated_nodes_are_rejected_at_load() {
    assert!(tampered(|_| {}).is_ok());
    for (what, edit) in [
        (
            "unknown generator",
            Box::new(|n: &mut Value| n["generator"]["generator"] = json!("nope"))
                as Box<dyn FnOnce(&mut Value)>,
        ),
        (
            "out of range",
            Box::new(|n| n["generator"]["params"]["tiers"] = json!({"int": 99})),
        ),
        (
            "wrong type",
            Box::new(|n| n["generator"]["params"]["tiers"] = json!({"float": 3.0})),
        ),
        (
            "unknown parameter",
            Box::new(|n| n["generator"]["params"]["nope"] = json!({"int": 1})),
        ),
        (
            "unknown lock",
            Box::new(|n| n["generator"]["locked"] = json!(["nope"])),
        ),
        (
            "no mesh",
            Box::new(|n| {
                n.as_object_mut().unwrap().remove("mesh");
            }),
        ),
    ] {
        let err = tampered(edit)
            .err()
            .unwrap_or_else(|| panic!("{what} was accepted"));
        assert!(
            matches!(err, ProjectError::Invalid(_) | ProjectError::Malformed(_)),
            "{what}: {err}"
        );
    }
}

#[test]
fn a_version_4_project_without_generators_still_loads() {
    let mut w = World::new();
    let id = w.scene.allocate_id();
    w.history
        .execute(
            &mut w.scene,
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    let mut doc: Value = serde_json::from_str(&scene_to_json(&w.scene).unwrap()).unwrap();
    doc["version"] = json!(4);
    let loaded = scene_from_json(&doc.to_string()).unwrap();
    assert!(loaded.node(id).unwrap().generator.is_none());
}
