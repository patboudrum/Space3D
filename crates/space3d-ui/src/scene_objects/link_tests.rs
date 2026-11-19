//! A mirror that follows an object while a gizmo drags a transform (ADR-0137): the viewport shows
//! the plane as the drag leaves it, and the scene is not touched.

use glam::DVec3;
use space3d_core::{
    AddNode, Axis, History, MirrorParams, Modifier, ModifierKind, NodeKind, PlaneLink,
    PrimitiveKind, SetModifiers, SetTransform,
};

use super::*;

fn at(x: f64) -> Transform {
    Transform::from_translation(DVec3::new(x, 0.0, 0.0))
}

struct Fixture {
    scene: Scene,
    cube: NodeId,
    wall: NodeId,
    other: NodeId,
}

/// A cube (half-width 1 at the origin) mirrored around a wall standing at x = 5, plus an
/// unrelated node.
fn fixture() -> Fixture {
    let mut scene = Scene::new();
    let mut history = History::default();
    let [cube, wall, other] = [(); 3].map(|()| scene.allocate_id());
    let kinds = [
        (cube, NodeKind::Mesh(PrimitiveKind::Cube)),
        (wall, NodeKind::Group),
        (other, NodeKind::Mesh(PrimitiveKind::Cube)),
    ];
    for (id, kind) in kinds {
        history
            .execute(&mut scene, AddNode::new(id, "n", kind))
            .unwrap();
    }
    history
        .execute(&mut scene, SetTransform::new(wall, at(5.0)))
        .unwrap();
    let link = Some(PlaneLink {
        object: wall.raw(),
        axis: Axis::X,
    });
    let mirror = Modifier::new(ModifierKind::Mirror(MirrorParams {
        link,
        ..MirrorParams::default()
    }));
    history
        .execute(&mut scene, SetModifiers::new(cube, vec![mirror]))
        .unwrap();
    Fixture {
        scene,
        cube,
        wall,
        other,
    }
}

/// The furthest point along X of the mesh drawn for `node`, in its local space.
fn reach(objects: &[SceneObject], node: NodeId) -> f64 {
    let object = objects.iter().find(|o| o.node == node).unwrap();
    object
        .mesh
        .positions()
        .iter()
        .map(|p| p.x)
        .fold(f64::MIN, f64::max)
}

fn mesh_id(objects: &[SceneObject], node: NodeId) -> u64 {
    objects.iter().find(|o| o.node == node).unwrap().mesh.id()
}

fn collect_with(f: &Fixture, preview: Preview) -> Vec<SceneObject> {
    collect(&f.scene, None, (&[], &[]), preview, (&None, &None))
}

#[test]
fn the_mirror_follows_the_wall_while_it_is_dragged() {
    let f = fixture();
    assert_eq!(reach(&collect_with(&f, None), f.cube), 11.0, "recorded");
    let dragged = collect_with(&f, Some((f.wall, at(8.0))));
    assert_eq!(reach(&dragged, f.cube), 17.0, "plane at x = 8");
    assert_eq!(
        f.scene.node(f.wall).unwrap().transform.translation.x,
        5.0,
        "scene untouched"
    );
    assert_eq!(
        reach(&collect_with(&f, None), f.cube),
        11.0,
        "nothing cached by the preview"
    );
}

#[test]
fn the_mirror_follows_a_dragged_parent_of_the_wall() {
    let mut f = fixture();
    let mut history = History::default();
    let group = f.scene.allocate_id();
    history
        .execute(&mut f.scene, AddNode::new(group, "g", NodeKind::Group))
        .unwrap();
    history
        .execute(
            &mut f.scene,
            space3d_core::ReparentNode::new(f.wall, Some(group)),
        )
        .unwrap();
    let dragged = collect_with(&f, Some((group, at(3.0))));
    assert_eq!(reach(&dragged, f.cube), 17.0, "wall at 5 + 3");
}

#[test]
fn dragging_the_mirrored_object_itself_moves_the_plane_in_its_local_space() {
    let f = fixture();
    // The cube moves 2 towards the wall: the wall is now 3 away in the cube's own space.
    let dragged = collect_with(&f, Some((f.cube, at(2.0))));
    assert_eq!(reach(&dragged, f.cube), 7.0);
}

#[test]
fn dragging_something_else_leaves_the_mirror_and_its_mesh_alone() {
    let f = fixture();
    let before = mesh_id(&collect_with(&f, None), f.cube);
    let dragged = collect_with(&f, Some((f.other, at(40.0))));
    assert_eq!(mesh_id(&dragged, f.cube), before, "same mesh, same buffers");
    assert_eq!(reach(&dragged, f.cube), 11.0);
}

#[test]
fn a_drag_that_has_not_moved_yet_keeps_the_recorded_mesh() {
    let f = fixture();
    let before = mesh_id(&collect_with(&f, None), f.cube);
    let unmoved = collect_with(&f, Some((f.wall, at(5.0))));
    assert_eq!(mesh_id(&unmoved, f.cube), before);
}

#[test]
fn a_mirror_without_a_link_ignores_the_drag() {
    let mut f = fixture();
    let plain = Modifier::new(ModifierKind::Mirror(MirrorParams::default()));
    History::default()
        .execute(&mut f.scene, SetModifiers::new(f.cube, vec![plain]))
        .unwrap();
    let before = mesh_id(&collect_with(&f, None), f.cube);
    let dragged = collect_with(&f, Some((f.cube, at(2.0))));
    assert_eq!(mesh_id(&dragged, f.cube), before);
}

#[test]
fn a_stack_being_edited_follows_the_drag_too() {
    let f = fixture();
    // The stack in the panel has an array after the mirror that is not recorded yet.
    let mut live = f.scene.node(f.cube).unwrap().modifiers.clone();
    live.push(Modifier::new(ModifierKind::Array(Default::default())));
    let objects = collect(
        &f.scene,
        None,
        (&[], &[]),
        Some((f.wall, at(8.0))),
        (&None, &Some((f.cube, live))),
    );
    assert_eq!(
        reach(&objects, f.cube),
        35.0,
        "mirror at 8, then a copy one mirrored width (18) along"
    );
}
