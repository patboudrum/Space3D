//! A robot node (P3.8): added in one undoable step with the materials of its lights, saved and
//! reloaded as a recipe (no format change: a robot is a generator like the ship).

use glam::DVec3;
use space3d_core::{
    AddNode, History, NodeId, NodeKind, ParamValue, PrimitiveKind, Recipe, Scene, SetTransform,
    Surface, Transform, generate_mesh, scene_from_json, scene_to_json,
};

fn robot(kind: &str, seed: u64) -> Recipe {
    let mut recipe = Recipe::new("robot", seed).unwrap();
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
fn a_robot_comes_with_the_materials_of_its_surfaces_in_one_undo_step() {
    for kind in ["humanoid", "mech", "drone"] {
        let (mut scene, mut history) = (Scene::new(), History::default());
        let id = add(&mut scene, &mut history, "Robot", &robot(kind, 1));
        let linked: Vec<Surface> = scene
            .node(id)
            .unwrap()
            .surface_materials
            .iter()
            .map(|(s, _)| *s)
            .collect();
        assert!(linked.contains(&Surface::Glow), "{kind}: {linked:?}");
        assert!(linked.contains(&Surface::Hull), "{kind}: {linked:?}");
        history.undo(&mut scene).unwrap();
        assert!(scene.node(id).is_none(), "{kind}");
    }
}

#[test]
fn robots_round_trip_through_the_project_file() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let recipes = [
        robot("humanoid", 3),
        robot("mech", 4),
        robot("drone", 5).reroll().unwrap(),
    ];
    for (i, recipe) in recipes.iter().enumerate() {
        add(&mut scene, &mut history, &format!("Robot {i}"), recipe);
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

/// A demo robot: name, kind, seed, parameters to set.
type Demo<'a> = (&'a str, &'a str, u64, Vec<(&'a str, ParamValue)>);

/// Writes a project with a line-up of robots to `$SPACE3D_DEMO_OUT`, for the documentation
/// capture: `SPACE3D_DEMO_OUT=/tmp/robots.s3d cargo test -p space3d-core --test robot_node -- --ignored`.
#[test]
#[ignore = "writes a demo project"]
fn write_the_demo_project() {
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    let choice = |s: &str| ParamValue::Choice(s.into());
    let lineup: [Demo; 5] = [
        ("Humanoïde", "humanoid", 11, vec![]),
        (
            "Humanoïde (cyclope)",
            "humanoid",
            12,
            vec![("head", choice("cyclops")), ("hands", choice("cannons"))],
        ),
        (
            "Mécha",
            "mech",
            13,
            vec![
                ("limbs", ParamValue::Int(2)),
                ("hands", choice("cannons")),
                ("asymmetry", ParamValue::Float(0.8)),
            ],
        ),
        (
            "Mécha araignée",
            "mech",
            14,
            vec![("limbs", ParamValue::Int(6))],
        ),
        (
            "Drone",
            "drone",
            15,
            vec![("head", choice("dome")), ("hands", choice("claws"))],
        ),
    ];
    let mut x = -3.0;
    for (name, kind, seed, params) in lineup {
        let mut recipe = robot(kind, seed);
        recipe.params.set("height", ParamValue::Float(1.2));
        for (id, value) in params {
            recipe.params.set(id, value);
        }
        let id = add(&mut scene, &mut history, name, &recipe);
        // The drone stands behind the line-up so that its rotors do not hide the others.
        let drone = kind == "drone";
        let transform = Transform {
            translation: if drone {
                DVec3::new(-0.7, 0.0, -2.5)
            } else {
                DVec3::new(x, 0.0, 0.0)
            },
            ..Transform::default()
        };
        history
            .execute(&mut scene, SetTransform::new(id, transform))
            .unwrap();
        if !drone {
            x += 1.5;
        }
    }
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
