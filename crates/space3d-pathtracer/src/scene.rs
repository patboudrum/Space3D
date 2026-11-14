//! What the path tracer renders: plain data, independent of the scene graph and of the
//! real-time renderer (the application converts its scene into a [`PtScene`]).

use std::sync::Arc;

use glam::{DMat4, DVec3};
use space3d_mesh::FlatMesh;
use space3d_spacekit::{FogParams, LightParams, WorldParams};

/// Most lights the tracer shades with (the first ones of the scene).
pub const MAX_LIGHTS: usize = 64;

/// A surface material (the subset of the viewport's materials the tracer understands).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtMaterial {
    /// Linear base colour.
    pub base_color: [f32; 3],
    /// 0 = dielectric, 1 = metal.
    pub metallic: f32,
    /// 0 = mirror-like, 1 = rough (clamped to `0.05..=1` like the viewport).
    pub roughness: f32,
    /// Dielectric reflectance at normal incidence is `0.08 * specular` (0.5 = 4 %).
    pub specular: f32,
    /// Linear emitted radiance (colour times strength).
    pub emission: [f32; 3],
}

impl PtMaterial {
    /// The look of an object without material (palette index 0).
    pub const DEFAULT: PtMaterial = PtMaterial {
        base_color: [0.34, 0.40, 0.53],
        metallic: 0.0,
        roughness: 0.6,
        specular: 0.5,
        emission: [0.0; 3],
    };
}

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
}

impl PtObject {
    /// An object whose faces all use `material`.
    pub fn new(mesh: Arc<FlatMesh>, world: DMat4, material: u32) -> Self {
        Self {
            mesh,
            world,
            material,
            face_materials: None,
        }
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
    /// The lights (invisible to the camera: only their light is traced).
    pub lights: Vec<PtLight>,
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
    /// shadows cut the haze.
    pub fog: FogParams,
}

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
