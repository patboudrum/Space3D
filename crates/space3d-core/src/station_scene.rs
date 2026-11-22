//! Station scenes: a space station (or a wreck), a ship close to it, a star, a light and a sky
//! from one choice, built like the city scenes of [`city_scene`](crate::city_scene): one
//! [`Batch`], so one undo step, and deterministic.
//!
//! The station is the one-node `station` (or `debris`) generator; everything else is an
//! ordinary node, so Advanced mode edits the scene as it is.

use glam::{DQuat, DVec3};
use space3d_gen::{ParamValue, Recipe};
use space3d_spacekit::{
    LightKind, LightParams, PlanetKind, PlanetParams, PostParams, StarKind, StarParams, WorldParams,
};

use crate::batch::Batch;
use crate::commands::{AddNode, RemoveNode};
use crate::easy::{EasyNames, EasyScene, EasyView, at, mix};
use crate::generated::generate_mesh;
use crate::post_command::SetPost;
use crate::primitive::PrimitiveKind;
use crate::scene::{NodeId, NodeKind, Scene, SceneError, Transform};
use crate::world_command::SetWorld;

/// The kind of station and the sky it floats in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StationStyle {
    /// A habitat wheel in orbit over a living world.
    Orbital,
    /// A long truss of modules and solar arrays before a gas giant.
    Truss,
    /// A hub with docking arms inside a lit nebula.
    Hub,
    /// A dead wreck drifting over an ice world, a ship coming to look.
    Derelict,
}

impl StationStyle {
    /// Every style, in the order the gallery lists them.
    pub const ALL: [StationStyle; 4] = [Self::Orbital, Self::Truss, Self::Hub, Self::Derelict];

    /// Stable lowercase id.
    pub fn id(self) -> &'static str {
        match self {
            Self::Orbital => "orbital",
            Self::Truss => "truss",
            Self::Hub => "hub",
            Self::Derelict => "derelict",
        }
    }
}

/// What a station template picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StationChoice {
    /// Kind of station and sky.
    pub style: StationStyle,
    /// Number of the variation: the same style with another number is another station and sky.
    pub variation: u64,
}

/// The numbers behind a style.
struct Look {
    /// `station` or `debris`.
    generator: &'static str,
    /// Its `kind` parameter.
    kind: &'static str,
    /// Overall size of the structure.
    size: f64,
    /// Other integer and real parameters of the generator.
    ints: &'static [(&'static str, i64)],
    floats: &'static [(&'static str, f64)],
    /// Preset of the ship that visits it.
    ship: &'static str,
    /// Length of that ship, as a share of the structure's size.
    ship_share: f64,
    /// Where the eye stands: azimuth around the structure, elevation (degrees), and distance as
    /// a multiple of the size.
    eye: (f64, f64, f64),
    /// Where the star stands, seen from the eye: azimuth (0 = straight ahead) and elevation.
    star: (StarKind, f64, f64),
    /// Colour and strength of the key light.
    light: [f32; 3],
    light_intensity: f32,
    /// A planet in the sky: kind, azimuth, elevation (degrees), apparent size (degrees).
    planet: Option<(PlanetKind, f64, f64, f64)>,
    bloom: f32,
}

impl StationStyle {
    fn look(self) -> Look {
        match self {
            Self::Orbital => Look {
                generator: "station",
                kind: "wheel",
                size: 240.0,
                ints: &[("modules", 8)],
                floats: &[("panels", 0.6)],
                ship: "sleek",
                ship_share: 0.25,
                eye: (35.0, 16.0, 1.5),
                star: (StarKind::Sun, 55.0, 20.0),
                light: [1.0, 0.95, 0.85],
                light_intensity: 3.2,
                planet: Some((PlanetKind::Terrestrial, -38.0, -18.0, 42.0)),
                bloom: 0.5,
            },
            Self::Truss => Look {
                generator: "station",
                kind: "spine",
                size: 320.0,
                ints: &[("modules", 10)],
                floats: &[("panels", 0.8)],
                ship: "cargo",
                ship_share: 0.22,
                eye: (-30.0, 10.0, 1.4),
                star: (StarKind::Sun, 70.0, 12.0),
                light: [1.0, 0.9, 0.75],
                light_intensity: 3.4,
                planet: Some((PlanetKind::Gas, -22.0, 4.0, 36.0)),
                bloom: 0.5,
            },
            Self::Hub => Look {
                generator: "station",
                kind: "hub",
                size: 260.0,
                ints: &[("arms", 6), ("modules", 6)],
                floats: &[],
                ship: "military",
                ship_share: 0.23,
                eye: (20.0, 22.0, 1.5),
                star: (StarKind::BlueGiant, -50.0, 24.0),
                light: [0.5, 0.6, 1.0],
                light_intensity: 1.2,
                planet: None,
                bloom: 1.0,
            },
            Self::Derelict => Look {
                generator: "debris",
                kind: "wreck",
                size: 180.0,
                ints: &[("pieces", 24)],
                floats: &[("damage", 0.65)],
                ship: "alien",
                ship_share: 0.22,
                eye: (40.0, 18.0, 1.5),
                star: (StarKind::RedDwarf, 60.0, 14.0),
                light: [1.0, 0.6, 0.4],
                light_intensity: 3.0,
                planet: Some((PlanetKind::Ice, -35.0, -12.0, 38.0)),
                bloom: 0.6,
            },
        }
    }

    /// The sky: starfield and nebula colours.
    fn world(self, seed: u64) -> WorldParams {
        let base = WorldParams {
            seed,
            ..WorldParams::default()
        };
        match self {
            Self::Orbital => WorldParams {
                star_density: 0.5,
                nebula_amount: 0.2,
                palette: [[0.10, 0.20, 0.55], [0.30, 0.45, 0.85], [0.55, 0.25, 0.55]],
                ..base
            },
            Self::Truss => WorldParams {
                star_density: 0.4,
                nebula_amount: 0.25,
                palette: [[0.45, 0.20, 0.10], [0.85, 0.55, 0.30], [0.25, 0.20, 0.50]],
                ..base
            },
            Self::Hub => WorldParams {
                star_density: 0.3,
                nebula_amount: 0.9,
                nebula_glow: 0.9,
                palette: [[0.15, 0.10, 0.60], [0.75, 0.15, 0.55], [0.10, 0.60, 0.85]],
                ..base
            },
            Self::Derelict => WorldParams {
                star_density: 0.55,
                nebula_amount: 0.25,
                palette: [[0.40, 0.10, 0.12], [0.20, 0.30, 0.55], [0.80, 0.35, 0.25]],
                ..base
            },
        }
    }
}

/// Unit vector toward the point `azimuth` degrees to the right of `forward` and `elevation`
/// degrees above the horizon.
fn sky(forward: DVec3, azimuth: f64, elevation: f64) -> DVec3 {
    let flat = DVec3::new(forward.x, 0.0, forward.z).normalize();
    let right = flat.cross(DVec3::Y);
    let (az, el) = (azimuth.to_radians(), elevation.to_radians());
    ((flat * az.cos() + right * az.sin()) * el.cos() + DVec3::Y * el.sin()).normalize()
}

/// Builds the station scene for `choice`. `replace` lists the nodes it takes the place of (the
/// previous Easy scene, the untouched starting cube); they are removed in the same step. The
/// scene is not changed until the returned command runs. The structure stands at the origin, the
/// camera looks at it from a three-quarter view, with the ship hovering between them.
pub fn compose(
    scene: &mut Scene,
    choice: StationChoice,
    names: &EasyNames,
    replace: &[NodeId],
) -> Result<EasyScene, SceneError> {
    let fail = |e: space3d_gen::GenError| SceneError::Generation(e.to_string());
    let look = choice.style.look();
    let seed = mix(choice.variation, 0x57A7);
    let size = look.size;

    let mut recipe = Recipe::new(look.generator, mix(seed, 1)).map_err(fail)?;
    recipe
        .params
        .set("kind", ParamValue::Choice(look.kind.to_owned()));
    recipe.params.set("size", ParamValue::Float(size));
    for &(id, value) in look.ints {
        recipe.params.set(id, ParamValue::Int(value));
    }
    for &(id, value) in look.floats {
        recipe.params.set(id, ParamValue::Float(value));
    }
    let mesh = generate_mesh(&recipe)?.named(names.surfaces.clone());

    let ship_recipe = Recipe::new("ship", mix(seed, 2))
        .and_then(|r| r.with_preset(look.ship))
        .map_err(fail)?;
    let ship_mesh = generate_mesh(&ship_recipe)?.named(names.surfaces.clone());
    let (lo, hi) = ship_mesh
        .mesh
        .mesh()
        .bounds()
        .ok_or_else(|| SceneError::Generation("the ship has no geometry".into()))?;
    let ship_centre = (lo + hi) * 0.5;
    let ship_length = size * look.ship_share;
    let ship_scale = ship_length / (hi - lo).max_element().max(1.0);

    // Camera: on a circle around the structure, a little above it, looking at its middle. The
    // ship hovers on the way, to the left of the line of sight and slightly above it.
    let (azimuth, elevation, distance) = look.eye;
    let to_eye = DVec3::new(
        azimuth.to_radians().sin() * elevation.to_radians().cos(),
        elevation.to_radians().sin(),
        azimuth.to_radians().cos() * elevation.to_radians().cos(),
    );
    let eye = to_eye * size * distance;
    let look_at = DVec3::ZERO;
    let forward = (look_at - eye).normalize();
    let right = forward.cross(DVec3::Y).normalize();
    let ship_turn = DQuat::from_rotation_y(azimuth.to_radians() + 0.6);
    let ship_at = eye + forward * (size * distance * 0.62) - right * (size * 0.34)
        + DVec3::Y * (size * 0.12)
        - ship_turn * (ship_centre * ship_scale);

    let group = scene.allocate_id();
    let main_id = scene.allocate_id();
    let mut batch = Batch::new("scene.easy");
    for &id in replace {
        batch.push(RemoveNode::new(id));
    }
    batch.push(AddNode::new(group, names.group.clone(), NodeKind::Group));
    batch.push(
        AddNode::new(
            main_id,
            if look.generator == "debris" {
                names.debris.clone()
            } else {
                names.station.clone()
            },
            NodeKind::Mesh(PrimitiveKind::Cube),
        )
        .under(Some(group))
        .with_generated(recipe, mesh),
    );
    batch.push(
        AddNode::new(
            scene.allocate_id(),
            names.ship.clone(),
            NodeKind::Mesh(PrimitiveKind::Cube),
        )
        .under(Some(group))
        .with_generated(ship_recipe, ship_mesh)
        .with_transform(Transform {
            translation: ship_at,
            rotation: ship_turn,
            scale: DVec3::splat(ship_scale),
        }),
    );

    // The star far off; the key light comes from it.
    let (star_kind, star_azimuth, star_elevation) = look.star;
    let to_star = sky(forward, star_azimuth, star_elevation);
    let star_distance = size * 60.0;
    batch.push(
        AddNode::new(
            scene.allocate_id(),
            names.star.clone(),
            NodeKind::Mesh(PrimitiveKind::Sphere),
        )
        .under(Some(group))
        .with_star(StarParams::new(star_kind, mix(seed, 3)))
        .with_transform(at(to_star * star_distance, star_distance * 0.05)),
    );
    let mut sun = LightParams::new(LightKind::Sun);
    sun.color = look.light;
    sun.intensity = look.light_intensity;
    batch.push(
        AddNode::new(scene.allocate_id(), names.light.clone(), NodeKind::Group)
            .under(Some(group))
            .with_light(sun)
            .with_transform(Transform {
                translation: to_star * size,
                rotation: DQuat::from_rotation_arc(DVec3::NEG_Z, -to_star),
                scale: DVec3::ONE,
            }),
    );

    if let Some((kind, azimuth, elevation, degrees)) = look.planet {
        let distance = size * 40.0;
        let radius = distance * (degrees.to_radians() * 0.5).tan();
        batch.push(
            AddNode::new(
                scene.allocate_id(),
                names.planet.clone(),
                NodeKind::Mesh(PrimitiveKind::Sphere),
            )
            .under(Some(group))
            .with_planet(PlanetParams::new(kind, mix(seed, 4)))
            .with_transform(at(sky(forward, azimuth, elevation) * distance, radius)),
        );
    }

    batch.push(SetWorld::new(choice.style.world(mix(seed, 5))));
    batch.push(SetPost::new(PostParams {
        bloom: true,
        bloom_intensity: look.bloom,
        ..PostParams::default()
    }));
    Ok(EasyScene {
        command: batch,
        group,
        ship: main_id,
        view: EasyView {
            eye,
            forward,
            look_at,
        },
    })
}
