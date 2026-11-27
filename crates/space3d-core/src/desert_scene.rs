//! The desert scene (acceptance scene 1): a mega-vessel standing on its legs on an alien desert
//! under two moons, in a low sun and a dusty haze. Built like the other Easy scenes of
//! [`easy`](crate::easy): one [`Batch`], so one undo step, and deterministic.
//!
//! The ground is an ordinary plane with a sand material, the vessel the `ship` generator at a
//! scale where one panel is a building, the moons two `moon` planets; Advanced mode edits all of
//! it as it is.

use glam::{DQuat, DVec3};
use space3d_gen::{ParamValue, Recipe};
use space3d_spacekit::{
    FogParams, LightKind, LightParams, PlanetKind, PlanetParams, PostParams, StarKind, StarParams,
    WorldParams,
};

use crate::batch::Batch;
use crate::city_scene::toward;
use crate::commands::{AddNode, RemoveNode};
use crate::easy::{EasyNames, EasyScene, EasyView, at, mix};
use crate::fog_command::SetFog;
use crate::generated::generate_mesh;
use crate::material::{Material, MaterialTarget};
use crate::material_commands::AddMaterial;
use crate::post_command::SetPost;
use crate::primitive::PrimitiveKind;
use crate::scene::{NodeId, NodeKind, Scene, SceneError, Transform};
use crate::world_command::SetWorld;

/// What the desert template picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesertChoice {
    /// Number of the variation: another number is another vessel, sky and pair of moons.
    pub variation: u64,
}

/// Length of the vessel, in world units (a ship is a few tens: this one is a city block).
const VESSEL_LENGTH: f64 = 1200.0;
/// Half the side of the ground plane (the primitive plane is 4 units wide).
const GROUND_HALF: f64 = 30_000.0;
/// How far the sky bodies are.
const SKY_DISTANCE: f64 = 60_000.0;

/// The two moons: azimuth and elevation (degrees) and apparent size (degrees across).
const MOONS: [(f64, f64, f64); 2] = [(-32.0, 22.0, 15.0), (27.0, 27.0, 6.0)];

/// Builds the desert scene for `choice`. `replace` lists the nodes it takes the place of (the
/// previous Easy scene, the untouched starting cube); they are removed in the same step. The
/// scene is not changed until the returned command runs. The camera stands on the sand and looks
/// up at the vessel, which stands across the view with the moons above it.
pub fn compose(
    scene: &mut Scene,
    choice: DesertChoice,
    names: &EasyNames,
    replace: &[NodeId],
) -> Result<EasyScene, SceneError> {
    let fail = |e: space3d_gen::GenError| SceneError::Generation(e.to_string());
    let seed = mix(choice.variation, 0xDE5E);

    let mut recipe = Recipe::new("ship", mix(seed, 1))
        .and_then(|r| r.with_preset("cargo"))
        .map_err(fail)?;
    // A tall octagonal hull in bolted modules, dense with hatches and vents, with side pods and
    // four pairs of landing legs: more of everything than the stock cargo, a rougher outline.
    for (id, value) in [
        ("sections", ParamValue::Int(12)),
        ("beam", ParamValue::Float(0.42)),
        ("depth", ParamValue::Float(0.9)),
        ("chamfer", ParamValue::Float(0.4)),
        ("panels", ParamValue::Float(1.0)),
        ("antennas", ParamValue::Int(4)),
        ("irregularity", ParamValue::Float(0.2)),
        ("modules", ParamValue::Int(5)),
        ("greebles", ParamValue::Float(0.9)),
        ("legs", ParamValue::Int(3)),
        ("pods", ParamValue::Int(0)),
    ] {
        recipe.params.set(id, value);
    }
    let mesh = generate_mesh(&recipe)?.named(names.surfaces.clone());
    let (lo, hi) = mesh
        .mesh
        .mesh()
        .bounds()
        .ok_or_else(|| SceneError::Generation("the vessel has no geometry".into()))?;
    let centre = (lo + hi) * 0.5;
    let scale = VESSEL_LENGTH / (hi - lo).max_element().max(1.0);
    let height = (hi.y - lo.y) * scale;
    // The hull lies across the view, its bow to the right and a little towards us, so that the
    // long flank faces the camera.
    let turn = DQuat::from_rotation_y(1.25);
    // It stands on its own landing legs: the lowest point of the mesh (a foot pad) is on the sand.
    let planted = turn * (centre * scale);
    let vessel_at = DVec3::new(-planted.x, -lo.y * scale, -250.0 - planted.z);

    // Camera: on the sand, a long way off, looking up at the hull.
    let eye = DVec3::new(-40.0, 14.0, 1650.0);
    let look_at = DVec3::new(60.0, height * 0.7, -250.0);
    let forward = (look_at - eye).normalize();

    let group = scene.allocate_id();
    let vessel = scene.allocate_id();
    let ground = scene.allocate_id();
    let mut batch = Batch::new("scene.easy");
    for &id in replace {
        batch.push(RemoveNode::new(id));
    }
    batch.push(AddNode::new(group, names.group.clone(), NodeKind::Group));
    batch.push(
        AddNode::new(
            vessel,
            names.ship.clone(),
            NodeKind::Mesh(PrimitiveKind::Cube),
        )
        .under(Some(group))
        .with_generated(recipe, mesh)
        .with_transform(Transform {
            translation: vessel_at,
            rotation: turn,
            scale: DVec3::splat(scale),
        }),
    );
    batch.push(
        AddNode::new(
            ground,
            names.ground.clone(),
            NodeKind::Mesh(PrimitiveKind::Plane),
        )
        .under(Some(group))
        .with_transform(at(DVec3::ZERO, GROUND_HALF / 2.0)),
    );
    let mut sand = Material::new(names.ground.clone());
    sand.base_color = [0.55, 0.36, 0.19];
    sand.roughness = 0.95;
    sand.specular = 0.2;
    batch.push(
        AddMaterial::new(scene.allocate_material_id(), sand)
            .assigned_to(MaterialTarget::object(ground)),
    );

    for (i, &(azimuth, elevation, degrees)) in MOONS.iter().enumerate() {
        let radius = SKY_DISTANCE * (degrees.to_radians() * 0.5).tan();
        batch.push(
            AddNode::new(
                scene.allocate_id(),
                names.planet.clone(),
                NodeKind::Mesh(PrimitiveKind::Sphere),
            )
            .under(Some(group))
            .with_planet(PlanetParams::new(
                PlanetKind::Moon,
                mix(seed, 10 + i as u64),
            ))
            .with_transform(at(toward(azimuth, elevation) * SKY_DISTANCE, radius)),
        );
    }

    // The sun low, to the right and a little behind the camera: it grazes the hull and the sand
    // (long shadows, panel detail) and lights the moons from the side.
    let to_sun = toward(135.0, 17.0);
    batch.push(
        AddNode::new(
            scene.allocate_id(),
            names.star.clone(),
            NodeKind::Mesh(PrimitiveKind::Sphere),
        )
        .under(Some(group))
        .with_star(StarParams::new(StarKind::Sun, mix(seed, 3)))
        .with_transform(at(to_sun * SKY_DISTANCE, SKY_DISTANCE * 0.04)),
    );
    let mut sun = LightParams::new(LightKind::Sun);
    sun.color = [1.0, 0.62, 0.34];
    sun.intensity = 3.8;
    batch.push(
        AddNode::new(scene.allocate_id(), names.light.clone(), NodeKind::Group)
            .under(Some(group))
            .with_light(sun)
            .with_transform(Transform {
                translation: to_sun * 2000.0,
                rotation: DQuat::from_rotation_arc(DVec3::NEG_Z, -to_sun),
                scale: DVec3::ONE,
            }),
    );

    batch.push(SetWorld::new(WorldParams {
        seed: mix(seed, 5),
        star_density: 0.06,
        nebula_amount: 0.25,
        palette: [[0.55, 0.22, 0.10], [0.85, 0.50, 0.25], [0.20, 0.25, 0.45]],
        ..WorldParams::default()
    }));
    batch.push(SetFog::new(FogParams {
        enabled: true,
        color: [0.60, 0.38, 0.24],
        visibility: 7000.0,
        height: 120.0,
        base: 0.0,
        glow: 0.4,
        sky: 0.12,
        ..FogParams::default()
    }));
    batch.push(SetPost::new(PostParams {
        bloom: true,
        bloom_intensity: 0.5,
        ..PostParams::default()
    }));
    Ok(EasyScene {
        command: batch,
        group,
        ship: vessel,
        view: EasyView {
            eye,
            forward,
            look_at,
        },
    })
}
