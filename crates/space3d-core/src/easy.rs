//! Easy mode: a whole sci-fi scene (a ship, a world, a star, light, glow) from two choices.
//!
//! [`compose`] builds the commands as one [`Batch`], so the scene appears in one undo step. It
//! is deterministic: the same choice and variation give the same scene on every machine.

use glam::{DQuat, DVec3};
use space3d_gen::{Recipe, Surface};
use space3d_spacekit::{
    LightKind, LightParams, PlanetKind, PlanetParams, PostParams, StarKind, StarParams, WorldParams,
};

use crate::batch::Batch;
use crate::commands::{AddNode, RemoveNode};
use crate::generated::generate_mesh;
use crate::post_command::SetPost;
use crate::primitive::PrimitiveKind;
use crate::scene::{NodeId, NodeKind, Scene, SceneError, Transform};
use crate::world_command::SetWorld;

/// The look of the ship (a style preset of the ship generator).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EasyShip {
    /// Wedge hull, many panels.
    Military,
    /// Long box hull, big engines.
    Cargo,
    /// Smooth cigar with swept fins.
    Sleek,
    /// Hammer head, bare.
    Alien,
}

impl EasyShip {
    /// Every style, in the order the assistant lists them.
    pub const ALL: [EasyShip; 4] = [Self::Military, Self::Cargo, Self::Sleek, Self::Alien];

    /// Stable lowercase id: the ship generator's preset id and the stem of the i18n key.
    pub fn id(self) -> &'static str {
        match self {
            Self::Military => "military",
            Self::Cargo => "cargo",
            Self::Sleek => "sleek",
            Self::Alien => "alien",
        }
    }
}

/// What lies behind the ship: the world, the star and the sky.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EasyAmbience {
    /// A living planet lit by a yellow sun.
    BluePlanet,
    /// A banded gas giant lit by a yellow sun.
    GasGiant,
    /// A frozen world under a small red star.
    IceWorld,
    /// No planet: a blue giant inside a glowing nebula.
    Nebula,
}

impl EasyAmbience {
    /// Every ambience, in the order the assistant lists them.
    pub const ALL: [EasyAmbience; 4] = [
        Self::BluePlanet,
        Self::GasGiant,
        Self::IceWorld,
        Self::Nebula,
    ];

    /// Stable lowercase id (the stem of the i18n key).
    pub fn id(self) -> &'static str {
        match self {
            Self::BluePlanet => "blue-planet",
            Self::GasGiant => "gas-giant",
            Self::IceWorld => "ice-world",
            Self::Nebula => "nebula",
        }
    }

    fn planet(self) -> Option<PlanetKind> {
        match self {
            Self::BluePlanet => Some(PlanetKind::Terrestrial),
            Self::GasGiant => Some(PlanetKind::Gas),
            Self::IceWorld => Some(PlanetKind::Ice),
            Self::Nebula => None,
        }
    }

    fn star(self) -> StarKind {
        match self {
            Self::BluePlanet | Self::GasGiant => StarKind::Sun,
            Self::IceWorld => StarKind::RedDwarf,
            Self::Nebula => StarKind::BlueGiant,
        }
    }

    /// The sky: starfield and nebula colours.
    fn world(self, seed: u64) -> WorldParams {
        let base = WorldParams {
            seed,
            ..WorldParams::default()
        };
        match self {
            Self::BluePlanet => WorldParams {
                nebula_amount: 0.35,
                ..base
            },
            Self::GasGiant => WorldParams {
                nebula_amount: 0.4,
                palette: [[0.55, 0.20, 0.08], [0.85, 0.45, 0.15], [0.25, 0.12, 0.35]],
                ..base
            },
            Self::IceWorld => WorldParams {
                star_density: 0.25,
                nebula_amount: 0.45,
                palette: [[0.55, 0.10, 0.12], [0.30, 0.12, 0.50], [0.95, 0.35, 0.25]],
                ..base
            },
            Self::Nebula => WorldParams {
                star_density: 0.5,
                nebula_amount: 0.9,
                nebula_scale: 1.4,
                nebula_glow: 1.0,
                palette: [[0.05, 0.40, 0.55], [0.70, 0.15, 0.55], [0.95, 0.75, 0.30]],
                ..base
            },
        }
    }
}

/// What the user picked in the assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EasyChoice {
    /// Look of the ship.
    pub ship: EasyShip,
    /// Planet, star and sky.
    pub ambience: EasyAmbience,
    /// Number of the variation: the same choice with another number is another ship and sky.
    pub variation: u64,
}

/// User-facing names of what [`compose`] creates (the caller translates them).
#[derive(Debug, Clone, Default)]
pub struct EasyNames {
    /// The group holding the whole scene.
    pub group: String,
    /// The ship.
    pub ship: String,
    /// The city (city templates only).
    pub city: String,
    /// The station (station templates only).
    pub station: String,
    /// The wreck (the derelict station template only).
    pub debris: String,
    /// The ground (the desert template only).
    pub ground: String,
    /// The planet.
    pub planet: String,
    /// The star.
    pub star: String,
    /// The key light.
    pub light: String,
    /// Names of the ship's materials.
    pub surfaces: Vec<(Surface, String)>,
}

/// Where the camera should stand to see the ship well.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EasyView {
    /// Position of the eye.
    pub eye: DVec3,
    /// Unit vector to look along.
    pub forward: DVec3,
    /// Centre of the ship.
    pub look_at: DVec3,
}

/// The scene to add, ready to run through a [`History`](crate::History).
#[derive(Debug)]
pub struct EasyScene {
    /// Removes what it replaces, then adds everything, and sets the sky and the glow.
    pub command: Batch,
    /// The group holding the new scene.
    pub group: NodeId,
    /// The main object, to select: the ship (the city for a city scene).
    pub ship: NodeId,
    /// The camera that frames it.
    pub view: EasyView,
}

/// Next number of a seed stream (`SplitMix64`; portable).
pub(crate) fn mix(seed: u64, salt: u64) -> u64 {
    let mut z = seed.wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub(crate) fn at(translation: DVec3, scale: f64) -> Transform {
    Transform {
        translation,
        scale: DVec3::splat(scale),
        ..Transform::IDENTITY
    }
}

/// Builds the scene for `choice`. `replace` lists the nodes the new scene takes the place of
/// (the previous Easy scene, the untouched starting cube); they are removed in the same step.
/// The scene is not changed until the returned command runs.
pub fn compose(
    scene: &mut Scene,
    choice: EasyChoice,
    names: &EasyNames,
    replace: &[NodeId],
) -> Result<EasyScene, SceneError> {
    let fail = |e: space3d_gen::GenError| SceneError::Generation(e.to_string());
    let seed = mix(choice.variation, 0x5EA5);
    let recipe = Recipe::new("ship", mix(seed, 1))
        .and_then(|r| r.with_preset(choice.ship.id()))
        .map_err(fail)?;
    let ship_mesh = generate_mesh(&recipe)?.named(names.surfaces.clone());
    let (lo, hi) = ship_mesh
        .mesh
        .mesh()
        .bounds()
        .ok_or_else(|| SceneError::Generation("the ship has no geometry".into()))?;
    let centre = (lo + hi) * 0.5;
    let size = (hi - lo).max_element().max(1.0);

    // Camera: three-quarter view from the right and slightly above.
    let to_eye = DVec3::new(0.75, 0.30, 1.0).normalize();
    let eye = centre + to_eye * size * 1.35;
    let forward = (centre - eye).normalize();
    let right = forward.cross(DVec3::Y).normalize();
    let ahead = DVec3::new(forward.x, 0.0, forward.z).normalize();

    let group = scene.allocate_id();
    let ship = scene.allocate_id();
    let mut batch = Batch::new("scene.easy");
    for &id in replace {
        batch.push(RemoveNode::new(id));
    }
    batch.push(AddNode::new(group, names.group.clone(), NodeKind::Group));
    batch.push(
        AddNode::new(
            ship,
            names.ship.clone(),
            NodeKind::Mesh(PrimitiveKind::Cube),
        )
        .under(Some(group))
        .with_generated(recipe, ship_mesh),
    );

    // The star, far behind on the right: it glows and backlights the ship.
    let star_at = centre + ahead * size * 14.0 + right * size * 6.0 + DVec3::Y * size * 3.5;
    let star = AddNode::new(
        scene.allocate_id(),
        names.star.clone(),
        NodeKind::Mesh(PrimitiveKind::Sphere),
    )
    .under(Some(group))
    .with_star(StarParams::new(choice.ambience.star(), mix(seed, 2)))
    .with_transform(at(star_at, size * 0.9));
    batch.push(star);
    // The key light comes from the camera's side, above and to the left, so the side of the
    // ship the camera sees is lit (a sun light only has a direction).
    let key_from = (to_eye * 0.6 - right * 0.8 + DVec3::Y * 0.9).normalize();
    let shine = DQuat::from_rotation_arc(DVec3::NEG_Z, -key_from);
    let mut sun = LightParams::new(LightKind::Sun);
    sun.color = star_light_colour(choice.ambience);
    batch.push(
        AddNode::new(scene.allocate_id(), names.light.clone(), NodeKind::Group)
            .under(Some(group))
            .with_light(sun)
            .with_transform(Transform {
                translation: centre + key_from * size * 3.0,
                rotation: shine,
                scale: DVec3::ONE,
            }),
    );

    if let Some(kind) = choice.ambience.planet() {
        let planet_at = centre + ahead * size * 9.0 - right * size * 3.2 - DVec3::Y * size * 0.9;
        batch.push(
            AddNode::new(
                scene.allocate_id(),
                names.planet.clone(),
                NodeKind::Mesh(PrimitiveKind::Sphere),
            )
            .under(Some(group))
            .with_planet(PlanetParams::new(kind, mix(seed, 3)))
            .with_transform(at(planet_at, size * 1.5)),
        );
    }

    batch.push(SetWorld::new(choice.ambience.world(mix(seed, 4))));
    batch.push(SetPost::new(PostParams {
        bloom: true,
        bloom_intensity: 0.6,
        ..PostParams::default()
    }));
    Ok(EasyScene {
        command: batch,
        group,
        ship,
        view: EasyView {
            eye,
            forward,
            look_at: centre,
        },
    })
}

/// Colour of the key light: that of the star behind it.
fn star_light_colour(ambience: EasyAmbience) -> [f32; 3] {
    match ambience {
        EasyAmbience::BluePlanet | EasyAmbience::GasGiant => [1.0, 0.96, 0.88],
        EasyAmbience::IceWorld => [1.0, 0.62, 0.42],
        EasyAmbience::Nebula => [0.66, 0.78, 1.0],
    }
}
