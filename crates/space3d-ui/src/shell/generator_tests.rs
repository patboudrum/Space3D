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
    assert!(
        shell.faces.is_empty(),
        "the old face index means nothing now"
    );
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

#[test]
fn adding_a_city_gives_a_ground_object_a_city_for_the_viewport_and_named_materials() {
    let mut shell = shell();
    shell.apply(EditRequest::AddGenerated {
        generator: space3d_core::CITY_ID,
        parent: None,
    });
    let id = shell.selection().unwrap();
    assert_eq!(shell.scene().node(id).unwrap().name, "City");
    assert!(shell.scene_objects().iter().any(|o| o.node == id), "ground");
    let cities = shell.scene_cities();
    assert_eq!(cities.len(), 1);
    assert_eq!(cities[0].node, id);
    assert!(cities[0].material.is_some(), "hull look");
    let windows = cities[0]
        .surfaces
        .iter()
        .find(|(s, _)| *s == space3d_core::Surface::Window)
        .expect("window material")
        .1;
    let library = shell.materials();
    let (_, material) = library.iter().find(|(m, _)| *m == windows).unwrap();
    assert_eq!(
        material.name, "Lit windows",
        "named in the current language"
    );

    // The same city as a plain mesh node is not instanced, and undo takes the city away.
    shell.undo();
    assert!(shell.scene_cities().is_empty());
    shell.redo();
    assert_eq!(shell.scene_cities().len(), 1);
}

#[test]
fn a_city_follows_its_node_while_it_is_dragged_and_stops_with_the_generator() {
    let mut shell = shell();
    shell.apply(EditRequest::AddGenerated {
        generator: space3d_core::CITY_ID,
        parent: None,
    });
    let id = shell.selection().unwrap();
    let moved = space3d_core::Transform::from_translation(glam::DVec3::new(50.0, 0.0, 0.0));
    shell.preview = Some((id, moved));
    assert_eq!(shell.scene_cities()[0].world.w_axis.x, 50.0);
    shell.preview = None;
    // Editing the ground by hand detaches the recipe: no more buildings.
    let mesh = shell
        .scene()
        .node(id)
        .unwrap()
        .base_shared_mesh()
        .unwrap()
        .clone();
    shell
        .history
        .execute(&mut shell.scene, space3d_core::SetMesh::new(id, mesh))
        .unwrap();
    assert!(shell.scene_cities().is_empty());
}

#[test]
fn adding_an_asteroid_field_gives_a_marker_object_and_a_field_for_the_viewport() {
    let mut shell = shell();
    shell.apply(EditRequest::AddGenerated {
        generator: space3d_core::ASTEROIDS_ID,
        parent: None,
    });
    let id = shell.selection().unwrap();
    assert_eq!(shell.scene().node(id).unwrap().name, "Asteroid field");
    assert!(shell.scene_objects().iter().any(|o| o.node == id), "marker");
    let fields = shell.scene_fields();
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].node, id);
    assert_eq!(fields[0].recipe.generator, space3d_core::ASTEROIDS_ID);
    assert!(shell.scene_cities().is_empty(), "not a city");

    // The field follows its node while it is dragged; undo takes it away.
    let moved = space3d_core::Transform::from_translation(glam::DVec3::new(50.0, 0.0, 0.0));
    shell.preview = Some((id, moved));
    assert_eq!(shell.scene_fields()[0].world.w_axis.x, 50.0);
    shell.preview = None;
    shell.undo();
    assert!(shell.scene_fields().is_empty());
    shell.redo();
    assert_eq!(shell.scene_fields().len(), 1);
}
