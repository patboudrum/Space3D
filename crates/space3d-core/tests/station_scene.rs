//! Station scenes (E9.2f): a station or a wreck, a ship, a star and a light from one choice, in
//! one undo step, the same everywhere.

use space3d_core::{
    EasyNames, History, NodeId, NodeKind, PrimitiveKind, Scene, StationChoice, StationStyle,
    compose_station, scene_to_json,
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

fn choice(style: StationStyle, variation: u64) -> StationChoice {
    StationChoice { style, variation }
}

/// The project as JSON without the id counters (ids are never reused, so they only grow).
fn snapshot(scene: &Scene) -> serde_json::Value {
    let mut json: serde_json::Value = serde_json::from_str(&scene_to_json(scene).unwrap()).unwrap();
    for counter in ["next_id", "next_material"] {
        json["scene"].as_object_mut().unwrap().remove(counter);
    }
    json
}

fn build(scene: &mut Scene, history: &mut History, c: StationChoice, replace: &[NodeId]) -> NodeId {
    let built = compose_station(scene, c, &names(), replace).unwrap();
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
fn every_style_has_a_structure_a_ship_a_star_and_a_light() {
    for style in StationStyle::ALL {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let group = build(&mut scene, &mut history, choice(style, 0), &[]);
        let main = if style == StationStyle::Derelict {
            "debris"
        } else {
            "station"
        };
        assert_eq!(generators(&scene, group), [main, "ship"], "{style:?}");
        let nodes: Vec<_> = scene
            .children(Some(group))
            .iter()
            .map(|&id| scene.node(id).unwrap())
            .collect();
        assert_eq!(nodes.iter().filter(|n| n.star.is_some()).count(), 1);
        assert_eq!(nodes.iter().filter(|n| n.light.is_some()).count(), 1);
        // The nebula hub is the only one without a world in the sky.
        let planets = nodes.iter().filter(|n| n.planet.is_some()).count();
        assert_eq!(
            planets,
            usize::from(style != StationStyle::Hub),
            "{style:?}"
        );
        // Each structure carries its own name.
        let name = &nodes[0].name;
        assert_eq!(
            name,
            if main == "debris" {
                "Debris"
            } else {
                "Station"
            }
        );
    }
}

#[test]
fn the_ship_is_beside_the_structure_and_the_camera_looks_at_it() {
    for style in StationStyle::ALL {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let built = compose_station(&mut scene, choice(style, 0), &names(), &[]).unwrap();
        let (group, view) = (built.group, built.view);
        history.execute(&mut scene, built.command).unwrap();
        let [main, ship] = [0, 1].map(|i| scene.children(Some(group))[i]);
        let (lo, hi) = scene.world_bounds(&[ship]).unwrap();
        let (main_lo, main_hi) = scene.world_bounds(&[main]).unwrap();
        // Clear of the structure, but close: within three times its extent.
        let apart = lo.cmpgt(main_hi).any() || hi.cmplt(main_lo).any();
        assert!(apart, "{style:?}: the ship overlaps the structure");
        let extent = (main_hi - main_lo).max_element();
        let gap = ((lo + hi) * 0.5 - (main_lo + main_hi) * 0.5).length();
        assert!(gap < extent * 3.0, "{style:?}: the ship is lost at {gap}");
        // The ship is smaller than the structure.
        assert!((hi - lo).max_element() < extent, "{style:?}");
        // The eye looks toward the middle of the structure.
        assert!(view.forward.is_finite() && view.eye.length() > extent * 0.5);
        let towards = (view.look_at - view.eye).normalize();
        assert!(towards.dot(view.forward) > 0.999, "{style:?}");
    }
}

#[test]
fn one_undo_step_adds_and_removes_everything() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let before = snapshot(&scene);
    build(
        &mut scene,
        &mut history,
        choice(StationStyle::Orbital, 0),
        &[],
    );
    assert_ne!(snapshot(&scene), before);
    let built = snapshot(&scene);
    history.undo(&mut scene).unwrap();
    assert_eq!(snapshot(&scene), before);
    history.redo(&mut scene).unwrap();
    assert_eq!(snapshot(&scene), built);
}

#[test]
fn a_station_scene_takes_the_place_of_the_nodes_it_replaces() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let first = build(&mut scene, &mut history, choice(StationStyle::Hub, 0), &[]);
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
        choice(StationStyle::Truss, 0),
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
    for style in StationStyle::ALL {
        assert_eq!(make(choice(style, 3)), make(choice(style, 3)), "{style:?}");
        assert_ne!(make(choice(style, 0)), make(choice(style, 1)), "{style:?}");
    }
    assert_ne!(
        make(choice(StationStyle::Orbital, 0)),
        make(choice(StationStyle::Truss, 0))
    );
}
