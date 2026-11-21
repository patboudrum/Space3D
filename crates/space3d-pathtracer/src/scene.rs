//! What the path tracer renders: plain data, independent of the scene graph and of the
//! real-time renderer (the application converts its scene into a [`PtScene`]).

use std::sync::Arc;

use glam::{DMat4, DVec3};
use space3d_mesh::{FlatMesh, ImageData};
use space3d_spacekit::{FogParams, LightParams, WorldParams};

use crate::bodies::{PtPlanet, PtStar};
use crate::material::PtMaterial;
use crate::volumes::PtVolume;

/// Most lights the tracer keeps in its flat array, all tried at every point (the first ones of
/// the scene). A scene with more has its suns in that array (the first `MAX_LIGHTS`) and every
/// point and area lamp in a light tree (no limit), one of them drawn per shading point.
pub const MAX_LIGHTS: usize = 64;

/// A mesh placed in the world.
#[derive(Debug, Clone)]
pub struct PtObject {
    /// The geometry (flat-shaded triangles).
    pub mesh: Arc<FlatMesh>,
    /// Local-to-world transform (`f64`).
    pub world: DMat4,
    /// Palette index of the material: 0 = [`PtMaterial::DEFAULT`], `i` = the `i`-th of
    /// [`PtScene::materials`], counted from 1 (the viewport's convention).
    pub material: u32,
    /// Palette index of every face of the source mesh (faces past the end use `material`).
    pub face_materials: Option<Arc<[u32]>>,
    /// Identifier the ID pass writes where this object is the first thing seen (24 bits; 0 =
    /// "no object", like the background). Objects may share one (a city is a single identifier
    /// in the viewport).
    pub id: u32,
}

impl PtObject {
    /// An object whose faces all use `material`.
    pub fn new(mesh: Arc<FlatMesh>, world: DMat4, material: u32) -> Self {
        Self {
            mesh,
            world,
            material,
            face_materials: None,
            id: 0,
        }
    }

    /// The same object with the identifier its pixels carry in the ID pass.
    pub fn with_id(mut self, id: u32) -> Self {
        self.id = id;
        self
    }
}

/// One light: its settings and the node's local-to-world matrix. It sits at the matrix's
/// translation and shines along its local `-Z`; an area light's width runs along local `X`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtLight {
    /// What the light is.
    pub light: LightParams,
    /// Local-to-world matrix of its node.
    pub world: DMat4,
}

/// Everything the tracer draws.
#[derive(Debug, Clone, Default)]
pub struct PtScene {
    /// The meshes.
    pub objects: Vec<PtObject>,
    /// Materials `1..` of the palette (index 0 is the built-in default).
    pub materials: Vec<PtMaterial>,
    /// The pictures materials can wear as their base colour ([`PtMaterial::base_map`] is an index
    /// into this list); sRGB, 8 bits, rows from the top.
    pub images: Vec<ImageData>,
    /// The lights (invisible to the camera: only their light is traced).
    pub lights: Vec<PtLight>,
    /// Planets and their rings: exact spheres and discs (not triangles), with the viewport's
    /// procedural surface; they shade, shadow and reflect like any other object.
    pub planets: Vec<PtPlanet>,
    /// Stars: glowing spheres that light the scene (see [`crate::STAR_REFERENCE_DISTANCE`]).
    pub stars: Vec<PtStar>,
    /// Radiance of the sky seen by rays that leave the scene (black = deep space).
    pub sky: [f32; 3],
    /// The world's nebula, added to [`Self::sky`]: the camera sees it as the viewport does and
    /// it lights the scene, scaled by `light_intensity` (1 = as bright as it looks). Stars are
    /// not traced (too small to light anything).
    pub world: Option<WorldParams>,
    /// The fog, traced as a participating medium (off by default): it absorbs the light it
    /// crosses and scatters the light of the lamps, the sky and the glowing meshes towards the
    /// camera, so haze, glow around lights and light shafts come out of the same simulation.
    /// `color` is its scattering albedo (white = nothing is absorbed), `glow` how far forward it
    /// throws light; `sky` scales its density along rays that leave the scene (1 = the haze
    /// goes on to the sky). `rays` has no meaning here: shafts always appear where the lamps'
    /// shadows cut the haze. `fog.noise` makes it patchy (clouds of haze): it does nothing while
    /// its `amount` is 0 or the fog is off.
    pub fog: FogParams,
    /// Local volumes of haze (spheres, boxes), traced as participating media next to the fog
    /// (the first [`crate::MAX_VOLUMES`] valid ones). They work with the fog off.
    pub volumes: Vec<PtVolume>,
    /// Smooth shading: across an edge flatter than this angle (degrees) the normal of a mesh is
    /// interpolated between its corners, so a coarse sphere shades as a sphere while a cube keeps
    /// its edges (the usual crease angle is [`DEFAULT_SMOOTH_ANGLE`]). `0` (the default) shades
    /// every triangle flat. Shadows and the silhouette still follow the triangles.
    pub smooth_angle: f32,
}

/// The usual crease angle for [`PtScene::smooth_angle`], in degrees.
pub const DEFAULT_SMOOTH_ANGLE: f32 = 30.0;

/// A pinhole camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtCamera {
    /// Eye position in world space.
    pub eye: DVec3,
    /// Unit vector to the right of the image.
    pub right: DVec3,
    /// Unit vector to the top of the image.
    pub up: DVec3,
    /// Unit vector the camera looks along.
    pub forward: DVec3,
    /// Vertical field of view (radians).
    pub fov_y: f64,
}

impl PtCamera {
    /// A camera at `eye` looking at `target`, with `up` as the approximate vertical.
    pub fn look_at(eye: DVec3, target: DVec3, up: DVec3, fov_y: f64) -> Self {
        let forward = (target - eye).normalize_or(DVec3::NEG_Z);
        let right = forward.cross(up).normalize_or(DVec3::X);
        Self {
            eye,
            right,
            up: right.cross(forward),
            forward,
            fov_y,
        }
    }
}
