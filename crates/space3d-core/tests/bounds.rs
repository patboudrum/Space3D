//! World-space bounds of objects (framing the camera on an import).

use glam::DVec3;
use space3d_core::{AddNode, History, NodeKind, PrimitiveKind, Scene, Transform};

const CUBE: NodeKind = NodeKind::Mesh(PrimitiveKind::Cube);

fn add(
    scene: &mut Scene,
    name: &str,
    kind: NodeKind,
    parent: Option<space3d_core::NodeId>,
    t: Transform,
) -> space3d_core::NodeId {
    let id = scene.allocate_id();
    let cmd = AddNode::new(id, name, kind).under(parent).with_transform(t);
    History::default().execute(scene, cmd).unwrap();
    id
}

fn near(a: DVec3, b: DVec3) -> bool {
    (a - b).length() < 1e-9
}

#[test]
fn a_moved_and_scaled_cube_is_boxed_in_world_space() {
    let mut scene = Scene::new();
    let id = add(
        &mut scene,
        "cube",
        CUBE,
        None,
        Transform {
            translation: DVec3::new(10.0, 0.0, -4.0),
            scale: DVec3::new(2.0, 1.0, 1.0),
            ..Transform::IDENTITY
        },
    );
    let (lo, hi) = scene.world_bounds(&[id]).unwrap();
    // The unit cube spans -0.5..0.5 (checked below against the mesh itself).
    let (mlo, mhi) = scene.node(id).unwrap().mesh().unwrap().bounds().unwrap();
    assert!(
        near(
            lo,
            DVec3::new(10.0, 0.0, -4.0) + mlo * DVec3::new(2.0, 1.0, 1.0)
        ),
        "{lo}"
    );
    assert!(
        near(
            hi,
            DVec3::new(10.0, 0.0, -4.0) + mhi * DVec3::new(2.0, 1.0, 1.0)
        ),
        "{hi}"
    );
}

#[test]
fn children_follow_their_parent_and_an_empty_group_has_no_box() {
    let mut scene = Scene::new();
    let group = add(
        &mut scene,
        "group",
        NodeKind::Group,
        None,
        Transform::from_translation(DVec3::new(0.0, 100.0, 0.0)),
    );
    assert_eq!(scene.world_bounds(&[group]), None, "no geometry");
    assert_eq!(scene.world_bounds(&[]), None);
    let child = add(&mut scene, "c", CUBE, Some(group), Transform::IDENTITY);
    let (lo, hi) = scene.world_bounds(&[group]).unwrap();
    let (clo, chi) = scene.node(child).unwrap().mesh().unwrap().bounds().unwrap();
    assert!(near(lo, clo + DVec3::Y * 100.0) && near(hi, chi + DVec3::Y * 100.0));
}

#[test]
fn two_roots_give_the_union() {
    let mut scene = Scene::new();
    let a = add(
        &mut scene,
        "a",
        CUBE,
        None,
        Transform::from_translation(DVec3::X * -5.0),
    );
    let b = add(
        &mut scene,
        "b",
        CUBE,
        None,
        Transform::from_translation(DVec3::X * 5.0),
    );
    let (lo, hi) = scene.world_bounds(&[a, b]).unwrap();
    let (clo, chi) = scene.node(a).unwrap().mesh().unwrap().bounds().unwrap();
    assert!((lo.x - (clo.x - 5.0)).abs() < 1e-9 && (hi.x - (chi.x + 5.0)).abs() < 1e-9);
    let only_a = scene.world_bounds(&[a]).unwrap();
    assert!(
        only_a.1.x < 0.0,
        "the second root is left out when not asked"
    );
}
