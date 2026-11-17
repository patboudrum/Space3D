//! Booleans between scene nodes: world transforms, one undo step, refusals, project round-trip.

use glam::{DQuat, DVec3};
use space3d_core::{
    AddNode, ArrayParams, BooleanNodes, BooleanOp, History, Modifier, ModifierKind, NodeId,
    NodeKind, PrimitiveKind, Scene, SceneError, SetModifiers, Transform, boolean_nodes,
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

    fn add(&mut self, kind: NodeKind, parent: Option<NodeId>, transform: Transform) -> NodeId {
        let id = self.scene.allocate_id();
        let command = AddNode::new(id, "Obj", kind)
            .under(parent)
            .with_transform(transform);
        self.history.execute(&mut self.scene, command).unwrap();
        id
    }

    fn cube(&mut self, x: f64, y: f64, z: f64) -> NodeId {
        let at = Transform::from_translation(DVec3::new(x, y, z));
        self.add(NodeKind::Mesh(PrimitiveKind::Cube), None, at)
    }

    fn run(&mut self, target: NodeId, tool: NodeId, op: BooleanOp) -> Result<(), SceneError> {
        self.history
            .execute(&mut self.scene, BooleanNodes::new(target, tool, op))
    }

    fn volume(&self, id: NodeId) -> f64 {
        self.scene.node(id).unwrap().mesh().unwrap().signed_volume()
    }
}

#[test]
fn boolean_replaces_the_target_removes_the_tool_and_is_one_undo_step() {
    let mut w = World::new();
    let (a, b) = (w.cube(0.0, 1.0, 0.0), w.cube(1.0, 2.0, 1.0));
    let before = w.scene.clone();
    let steps = w.history.undo_len();

    w.run(a, b, BooleanOp::Difference).unwrap();
    assert!((w.volume(a) - 7.0).abs() < 1e-9);
    assert!(!w.scene.contains(b), "the tool is consumed");
    assert_eq!(w.history.undo_len(), steps + 1);
    // The result is expressed in the target's local space: the node did not move.
    let node = w.scene.node(a).unwrap();
    assert_eq!(node.transform.translation, DVec3::new(0.0, 1.0, 0.0));
    assert_eq!(node.mesh().unwrap().bounds().unwrap().1, DVec3::ONE);

    assert_eq!(w.history.undo(&mut w.scene).unwrap(), Some("scene.boolean"));
    assert_eq!(
        w.scene, before,
        "undo restores meshes, ids and order exactly"
    );
    w.history.redo(&mut w.scene).unwrap();
    assert!((w.volume(a) - 7.0).abs() < 1e-9);
    assert!(!w.scene.contains(b));
}

#[test]
fn every_operation_uses_world_transforms() {
    for op in BooleanOp::ALL {
        let mut w = World::new();
        // The target is rotated, scaled and parented; the tool overlaps one of its corners.
        let group = w.add(
            NodeKind::Group,
            None,
            Transform::from_translation(DVec3::new(5.0, 0.0, 0.0)),
        );
        let turned = Transform {
            translation: DVec3::new(-5.0, 0.0, 0.0),
            rotation: DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2),
            scale: DVec3::splat(2.0),
        };
        let a = w.add(NodeKind::Mesh(PrimitiveKind::Cube), Some(group), turned);
        // In the world the target is the cube [-2, 2]^3 (volume 64); the tool is [-1, 1]^3 + 2.
        let b = w.cube(2.0, 2.0, 2.0);
        w.run(a, b, op).unwrap();
        // The mesh is stored in local units, 2x smaller: world volumes are 8x larger.
        let world = w.volume(a) * 8.0;
        let expected = match op {
            BooleanOp::Union => 64.0 + 8.0 - 1.0,
            BooleanOp::Difference => 64.0 - 1.0,
            BooleanOp::Intersection => 1.0,
        };
        assert!((world - expected).abs() < 1e-9, "{op:?}: {world}");
    }
}

#[test]
fn modifiers_are_baked_into_the_result() {
    let mut w = World::new();
    let (a, b) = (w.cube(0.0, 0.0, 0.0), w.cube(3.0, 0.0, 0.0));
    let array = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 2,
        relative: DVec3::new(1.5, 0.0, 0.0),
        constant: DVec3::ZERO,
        ..ArrayParams::default()
    }));
    w.history
        .execute(&mut w.scene, SetModifiers::new(a, vec![array]))
        .unwrap();
    // Shown: cubes at x = 0 and x = 3. The tool sits exactly on the copy.
    let before = w.scene.clone();
    w.run(a, b, BooleanOp::Difference).unwrap();
    let node = w.scene.node(a).unwrap();
    assert!(node.modifiers.is_empty() && node.evaluated.is_none());
    assert!(
        (w.volume(a) - 8.0).abs() < 1e-9,
        "only the original is left"
    );
    assert_eq!(node.mesh().unwrap().bounds().unwrap().1, DVec3::ONE);
    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene, before, "the stack and its cached mesh come back");
}

#[test]
fn refusals_leave_the_scene_and_the_history_untouched() {
    let mut w = World::new();
    let (a, b) = (w.cube(0.0, 0.0, 0.0), w.cube(1.0, 1.0, 1.0));
    let far = w.cube(50.0, 0.0, 0.0);
    let group = w.add(NodeKind::Group, None, Transform::IDENTITY);
    let plane = w.add(
        NodeKind::Mesh(PrimitiveKind::Plane),
        None,
        Transform::IDENTITY,
    );
    let parent = w.cube(1.0, 0.0, 0.0);
    let _child = w.add(NodeKind::Group, Some(parent), Transform::IDENTITY);
    let flat = w.add(
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform {
            scale: DVec3::new(1.0, 0.0, 1.0),
            ..Transform::IDENTITY
        },
    );
    let before = w.scene.clone();
    let steps = w.history.undo_len();
    let cases = [
        (a, a, BooleanOp::Union, "same object"),
        (a, group, BooleanOp::Union, "tool is not a mesh"),
        (group, a, BooleanOp::Union, "target is not a mesh"),
        (a, plane, BooleanOp::Difference, "open tool"),
        (plane, a, BooleanOp::Union, "open target"),
        (a, far, BooleanOp::Intersection, "empty result"),
        (a, parent, BooleanOp::Union, "tool with children"),
        (flat, a, BooleanOp::Union, "flattened target"),
        (a, flat, BooleanOp::Union, "flattened tool"),
    ];
    for (target, tool, op, why) in cases {
        assert!(w.run(target, tool, op).is_err(), "{why} must be refused");
        assert_eq!(w.scene, before, "{why}");
        assert_eq!(w.history.undo_len(), steps, "{why}");
    }
    assert!(boolean_nodes(&w.scene, a, b, BooleanOp::Union).is_ok());
    assert_eq!(
        w.scene, before,
        "computing a boolean does not edit the scene"
    );
}

#[test]
fn result_survives_a_project_round_trip() {
    let mut w = World::new();
    let big = w.cube(0.0, 0.0, 0.0);
    let small = w.add(
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform {
            scale: DVec3::splat(0.5),
            ..Transform::IDENTITY
        },
    );
    // A cavity: two shells in one mesh.
    w.run(big, small, BooleanOp::Difference).unwrap();
    let drill = w.add(
        NodeKind::Mesh(PrimitiveKind::Cylinder),
        None,
        Transform {
            scale: DVec3::new(0.2, 3.0, 0.2),
            ..Transform::IDENTITY
        },
    );
    w.run(big, drill, BooleanOp::Difference).unwrap();
    let json = scene_to_json(&w.scene).unwrap();
    let loaded = scene_from_json(&json).unwrap();
    let (saved, read) = (w.scene.node(big).unwrap(), loaded.node(big).unwrap());
    // Arbitrary coordinates (cylinder sines) must come back bit for bit.
    assert!(
        read.mesh().unwrap() == saved.mesh().unwrap(),
        "mesh changed on reload"
    );
    assert!(read.mesh().unwrap().is_closed());
}
