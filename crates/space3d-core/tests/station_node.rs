//! A station node (extra of P4.7): added in one undoable step with the materials of its lights,
//! saved and reloaded as a recipe (no format change: a station is a generator like the ship).

use glam::DVec3;
use space3d_core::{
    AddNode, History, NodeId, NodeKind, ParamValue, PrimitiveKind, Recipe, Scene, SetTransform,
    Surface, Transform, generate_mesh, scene_from_json, scene_to_json,
};

fn station(kind: &str, seed: u64) -> Recipe {
    let mut recipe = Recipe::new("station", seed).unwrap();
    recipe.params.set("kind", ParamValue::Choice(kind.into()));
    recipe
}

fn add(scene: &mut Scene, history: &mut History, name: &str, recipe: &Recipe) -> NodeId {
    let id = scene.allocate_id();
    let mesh = generate_mesh(recipe).unwrap();
    let node = AddNode::new(id, name, NodeKind::Mesh(PrimitiveKind::Cube))
        .with_generated(recipe.clone(), mesh);
    history.execute(scene, node).unwrap();
    id
}

#[test]
fn a_station_comes_with_the_materials_of_its_surfaces_in_one_undo_step() {
    for kind in ["wheel", "spine", "hub"] {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let id = add(&mut scene, &mut history, "Station", &station(kind, 1));
        let linked: Vec<Surface> = scene
            .node(id)
            .unwrap()
            .surface_materials
            .iter()
            .map(|(s, _)| *s)
            .collect();
        for surface in [
            Surface::Hull,
            Surface::Window,
            Surface::Glow,
            Surface::Beacon,
        ] {
            assert!(
                linked.contains(&surface),
                "{kind}: {surface:?} in {linked:?}"
            );
        }
        history.undo(&mut scene).unwrap();
        assert!(scene.node(id).is_none(), "{kind}");
    }
}

#[test]
fn stations_round_trip_through_the_project_file() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let recipes = [
        station("wheel", 3),
        station("spine", 4),
        station("hub", 5).reroll().unwrap(),
    ];
    for (i, recipe) in recipes.iter().enumerate() {
        add(&mut scene, &mut history, &format!("Station {i}"), recipe);
    }
    let text = scene_to_json(&scene).unwrap();
    let back = scene_from_json(&text).unwrap();
    assert_eq!(scene_to_json(&back).unwrap(), text);
    let ids = back.children(None);
    assert_eq!(ids.len(), recipes.len());
    for (id, recipe) in ids.iter().zip(&recipes) {
        assert_eq!(back.node(*id).unwrap().generator.as_ref(), Some(recipe));
    }
}

/// Writes a project with the three kinds side by side to `$SPACE3D_DEMO_OUT`, for the
/// documentation capture: `SPACE3D_DEMO_OUT=/tmp/stations.s3d cargo test -p space3d-core --test
/// station_node -- --ignored`.
#[test]
#[ignore = "writes a demo project"]
fn write_the_demo_project() {
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    for (i, kind) in ["wheel", "spine", "hub"].into_iter().enumerate() {
        let mut recipe = station(kind, 21 + i as u64);
        recipe.params.set("size", ParamValue::Float(20.0));
        recipe.params.set("details", ParamValue::Float(0.8));
        let id = add(&mut scene, &mut history, kind, &recipe);
        let transform = Transform {
            translation: DVec3::new(i as f64 * 2.4 - 2.4, 0.0, -(i as f64) * 1.2),
            scale: DVec3::splat(0.1),
            ..Transform::default()
        };
        history
            .execute(&mut scene, SetTransform::new(id, transform))
            .unwrap();
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
