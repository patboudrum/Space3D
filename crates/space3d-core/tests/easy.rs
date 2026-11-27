//! Easy mode (P9.1): a whole scene from two choices, in one undo step, the same everywhere.

use space3d_core::{
    AddNode, Batch, Command, EasyAmbience, EasyChoice, EasyNames, EasyShip, History, NodeId,
    NodeKind, PostParams, PrimitiveKind, RemoveNode, Scene, SceneError, WorldParams, compose_easy,
    scene_to_json,
};

/// The project as JSON without the id counter (ids are never reused, so it only grows).
fn snapshot(scene: &Scene) -> serde_json::Value {
    let mut json: serde_json::Value = serde_json::from_str(&scene_to_json(scene).unwrap()).unwrap();
    json["scene"].as_object_mut().unwrap().remove("next_id");
    json
}

fn choice(ship: EasyShip, ambience: EasyAmbience) -> EasyChoice {
    EasyChoice {
        ship,
        ambience,
        variation: 0,
    }
}

fn names() -> EasyNames {
    EasyNames {
        group: "Easy".into(),
        ship: "Ship".into(),
        city: "City".into(),
        station: "Station".into(),
        debris: "Debris".into(),
        ground: "Ground".into(),
        planet: "Planet".into(),
        star: "Star".into(),
        light: "Sun".into(),
        surfaces: Vec::new(),
    }
}

fn build(scene: &mut Scene, history: &mut History, c: EasyChoice, replace: &[NodeId]) -> NodeId {
    let easy = compose_easy(scene, c, &names(), replace).unwrap();
    let group = easy.group;
    history.execute(scene, easy.command).unwrap();
    group
}

/// Numbers of ships (generated), planets, stars and lights among the children of `group`.
fn kinds(scene: &Scene, group: NodeId) -> (usize, usize, usize, usize) {
    let mut found = (0, 0, 0, 0);
    for &id in scene.children(Some(group)) {
        let node = scene.node(id).unwrap();
        found.0 += usize::from(node.generator.is_some());
        found.1 += usize::from(node.planet.is_some());
        found.2 += usize::from(node.star.is_some());
        found.3 += usize::from(node.light.is_some());
    }
    found
}

#[test]
fn a_scene_has_a_ship_a_star_a_light_and_a_planet_unless_it_is_a_nebula() {
    for ship in EasyShip::ALL {
        for ambience in EasyAmbience::ALL {
            let (mut scene, mut history) = (Scene::new(), History::default());
            let group = build(&mut scene, &mut history, choice(ship, ambience), &[]);
            let planet = usize::from(ambience != EasyAmbience::Nebula);
            assert_eq!(
                kinds(&scene, group),
                (1, planet, 1, 1),
                "{ship:?} {ambience:?}"
            );
            let ship_node = scene.node(scene.children(Some(group))[0]).unwrap();
            assert_eq!(ship_node.generator.as_ref().unwrap().generator, "ship");
            assert!(scene.world_bounds(&[group]).is_some());
        }
    }
}

#[test]
fn the_ship_follows_the_chosen_style_and_the_sky_the_ambience() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let group = build(
        &mut scene,
        &mut history,
        choice(EasyShip::Alien, EasyAmbience::Nebula),
        &[],
    );
    let ship = scene.node(scene.children(Some(group))[0]).unwrap();
    let recipe = ship.generator.as_ref().unwrap();
    let expected = recipe.with_preset("alien").unwrap();
    assert_eq!(recipe, &expected, "alien parameters");
    assert!(scene.world().nebula_amount > WorldParams::default().nebula_amount);
    assert!(scene.post().bloom);
}

#[test]
fn the_whole_scene_is_one_undo_step() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let before = scene_to_json(&scene);
    let c = choice(EasyShip::Military, EasyAmbience::BluePlanet);
    build(&mut scene, &mut history, c, &[]);
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.undo_label(), Some("scene.easy"));
    let after = scene_to_json(&scene);
    assert_ne!(after, before);

    history.undo(&mut scene).unwrap();
    assert_eq!(scene.len(), 0);
    assert_eq!(*scene.world(), WorldParams::default());
    assert_eq!(*scene.post(), PostParams::default());
    history.redo(&mut scene).unwrap();
    assert_eq!(scene_to_json(&scene), after, "redo rebuilds the same scene");
}

#[test]
fn a_new_choice_replaces_the_old_scene_and_undo_brings_it_back() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let first = build(
        &mut scene,
        &mut history,
        choice(EasyShip::Cargo, EasyAmbience::GasGiant),
        &[],
    );
    let json = snapshot(&scene);
    let second = build(
        &mut scene,
        &mut history,
        choice(EasyShip::Sleek, EasyAmbience::IceWorld),
        &[first],
    );
    assert!(scene.node(first).is_none(), "the old scene is gone");
    assert_eq!(scene.children(None), [second]);
    assert_eq!(kinds(&scene, second), (1, 1, 1, 1));

    history.undo(&mut scene).unwrap();
    assert_eq!(snapshot(&scene), json);
}

#[test]
fn nodes_that_are_not_replaced_stay() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let mine = scene.allocate_id();
    let add = AddNode::new(mine, "Mine", NodeKind::Mesh(PrimitiveKind::Sphere));
    history.execute(&mut scene, add).unwrap();
    let group = build(
        &mut scene,
        &mut history,
        choice(EasyShip::Military, EasyAmbience::BluePlanet),
        &[],
    );
    assert_eq!(scene.children(None), [mine, group]);
}

#[test]
fn the_same_choice_gives_the_same_scene_and_a_variation_another() {
    let json = |variation: u64| {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let c = EasyChoice {
            variation,
            ..choice(EasyShip::Military, EasyAmbience::BluePlanet)
        };
        build(&mut scene, &mut history, c, &[]);
        scene_to_json(&scene)
    };
    assert_eq!(json(0), json(0));
    assert_ne!(json(0), json(1));
}

#[test]
fn the_camera_looks_at_the_ship_from_a_distance() {
    let mut scene = Scene::new();
    let easy = compose_easy(
        &mut scene,
        choice(EasyShip::Cargo, EasyAmbience::BluePlanet),
        &names(),
        &[],
    )
    .unwrap();
    let view = easy.view;
    assert!((view.forward.length() - 1.0).abs() < 1e-9);
    let to_target = (view.look_at - view.eye).normalize();
    assert!(to_target.dot(view.forward) > 0.999_999);
    assert!(view.eye.is_finite() && view.eye.distance(view.look_at) > 10.0);
}

#[test]
fn a_failing_batch_leaves_the_scene_as_it_was() {
    let mut scene = Scene::new();
    let id = scene.allocate_id();
    let mut batch = Batch::new("scene.test");
    batch.push(AddNode::new(id, "A", NodeKind::Group));
    let never_added = scene.allocate_id();
    batch.push(RemoveNode::new(never_added));
    let before = scene_to_json(&scene);
    let err = batch.apply(&mut scene).unwrap_err();
    assert!(matches!(err, SceneError::NotFound(_)), "{err}");
    assert_eq!(scene_to_json(&scene), before);
    // Nothing ran, so there is nothing to undo.
    batch.undo(&mut scene).unwrap();
    assert_eq!(scene_to_json(&scene), before);
}
