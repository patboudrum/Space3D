//! City scenes: a whole city (streets, towers, a hovering ship, a star, light, sky) from one
//! choice, built like the Easy scenes of [`easy`](crate::easy): one [`Batch`], so one undo step,
//! and deterministic (the same choice builds the same scene on every machine).
//!
//! The city is the one-node `city` generator (the viewport instances its buildings); everything
//! else is an ordinary node, so Advanced mode edits the scene as it is.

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

/// The kind of city and the light it stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CityStyle {
    /// A dense, tall city against a low orange sun.
    Sunset,
    /// A dense city by night: lit windows under a violet nebula.
    Neon,
    /// A small, low settlement under a red star, an ice world rising behind it.
    Outpost,
    /// A mid-size city with a huge gas giant filling the sky.
    GasGiantSky,
}

impl CityStyle {
    /// Every style, in the order the gallery lists them.
    pub const ALL: [CityStyle; 4] = [Self::Sunset, Self::Neon, Self::Outpost, Self::GasGiantSky];

    /// Stable lowercase id.
    pub fn id(self) -> &'static str {
        match self {
            Self::Sunset => "sunset",
            Self::Neon => "neon",
            Self::Outpost => "outpost",
            Self::GasGiantSky => "gas-giant-sky",
        }
    }
}

/// What a city template picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CityChoice {
    /// Kind of city and light.
    pub style: CityStyle,
    /// Number of the variation: the same style with another number is another city and sky.
    pub variation: u64,
}

/// The numbers behind a style.
struct Look {
    blocks: i64,
    lot_size: f64,
    street_width: f64,
    min_height: f64,
    max_height: f64,
    vacancy: f64,
    /// Ship preset of the hovering ship.
    ship: &'static str,
    /// Height of the eye and of the point looked at, as shares of the tallest building.
    eye_height: f64,
    look_height: f64,
    /// How far above the eye the ship hovers, as a share of its distance from the eye.
    ship_rise: f64,
    /// Where the star stands: azimuth (0 = straight ahead of the camera) and elevation, degrees.
    star_azimuth: f64,
    star_elevation: f64,
    star: StarKind,
    /// Colour and strength of the key light.
    light: [f32; 3],
    light_intensity: f32,
    /// A planet in the sky: kind, azimuth, elevation (degrees), apparent size (degrees).
    planet: Option<(PlanetKind, f64, f64, f64)>,
    bloom: f32,
}

impl CityStyle {
    fn look(self) -> Look {
        match self {
            Self::Sunset => Look {
                blocks: 22,
                lot_size: 14.0,
                street_width: 10.0,
                min_height: 55.0,
                max_height: 190.0,
                vacancy: 0.04,
                ship: "sleek",
                eye_height: 0.5,
                look_height: 0.58,
                ship_rise: 0.25,
                star_azimuth: 18.0,
                star_elevation: 9.0,
                star: StarKind::Sun,
                light: [1.0, 0.55, 0.28],
                light_intensity: 3.5,
                planet: None,
                bloom: 0.7,
            },
            Self::Neon => Look {
                blocks: 16,
                lot_size: 12.0,
                street_width: 8.0,
                min_height: 40.0,
                max_height: 220.0,
                vacancy: 0.02,
                ship: "alien",
                eye_height: 0.8,
                look_height: 0.85,
                ship_rise: 0.12,
                star_azimuth: -40.0,
                star_elevation: 22.0,
                star: StarKind::BlueGiant,
                light: [0.45, 0.55, 1.0],
                light_intensity: 0.9,
                planet: None,
                bloom: 1.1,
            },
            Self::Outpost => Look {
                blocks: 9,
                lot_size: 18.0,
                street_width: 14.0,
                min_height: 8.0,
                max_height: 45.0,
                vacancy: 0.25,
                ship: "cargo",
                eye_height: 1.5,
                look_height: 0.3,
                ship_rise: 0.0,
                star_azimuth: 35.0,
                star_elevation: 14.0,
                star: StarKind::RedDwarf,
                light: [1.0, 0.62, 0.42],
                light_intensity: 3.0,
                planet: Some((PlanetKind::Ice, -30.0, 14.0, 18.0)),
                bloom: 0.5,
            },
            Self::GasGiantSky => Look {
                blocks: 10,
                lot_size: 16.0,
                street_width: 12.0,
                min_height: 15.0,
                max_height: 120.0,
                vacancy: 0.1,
                ship: "military",
                eye_height: 0.5,
                look_height: 0.58,
                ship_rise: 0.3,
                star_azimuth: 60.0,
                star_elevation: 18.0,
                star: StarKind::Sun,
                light: [1.0, 0.92, 0.78],
                light_intensity: 3.2,
                planet: Some((PlanetKind::Gas, -15.0, 26.0, 34.0)),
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
            Self::Sunset => WorldParams {
                star_density: 0.15,
                nebula_amount: 0.5,
                palette: [[0.75, 0.25, 0.10], [0.95, 0.50, 0.20], [0.40, 0.12, 0.35]],
                ..base
            },
            Self::Neon => WorldParams {
                star_density: 0.3,
                nebula_amount: 0.85,
                nebula_glow: 0.9,
                palette: [[0.20, 0.10, 0.60], [0.80, 0.12, 0.55], [0.10, 0.55, 0.85]],
                ..base
            },
            Self::Outpost => WorldParams {
                star_density: 0.45,
                nebula_amount: 0.3,
                palette: [[0.45, 0.10, 0.12], [0.20, 0.12, 0.45], [0.85, 0.35, 0.25]],
                ..base
            },
            Self::GasGiantSky => WorldParams {
                star_density: 0.35,
                nebula_amount: 0.3,
                palette: [[0.10, 0.20, 0.55], [0.45, 0.20, 0.55], [0.90, 0.55, 0.30]],
                ..base
            },
        }
    }
}

/// Unit vector toward the point `azimuth` degrees to the right of straight ahead (`-Z`, away
/// from the camera) and `elevation` degrees up.
pub(crate) fn toward(azimuth: f64, elevation: f64) -> DVec3 {
    let (az, el) = (azimuth.to_radians(), elevation.to_radians());
    DVec3::new(az.sin() * el.cos(), el.sin(), -az.cos() * el.cos())
}

/// Builds the city scene for `choice`. `replace` lists the nodes it takes the place of (the
/// previous Easy scene, the untouched starting cube); they are removed in the same step. The
/// scene is not changed until the returned command runs. The camera stands on the south edge of
/// the city, looking north over the roofs, with the ship hovering in front of it.
pub fn compose(
    scene: &mut Scene,
    choice: CityChoice,
    names: &EasyNames,
    replace: &[NodeId],
) -> Result<EasyScene, SceneError> {
    let fail = |e: space3d_gen::GenError| SceneError::Generation(e.to_string());
    let look = choice.style.look();
    let seed = mix(choice.variation, 0xC17E);

    let mut city = Recipe::new("city", mix(seed, 1)).map_err(fail)?;
    for (id, value) in [
        ("blocks", ParamValue::Int(look.blocks)),
        ("lot_size", ParamValue::Float(look.lot_size)),
        ("street_width", ParamValue::Float(look.street_width)),
        ("min_height", ParamValue::Float(look.min_height)),
        ("max_height", ParamValue::Float(look.max_height)),
        ("vacancy", ParamValue::Float(look.vacancy)),
    ] {
        city.params.set(id, value);
    }
    let city_mesh = generate_mesh(&city)?.named(names.surfaces.clone());
    let city_params = space3d_gen::CityParams::from_params(&city.validated().map_err(fail)?.params);
    let extent = city_params.extent();
    let top = look.max_height;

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
    let ship_size = (hi - lo).max_element().max(1.0);
    // The ship is as long as two lots, whatever its generator draws.
    let ship_length = look.lot_size * 2.2;
    let ship_scale = ship_length / ship_size;

    // Camera: over the south side of the city, looking along it at the skyline. The ship hovers
    // ahead of it, a little to the left and banking, about four ship lengths away.
    let eye = DVec3::new(extent * 0.06, top * look.eye_height, extent * 0.40);
    let look_at = DVec3::new(0.0, top * look.look_height, -extent * 0.4);
    let forward = (look_at - eye).normalize();
    let ahead = DVec3::new(forward.x, 0.0, forward.z).normalize();
    let right = ahead.cross(DVec3::Y);
    let distance = ship_length * 4.0;
    let ship_turn = DQuat::from_rotation_y(-0.5);
    let ship_at = eye + ahead * distance - right * (distance * 0.15)
        + DVec3::Y * (distance * look.ship_rise)
        - ship_turn * (ship_centre * ship_scale);

    let group = scene.allocate_id();
    let city_id = scene.allocate_id();
    let mut batch = Batch::new("scene.easy");
    for &id in replace {
        batch.push(RemoveNode::new(id));
    }
    batch.push(AddNode::new(group, names.group.clone(), NodeKind::Group));
    batch.push(
        AddNode::new(
            city_id,
            names.city.clone(),
            NodeKind::Mesh(PrimitiveKind::Cube),
        )
        .under(Some(group))
        .with_generated(city, city_mesh),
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

    // The star far off on the horizon; the key light comes from it.
    let to_star = toward(look.star_azimuth, look.star_elevation);
    let star_distance = extent.max(400.0) * 12.0;
    batch.push(
        AddNode::new(
            scene.allocate_id(),
            names.star.clone(),
            NodeKind::Mesh(PrimitiveKind::Sphere),
        )
        .under(Some(group))
        .with_star(StarParams::new(look.star, mix(seed, 3)))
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
                translation: to_star * extent,
                rotation: DQuat::from_rotation_arc(DVec3::NEG_Z, -to_star),
                scale: DVec3::ONE,
            }),
    );

    if let Some((kind, azimuth, elevation, degrees)) = look.planet {
        let distance = extent.max(400.0) * 10.0;
        let radius = distance * (degrees.to_radians() * 0.5).tan();
        batch.push(
            AddNode::new(
                scene.allocate_id(),
                names.planet.clone(),
                NodeKind::Mesh(PrimitiveKind::Sphere),
            )
            .under(Some(group))
            .with_planet(PlanetParams::new(kind, mix(seed, 4)))
            .with_transform(at(toward(azimuth, elevation) * distance, radius)),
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
        ship: city_id,
        view: EasyView {
            eye,
            forward,
            look_at,
        },
    })
}
