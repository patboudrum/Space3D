//! Procedural space assets: planets, rings, nebulae, asteroids, stars.
//!
//! Headless and deterministic: the same parameters give the same sky on every OS. The GPU shader
//! (`shaders/sky.wgsl`) mirrors the noise of [`sky`] so the CPU can light a scene with the very
//! sky the viewport shows.

mod ao;
mod asteroids;
mod atmosphere;
mod fog;
mod fog_noise;
mod lens;
mod light;
mod moon;
mod planet;
mod post;
mod ring;
mod rock;
mod shadow;
mod sky;
mod star;
mod volume;
mod world;

pub use ao::{
    AO_QUALITIES, AUTO_AO_RADIUS_FACTOR, AoError, AoParams, MAX_AO_INTENSITY, MAX_AO_RADIUS,
};
pub use asteroids::{
    FieldError, FieldParams, FieldShape, MAX_ROCKS, RockPlacement, asteroid_layout,
};
pub use atmosphere::{atmosphere_shell, cloud_density};
pub use fog::{
    FOG_BASE_RANGE, FOG_HEIGHT_RANGE, FogError, FogParams, MAX_FOG_GLOW, VISIBILITY_RANGE,
};
pub use fog_noise::{FogNoise, MAX_NOISE_OCTAVES, MAX_NOISE_SCALE};
pub use lens::{
    F_STOP_RANGE, FOCAL_RANGE, FOCUS_RANGE, LensError, LensParams, MAX_COC_PIXELS, SENSOR_HEIGHT_MM,
};
pub use light::{
    LightError, LightKind, LightParams, MAX_LIGHT_SIZE, MAX_LIGHTS, MAX_LOCAL_INTENSITY,
    MAX_SUN_DIAMETER, MAX_SUN_INTENSITY, MIN_AREA_SIDE,
};
pub use planet::{PlanetError, PlanetKind, PlanetParams, PlanetSurface, planet_surface};
pub use post::{MAX_BLOOM_INTENSITY, MAX_TAA_FEEDBACK, PostError, PostParams, taa_jitter};
pub use ring::{planet_shadow_on_ring, ring_color_at, ring_density, ring_shadow_on_planet};
pub use rock::{MAX_ROCK_DETAIL, RockGeometry, rock_geometry, rock_radius};
pub use shadow::{
    AUTO_DISTANCE_FACTOR, MAX_CASCADES, MAX_SHADOW_BIAS, MAX_SHADOW_DISTANCE, SHADOW_RESOLUTIONS,
    ShadowError, ShadowParams, cascade_splits,
};
pub use sky::{WorldLight, lighting, nebula_color, value_noise};
pub use star::{
    Ghost, MAX_GHOSTS, MAX_STREAKS, StarError, StarKind, StarParams, TEMPERATURE_RANGE,
    flare_ghosts, star_color,
};
pub use volume::{VOLUME_DENSITY_RANGE, VolumeError, VolumeParams, VolumeShape, glow_anisotropy};
pub use world::{WorldError, WorldParams};
