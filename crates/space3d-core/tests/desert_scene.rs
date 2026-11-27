//! The desert scene (acceptance scene 1): a mega-vessel standing on a desert under two moons,
//! in one undo step, the same everywhere.

use space3d_core::{
    DesertChoice, EasyNames, History, MaterialTarget, NodeId, NodeKind, PrimitiveKind, Scene,
    compose_desert, scene_to_json,
};
use space3d_spacekit::PlanetKind;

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

fn build(scene: &mut Scene, history: &mut History, variation: u64) -> NodeId {
    let built = compose_desert(scene, DesertChoice { variation }, &names(), &[]).unwrap();
    let group = built.group;
    history.execute(scene, built.command).unwrap();
    group
}

/// The project as JSON without the id counters (ids are never reused, so they only grow).
fn snapshot(scene: &Scene) -> serde_json::Value {
    let mut json: serde_json::Value = serde_json::from_str(&scene_to_json(scene).unwrap()).unwrap();
    for counter in ["next_id", "next_material"] {
        json["scene"].as_object_mut().unwrap().remove(counter);
    }
    json
}

#[test]
fn it_has_a_vessel_a_ground_two_moons_a_sun_and_a_haze() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let group = build(&mut scene, &mut history, 0);
    let nodes: Vec<_> = scene
        .children(Some(group))
        .iter()
        .map(|&id| (id, scene.node(id).unwrap()))
        .collect();
    // The vessel comes first (Easy mode finds the scene again by its first child's generator).
    assert_eq!(
        nodes[0].1.generator.as_ref().map(|g| g.generator.as_str()),
        Some("ship")
    );
    let moons = nodes
        .iter()
        .filter(|(_, n)| {
            n.planet
                .as_ref()
                .is_some_and(|p| p.kind == PlanetKind::Moon)
        })
        .count();
    assert_eq!(moons, 2, "twin moons");
    assert_eq!(nodes.iter().filter(|(_, n)| n.star.is_some()).count(), 1);
    assert_eq!(nodes.iter().filter(|(_, n)| n.light.is_some()).count(), 1);
    let ground = nodes
        .iter()
        .find(|(_, n)| n.kind == NodeKind::Mesh(PrimitiveKind::Plane))
        .expect("a ground plane");
    let sand = scene
        .material_in_slot(MaterialTarget::object(ground.0))
        .and_then(|id| scene.material(id))
        .expect("the ground has a material");
    assert_eq!(sand.name, "Ground");
    assert!(sand.roughness > 0.9, "sand is not shiny");
    let (lo, hi) = scene.world_bounds(&[ground.0]).unwrap();
    assert!(hi.x - lo.x > 10_000.0, "the ground reaches the horizon");
    assert!(scene.fog().enabled, "dusty haze");
}

#[test]
fn the_vessel_is_huge_and_stands_on_the_sand_in_front_of_the_camera() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let built = compose_desert(&mut scene, DesertChoice { variation: 0 }, &names(), &[]).unwrap();
    let (group, view) = (built.group, built.view);
    history.execute(&mut scene, built.command).unwrap();
    let vessel = scene.children(Some(group))[0];
    let (lo, hi) = scene.world_bounds(&[vessel]).unwrap();
    assert!(
        (hi - lo).max_element() > 500.0,
        "a city block, not a ship: {lo:?} {hi:?}"
    );
    // Its landing pads touch the sand (no sinking, no floating) and the hull is well above them.
    assert!(lo.y.abs() < 0.5, "the feet are on the sand: {lo:?}");
    assert!(hi.y > 150.0, "a tall hull: {hi:?}");
    // The camera stands on the sand, looks into the scene, and the vessel is ahead of it.
    assert!(view.eye.y > 0.0 && view.eye.y < 50.0, "{:?}", view.eye);
    assert!(view.forward.z < 0.0, "{:?}", view.forward);
    assert!(lo.z < view.eye.z && hi.z < view.eye.z);
}

#[test]
fn one_undo_step_adds_and_removes_everything() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let before = snapshot(&scene);
    build(&mut scene, &mut history, 0);
    let built = snapshot(&scene);
    assert_ne!(built, before);
    history.undo(&mut scene).unwrap();
    assert_eq!(snapshot(&scene), before);
    assert!(!scene.fog().enabled, "the haze goes with the scene");
    history.redo(&mut scene).unwrap();
    assert_eq!(snapshot(&scene), built);
}

#[test]
fn the_same_choice_builds_the_same_scene_and_a_variation_another() {
    let make = |variation| {
        let (mut scene, mut history) = (Scene::new(), History::default());
        build(&mut scene, &mut history, variation);
        snapshot(&scene)
    };
    assert_eq!(make(2), make(2));
    assert_ne!(make(2), make(3));
}
