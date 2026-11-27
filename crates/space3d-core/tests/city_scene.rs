//! City scenes (E9.2e): a city, a hovering ship, a star and a light from one choice, in one
//! undo step, the same everywhere.

use space3d_core::{
    CityChoice, CityStyle, EasyNames, History, NodeId, NodeKind, PrimitiveKind, Scene,
    compose_city, scene_to_json,
};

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

fn choice(style: CityStyle, variation: u64) -> CityChoice {
    CityChoice { style, variation }
}

/// The project as JSON without the id counters (ids are never reused, so they only grow).
fn snapshot(scene: &Scene) -> serde_json::Value {
    let mut json: serde_json::Value = serde_json::from_str(&scene_to_json(scene).unwrap()).unwrap();
    for counter in ["next_id", "next_material"] {
        json["scene"].as_object_mut().unwrap().remove(counter);
    }
    json
}

fn build(scene: &mut Scene, history: &mut History, c: CityChoice, replace: &[NodeId]) -> NodeId {
    let built = compose_city(scene, c, &names(), replace).unwrap();
    let group = built.group;
    history.execute(scene, built.command).unwrap();
    group
}

fn generators(scene: &Scene, group: NodeId) -> Vec<String> {
    scene
        .children(Some(group))
        .iter()
        .filter_map(|&id| Some(scene.node(id)?.generator.as_ref()?.generator.clone()))
        .collect()
}

#[test]
fn every_style_has_a_city_a_ship_a_star_and_a_light() {
    for style in CityStyle::ALL {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let group = build(&mut scene, &mut history, choice(style, 0), &[]);
        assert_eq!(generators(&scene, group), ["city", "ship"], "{style:?}");
        let nodes: Vec<_> = scene
            .children(Some(group))
            .iter()
            .map(|&id| scene.node(id).unwrap())
            .collect();
        assert_eq!(nodes.iter().filter(|n| n.star.is_some()).count(), 1);
        assert_eq!(nodes.iter().filter(|n| n.light.is_some()).count(), 1);
        // Only the styles with a world in the sky have a planet.
        let planets = nodes.iter().filter(|n| n.planet.is_some()).count();
        let expected = usize::from(matches!(style, CityStyle::Outpost | CityStyle::GasGiantSky));
        assert_eq!(planets, expected, "{style:?}");
        assert!(scene.world_bounds(&[group]).is_some());
    }
}

#[test]
fn the_ship_hovers_above_the_city_and_inside_it() {
    for style in CityStyle::ALL {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let built = compose_city(&mut scene, choice(style, 0), &names(), &[]).unwrap();
        let (group, view) = (built.group, built.view);
        history.execute(&mut scene, built.command).unwrap();
        let ship = scene.children(Some(group))[1];
        let (lo, hi) = scene.world_bounds(&[ship]).unwrap();
        let (city_lo, city_hi) = scene
            .world_bounds(&[scene.children(Some(group))[0]])
            .unwrap();
        // Over the ground and within the footprint of the streets.
        assert!(lo.y > 0.0, "{style:?} ship at {lo:?}");
        assert!(lo.x > city_lo.x && hi.x < city_hi.x, "{style:?}");
        assert!(lo.z > city_lo.z && hi.z < city_hi.z, "{style:?}");
        // The camera looks at the city from above the ground, toward its middle.
        assert!(view.eye.y > 0.0 && view.forward.is_finite(), "{style:?}");
        assert!(view.forward.z < 0.0, "{style:?} looks away from the city");
    }
}

#[test]
fn one_undo_step_adds_and_removes_everything() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let before = snapshot(&scene);
    build(&mut scene, &mut history, choice(CityStyle::Sunset, 0), &[]);
    assert_ne!(snapshot(&scene), before);
    let built = snapshot(&scene);
    history.undo(&mut scene).unwrap();
    assert_eq!(snapshot(&scene), before);
    history.redo(&mut scene).unwrap();
    assert_eq!(snapshot(&scene), built);
}

#[test]
fn a_city_scene_takes_the_place_of_the_nodes_it_replaces() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let first = build(&mut scene, &mut history, choice(CityStyle::Neon, 0), &[]);
    let kept = scene.allocate_id();
    history
        .execute(
            &mut scene,
            space3d_core::AddNode::new(kept, "Mine", NodeKind::Mesh(PrimitiveKind::Sphere)),
        )
        .unwrap();
    let second = build(
        &mut scene,
        &mut history,
        choice(CityStyle::Outpost, 0),
        &[first],
    );
    assert!(scene.node(first).is_none(), "the first scene is gone");
    assert!(scene.node(second).is_some());
    assert!(scene.node(kept).is_some(), "the user's object stays");
    history.undo(&mut scene).unwrap();
    assert!(scene.node(first).is_some() && scene.node(second).is_none());
}

#[test]
fn the_same_choice_builds_the_same_scene_and_a_variation_another() {
    let make = |c| {
        let (mut scene, mut history) = (Scene::new(), History::default());
        build(&mut scene, &mut history, c, &[]);
        snapshot(&scene)
    };
    assert_eq!(
        make(choice(CityStyle::Sunset, 3)),
        make(choice(CityStyle::Sunset, 3))
    );
    assert_ne!(
        make(choice(CityStyle::Sunset, 0)),
        make(choice(CityStyle::Sunset, 1))
    );
    assert_ne!(
        make(choice(CityStyle::Sunset, 0)),
        make(choice(CityStyle::Neon, 0))
    );
}
