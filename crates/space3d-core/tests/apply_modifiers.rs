//! "Apply" the modifier stack: the shown mesh becomes the base mesh, in one undo step.

use glam::DVec3;
use space3d_core::{
    AddMaterial, AddNode, ApplyModifiers, ArrayParams, AssignMaterial, Axis, History, Material,
    MaterialId, MaterialTarget, MirrorParams, Modifier, ModifierKind, NodeId, NodeKind,
    PrimitiveKind, Recipe, Scene, SceneError, SetMesh, SetModifiers, generate_mesh,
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

    fn cube(&mut self) -> NodeId {
        let id = self.scene.allocate_id();
        let add = AddNode::new(id, "Obj", NodeKind::Mesh(PrimitiveKind::Cube));
        self.history.execute(&mut self.scene, add).unwrap();
        id
    }

    fn stack(&mut self, id: NodeId, stack: Vec<Modifier>) {
        let set = SetModifiers::new(id, stack);
        self.history.execute(&mut self.scene, set).unwrap();
    }

    fn paint(&mut self, id: NodeId, face: u32) -> MaterialId {
        let m = self.scene.allocate_material_id();
        let add =
            AddMaterial::new(m, Material::new("M")).assigned_to(MaterialTarget::face(id, face));
        self.history.execute(&mut self.scene, add).unwrap();
        m
    }

    fn apply(&mut self, id: NodeId) -> Result<(), SceneError> {
        self.history
            .execute(&mut self.scene, ApplyModifiers::new(id))
    }
}

fn array(count: u32) -> Modifier {
    Modifier::new(ModifierKind::Array(ArrayParams {
        count,
        relative: DVec3::new(1.5, 0.0, 0.0),
        constant: DVec3::ZERO,
        ..ArrayParams::default()
    }))
}

fn mirror() -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        axis: Axis::X,
        ..MirrorParams::default()
    }))
}

#[test]
fn the_shown_mesh_becomes_the_base_and_one_undo_restores_everything() {
    let mut w = World::new();
    let id = w.cube();
    w.stack(id, vec![array(3)]);
    let before = w.scene.clone();
    let shown = w.scene.node(id).unwrap().mesh().unwrap().to_polygons();

    w.apply(id).unwrap();
    let node = w.scene.node(id).unwrap();
    assert!(node.modifiers.is_empty() && node.evaluated.is_none());
    assert_eq!(node.base_mesh().unwrap().to_polygons(), shown);
    assert_eq!(node.mesh().unwrap().face_count(), 18);

    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene, before, "one undo step puts the stack back");
    w.history.redo(&mut w.scene).unwrap();
    assert_eq!(
        w.scene.node(id).unwrap().base_mesh().unwrap().to_polygons(),
        shown
    );
}

#[test]
fn the_whole_stack_is_baked_in_order() {
    let mut w = World::new();
    let id = w.cube();
    w.stack(id, vec![array(2), mirror()]);
    let shown = w.scene.node(id).unwrap().mesh().unwrap().to_polygons();
    assert_eq!(shown.1.len(), 24, "two cubes, mirrored");
    w.apply(id).unwrap();
    let node = w.scene.node(id).unwrap();
    assert_eq!(node.base_mesh().unwrap().to_polygons(), shown);
    assert!(node.modifiers.is_empty());
}

#[test]
fn disabled_modifiers_stay_and_stay_off() {
    let mut w = World::new();
    let id = w.cube();
    let mut off = mirror();
    off.enabled = false;
    w.stack(id, vec![array(2), off]);
    w.apply(id).unwrap();
    let node = w.scene.node(id).unwrap();
    assert_eq!(node.modifiers, vec![off]);
    assert!(
        node.evaluated.is_none(),
        "a disabled modifier shows nothing"
    );
    assert_eq!(node.mesh().unwrap().face_count(), 12);
}

#[test]
fn per_face_materials_follow_their_faces_into_the_copies() {
    let mut w = World::new();
    let id = w.cube();
    let m = w.paint(id, 0);
    w.stack(id, vec![array(3)]);
    let before = w.scene.clone();
    w.apply(id).unwrap();
    let node = w.scene.node(id).unwrap();
    let painted: Vec<u32> = node.face_materials.keys().copied().collect();
    assert_eq!(painted.len(), 3, "face 0 of each copy");
    assert!(node.face_materials.values().all(|&v| v == m));
    // What is shown is unchanged: the same faces carry the same material.
    let shown = |scene: &Scene| -> Vec<bool> {
        let node = scene.node(id).unwrap();
        (0..node.mesh().unwrap().face_count() as u32)
            .map(|f| node.material_of_face(node.base_face(f).unwrap()) == Some(m))
            .collect()
    };
    assert_eq!(shown(&w.scene), shown(&before));
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.node(id).unwrap().face_materials.len(), 1);
}

#[test]
fn applying_detaches_the_generator() {
    let mut w = World::new();
    let recipe = Recipe::new("pylon", 7).unwrap();
    let id = w.scene.allocate_id();
    let add = AddNode::new(id, "Pylon", NodeKind::Mesh(PrimitiveKind::Cube))
        .with_generated(recipe.clone(), generate_mesh(&recipe).unwrap());
    w.history.execute(&mut w.scene, add).unwrap();
    w.stack(id, vec![array(2)]);
    w.apply(id).unwrap();
    assert!(w.scene.node(id).unwrap().generator.is_none());
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.node(id).unwrap().generator, Some(recipe));
}

#[test]
fn refusals_leave_the_scene_untouched() {
    let mut w = World::new();
    let id = w.cube();
    let before = w.scene.clone();
    assert!(
        matches!(w.apply(id), Err(SceneError::NoModifierToApply)),
        "empty stack"
    );
    let mut off = array(2);
    off.enabled = false;
    w.stack(id, vec![off]);
    let before_off = w.scene.clone();
    assert!(
        matches!(w.apply(id), Err(SceneError::NoModifierToApply)),
        "all disabled"
    );
    assert_eq!(w.scene, before_off);
    assert_ne!(w.scene, before);

    let group = w.scene.allocate_id();
    w.history
        .execute(&mut w.scene, AddNode::new(group, "G", NodeKind::Group))
        .unwrap();
    assert_eq!(w.apply(group), Err(SceneError::NotAMesh(group)));
    let ghost = w.scene.allocate_id();
    assert_eq!(w.apply(ghost), Err(SceneError::NotFound(ghost)));
}

#[test]
fn an_edited_base_is_the_one_that_is_baked() {
    let mut w = World::new();
    let id = w.cube();
    let moved = w.scene.node(id).unwrap().base_mesh().unwrap().clone();
    w.history
        .execute(
            &mut w.scene,
            SetMesh::new(id, space3d_core::SharedMesh::new(moved)),
        )
        .unwrap();
    w.stack(id, vec![array(2)]);
    w.apply(id).unwrap();
    assert_eq!(
        w.scene.node(id).unwrap().base_mesh().unwrap().face_count(),
        12
    );
}

#[test]
fn a_material_assignment_after_applying_still_works() {
    let mut w = World::new();
    let id = w.cube();
    w.stack(id, vec![array(2)]);
    w.apply(id).unwrap();
    let m = w.scene.allocate_material_id();
    w.history
        .execute(&mut w.scene, AddMaterial::new(m, Material::new("N")))
        .unwrap();
    // Face 11 only exists since the stack was baked.
    w.history
        .execute(
            &mut w.scene,
            AssignMaterial::new(MaterialTarget::face(id, 11), Some(m)),
        )
        .unwrap();
}
