//! "Follow object": the live link of a mirror plane (ADR-0132).

use glam::DVec3;
use space3d_core::{Axis, PlaneLink, Transform};

use super::*;

fn only_mirror(stack: &[Modifier]) -> MirrorParams {
    let ModifierKind::Mirror(p) = stack[0].kind else {
        panic!("still a mirror")
    };
    p
}

fn add_marker(h: &mut Harness, name: &str, at: DVec3) -> NodeId {
    let id = h.scene.allocate_id();
    let add = AddNode::new(id, name, NodeKind::Group).with_transform(Transform {
        translation: at,
        ..Transform::IDENTITY
    });
    h.history.execute(&mut h.scene, add).unwrap();
    id
}

fn linked_to(target: NodeId, axis: Axis) -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams {
        link: Some(PlaneLink {
            object: target.raw(),
            axis,
        }),
        ..MirrorParams::default()
    }))
}

/// Opens "Follow object" and clicks the `axis` button of `target`.
fn follow(h: &mut Harness, target: NodeId, axis: Axis) -> Vec<EditRequest> {
    let button = h.centre("follow-0");
    assert!(
        h.click(button).is_empty(),
        "opening the menu changes nothing"
    );
    h.frame(vec![]);
    let item = h.centre(&format!("follow-0-{}-{}", target.raw(), axis.id()));
    h.click(item)
}

fn has_mark(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

#[test]
fn following_an_object_stores_the_link_and_the_plane_in_one_step() {
    let mut h = Harness::cube(vec![mirror()]);
    let wall = add_marker(&mut h, "Wall", DVec3::new(0.0, 5.0, 0.0));
    let p = only_mirror(&one_stack(&follow(&mut h, wall, Axis::Y)));
    assert_eq!(
        p.link,
        Some(PlaneLink {
            object: wall.raw(),
            axis: Axis::Y
        })
    );
    assert_eq!((p.normal, p.offset), (Some(DVec3::Y), 5.0));
    assert_eq!(only_mirror(&h.stack()), p, "recorded: one step");
}

#[test]
fn following_what_is_already_followed_records_nothing() {
    let mut h = Harness::cube(vec![mirror()]);
    let wall = add_marker(&mut h, "Wall", DVec3::new(2.0, 0.0, 0.0));
    follow(&mut h, wall, Axis::X);
    assert!(follow(&mut h, wall, Axis::X).is_empty());
}

#[test]
fn another_axis_or_object_retargets_the_link() {
    let mut h = Harness::cube(vec![mirror()]);
    let a = add_marker(&mut h, "A", DVec3::new(2.0, 0.0, 0.0));
    let b = add_marker(&mut h, "B", DVec3::new(0.0, 7.0, 0.0));
    follow(&mut h, a, Axis::X);
    let p = only_mirror(&one_stack(&follow(&mut h, b, Axis::Y)));
    assert_eq!(p.link.map(|l| l.object), Some(b.raw()));
    assert_eq!((p.normal, p.offset), (Some(DVec3::Y), 7.0));
}

#[test]
fn unlinking_keeps_the_plane_where_the_object_left_it() {
    let mut h = Harness::cube(vec![mirror()]);
    let wall = add_marker(&mut h, "Wall", DVec3::new(2.0, 0.0, 0.0));
    follow(&mut h, wall, Axis::X);
    h.history
        .execute(
            &mut h.scene,
            space3d_core::SetTransform::new(
                wall,
                Transform {
                    translation: DVec3::new(6.0, 0.0, 0.0),
                    ..Transform::IDENTITY
                },
            ),
        )
        .unwrap();
    let button = h.centre("unlink-0");
    let p = only_mirror(&one_stack(&h.click(button)));
    assert_eq!(p.link, None);
    assert_eq!(
        (p.normal, p.offset),
        (Some(DVec3::X), 6.0),
        "the moved plane"
    );
    h.frame(vec![]);
    assert!(!has_mark(&h, "unlink-0"), "no link line any more");
}

#[test]
fn there_is_nothing_to_unlink_without_a_link() {
    let mut h = Harness::cube(vec![mirror()]);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(!has_mark(&h, "unlink-0"));
}

#[test]
fn the_plane_fields_are_inert_while_linked() {
    let mut h = Harness::cube(vec![mirror()]);
    let wall = add_marker(&mut h, "Wall", DVec3::new(2.0, 0.0, 0.0));
    follow(&mut h, wall, Axis::X);
    let combo = h.centre("axis-0");
    assert!(h.click(combo).is_empty());
    h.frame(vec![]);
    assert!(!has_mark(&h, "axis-0-y"), "the axis list stays closed");
    let centre = h.centre("center-0");
    assert!(h.click(centre).is_empty());
    h.frame(vec![]);
    assert!(!has_mark(&h, &format!("center-0-{}", wall.raw())));
    assert_eq!(only_mirror(&h.stack()).normal, Some(DVec3::X));
}

#[test]
fn the_link_line_names_the_object_and_survives_its_deletion() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![mirror()]);
        let wall = add_marker(&mut h, "Wall", DVec3::new(2.0, 0.0, 0.0));
        h.history
            .execute(
                &mut h.scene,
                SetModifiers::new(h.node, vec![linked_to(wall, Axis::Z)]),
            )
            .unwrap();
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        h.history
            .execute(&mut h.scene, space3d_core::RemoveNode::new(wall))
            .unwrap();
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}: dangling");
        }
        assert!(has_mark(&h, "unlink-0"), "a dangling link can still be cut");
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn the_link_line_text_is_in_both_languages() {
    space3d_i18n::set_language(Language::En);
    assert_eq!(strings::mirror_link("Wall", "X"), "Follows Wall (X)");
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(strings::mirror_link("Mur", "Y"), "Suit Mur (Y)");
    space3d_i18n::set_language(Language::En);
}
