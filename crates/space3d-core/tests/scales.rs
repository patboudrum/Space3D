//! Large scales (P4.7): positions and radii spanning ten orders of magnitude stay exact in the
//! scene and in the project file (all `f64`), and a demo project puts a ship a few units above a
//! planet thousands of units wide.

use glam::DVec3;
use space3d_core::{
    AddNode, History, NodeKind, PlanetKind, PlanetParams, PrimitiveKind, Scene, Transform,
    scene_from_json, scene_to_json,
};

const SPHERE: NodeKind = NodeKind::Mesh(PrimitiveKind::Sphere);
const CUBE: NodeKind = NodeKind::Mesh(PrimitiveKind::Cube);

fn add_planet(scene: &mut Scene, history: &mut History, at: DVec3, radius: f64) {
    let id = scene.allocate_id();
    let add = AddNode::new(id, "terrestrial", SPHERE)
        .with_planet(PlanetParams {
            atmosphere: 0.8,
            clouds: 0.6,
            ..PlanetParams::new(PlanetKind::Terrestrial, 3)
        })
        .with_transform(Transform {
            translation: at,
            scale: DVec3::splat(radius),
            ..Transform::IDENTITY
        });
    history.execute(scene, add).unwrap();
}

#[test]
fn huge_positions_and_radii_survive_the_project_file_exactly() {
    let (mut scene, mut history) = (Scene::new(), History::default());
    // A planet 6 000 km wide's worth of units, a billion units from the origin, and a ship whose
    // position needs the last bits of an f64 (a f32 would be off by tens of units here).
    let centre = DVec3::new(1.0e9 + 0.125, -2.5e9, 3.0e9 - 0.0625);
    add_planet(&mut scene, &mut history, centre, 6.0e6);
    let ship = scene.allocate_id();
    let hover = centre + DVec3::new(0.0, 6.0e6 + 2.0, 0.0);
    let add = AddNode::new(ship, "ship", CUBE).with_transform(Transform {
        translation: hover,
        scale: DVec3::splat(0.5),
        ..Transform::IDENTITY
    });
    history.execute(&mut scene, add).unwrap();

    let back = scene_from_json(&scene_to_json(&scene).unwrap()).unwrap();
    let nodes = back.children(None);
    let planet = back.node(nodes[0]).unwrap();
    let ship = back.node(nodes[1]).unwrap();
    assert_eq!(planet.transform.translation, centre);
    assert_eq!(planet.transform.scale.x, 6.0e6);
    assert_eq!(ship.transform.translation, hover);
    // The two-unit gap between the ship and the surface is intact: 2.0 exactly.
    let gap = (ship.transform.translation - planet.transform.translation).length()
        - planet.transform.scale.x;
    assert!((gap - 2.0).abs() < 1e-6, "gap {gap}");
}

/// Writes a demo project (a ship hovering 2 units above a planet 6000 wide, a moon far away) to
/// `$SPACE3D_DEMO_OUT`:
/// `SPACE3D_DEMO_OUT=/tmp/echelles.s3d cargo test -p space3d-core --test scales -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_the_demo_project() {
    let Some(out) = std::env::var_os("SPACE3D_DEMO_OUT") else {
        return;
    };
    let (mut scene, mut history) = (Scene::new(), History::default());
    let radius = 6000.0;
    add_planet(
        &mut scene,
        &mut history,
        DVec3::new(0.0, -radius, 0.0),
        radius,
    );
    let ship = scene.allocate_id();
    let add = AddNode::new(ship, "ship", CUBE).with_transform(Transform {
        translation: DVec3::new(0.0, 3.0, 0.0),
        scale: DVec3::new(1.2, 0.3, 2.0),
        ..Transform::IDENTITY
    });
    history.execute(&mut scene, add).unwrap();
    let moon = scene.allocate_id();
    let add = AddNode::new(moon, "moon", SPHERE)
        .with_planet(PlanetParams::new(PlanetKind::Moon, 8))
        .with_transform(Transform {
            translation: DVec3::new(-9000.0, 4000.0, -14000.0),
            scale: DVec3::splat(1700.0),
            ..Transform::IDENTITY
        });
    history.execute(&mut scene, add).unwrap();
    std::fs::write(out, scene_to_json(&scene).unwrap()).unwrap();
}
