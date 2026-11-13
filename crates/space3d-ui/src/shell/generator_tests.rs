//! Generators through the shell: adding, re-rolling, undo, refusals reported.

use space3d_core::{NodeKind, PrimitiveKind, Recipe, generators};

use super::*;

fn shell() -> Shell {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

fn add(shell: &mut Shell, parent: Option<NodeId>) -> NodeId {
    shell.apply(EditRequest::AddGenerated {
        generator: generators()[0].id(),
        parent,
    });
    shell.selection().unwrap()
}

fn recipe(shell: &Shell, id: NodeId) -> Recipe {
    shell.scene().node(id).unwrap().generator.clone().unwrap()
}

#[test]
fn adding_a_generator_creates_a_named_selected_node_in_one_undo_step() {
    let mut shell = shell();
    let before = shell.scene().len();
    let id = add(&mut shell, None);
    let node = shell.scene().node(id).unwrap();
    assert_eq!(node.name, "Pylon");
    assert!(node.generator.is_some() && node.edited.is_some());
    assert_eq!(shell.scene().len(), before + 1);
    // It stands on the ground: no extra lift.
    assert_eq!(node.transform.translation.y, 0.0);
    assert!(
        shell.scene_objects().iter().any(|o| o.node == id),
        "drawn in the viewport"
    );

    shell.undo();
    assert_eq!(shell.scene().len(), before);
    shell.redo();
    assert!(shell.scene().node(id).is_some());
}

#[test]
fn every_new_generator_gets_its_own_seed_and_a_reproducible_one() {
    let mut a = shell();
    let mut b = shell();
    let (a1, a2) = (add(&mut a, None), add(&mut a, None));
    assert_ne!(recipe(&a, a1).seed, recipe(&a, a2).seed);
    // Same ids in a fresh shell: same seeds, so the same models.
    let (b1, b2) = (add(&mut b, None), add(&mut b, None));
    assert_eq!(recipe(&a, a1).seed, recipe(&b, b1).seed);
    assert_eq!(recipe(&a, a2).seed, recipe(&b, b2).seed);
}

#[test]
fn a_generator_can_be_added_under_a_parent() {
    let mut shell = shell();
    shell.apply(EditRequest::Add {
        kind: NodeKind::Group,
        parent: None,
    });
    let group = shell.selection().unwrap();
    let id = add(&mut shell, Some(group));
    assert_eq!(shell.scene().node(id).unwrap().parent, Some(group));
}

#[test]
fn rerolling_is_one_undo_step_that_restores_the_previous_variation() {
    let mut shell = shell();
    let id = add(&mut shell, None);
    let first = recipe(&shell, id);
    let mesh = shell
        .scene()
        .node(id)
        .unwrap()
        .base_shared_mesh()
        .unwrap()
        .id();
    shell.apply(EditRequest::SelectFace(id, 3));

    shell.apply(EditRequest::SetGenerator {
        node: id,
        recipe: first.reroll().unwrap(),
    });
    assert_eq!(recipe(&shell, id), first.reroll().unwrap());
    assert_eq!(shell.face, None, "the old face index means nothing now");
    assert_ne!(
        shell
            .scene()
            .node(id)
            .unwrap()
            .base_shared_mesh()
            .unwrap()
            .id(),
        mesh
    );

    shell.undo();
    assert_eq!(recipe(&shell, id), first);
    assert_eq!(
        shell
            .scene()
            .node(id)
            .unwrap()
            .base_shared_mesh()
            .unwrap()
            .id(),
        mesh,
        "undo brings the previous GPU identity back"
    );
}

#[test]
fn a_bad_recipe_or_a_hand_made_object_is_refused_and_reported() {
    let mut shell = shell();
    let id = add(&mut shell, None);
    let good = recipe(&shell, id);
    let steps = shell.history.undo_len();

    let mut bad = good.clone();
    bad.generator = "nope".into();
    shell.apply(EditRequest::SetGenerator {
        node: id,
        recipe: bad,
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(recipe(&shell, id), good);

    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let cube = shell.selection().unwrap();
    let steps_with_cube = shell.history.undo_len();
    shell.apply(EditRequest::SetGenerator {
        node: cube,
        recipe: good,
    });
    assert!(shell.edit_error.is_some());
    assert!(shell.scene().node(cube).unwrap().generator.is_none());
    assert_eq!(shell.history.undo_len(), steps_with_cube);
    assert_eq!(steps_with_cube, steps + 1);
}

#[test]
fn a_generated_scene_survives_save_and_reload() {
    let mut shell = shell();
    let id = add(&mut shell, None);
    shell.apply(EditRequest::SetGenerator {
        node: id,
        recipe: recipe(&shell, id).reroll().unwrap(),
    });
    let text = space3d_core::scene_to_json(shell.scene()).unwrap();
    let back = space3d_core::scene_from_json(&text).unwrap();
    assert_eq!(
        back.node(id).unwrap().generator,
        shell.scene().node(id).unwrap().generator
    );
}
