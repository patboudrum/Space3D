//! Local volumes of haze: spheres, ellipsoids and boxes of a homogeneous participating medium,
//! traced like the global fog (`shaders/pathtrace_volumes.wgsl`) but with their own density,
//! colour and phase function. They add to the fog; where they overlap, the nearest scattering
//! event of any of them is the one the path takes.

use glam::{DMat4, DVec3};

use space3d_spacekit::{VolumeParams, VolumeShape};

use crate::fog::anisotropy;
use crate::scene::PtCamera;

/// Most volumes the tracer keeps (the first ones of the scene; more are ignored).
pub const MAX_VOLUMES: usize = 8;

/// `vec4` of one volume in the uniform block: three rows of the world-to-local matrix, the
/// colour and phase, the density and shape.
pub(crate) const VOLUME_VEC4: usize = 5;

/// Floats of the volumes in the uniform block: a header `vec4` (count in `x`) then the records.
pub(crate) const VOLUMES_FLOATS: usize = 4 + MAX_VOLUMES * VOLUME_VEC4 * 4;

/// The shader's code for a shape.
fn shape_code(shape: VolumeShape) -> f32 {
    match shape {
        VolumeShape::Sphere => 1.0,
        VolumeShape::Box => 2.0,
    }
}

/// A homogeneous medium inside a shape: a puff of haze, a cloud, a fog bank. The volume absorbs
/// the light it crosses and scatters the light of the lamps, the sky and the glowing meshes
/// towards the camera, like [`crate::PtScene::fog`], which it does not replace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtVolume {
    /// The shape in its local space.
    pub shape: VolumeShape,
    /// Local-to-world matrix (`f64`): places, scales and rotates the unit shape. It must be
    /// invertible; a mirrored or sheared one is fine.
    pub world: DMat4,
    /// Extinction per world unit, `> 0` (the light survives a path of length `l` through it by
    /// `exp(-density * l)`): 0.05 is a faint haze, 1 a dense cloud over a unit.
    pub density: f32,
    /// Scattering albedo, each channel in `0..=1`: white scatters everything, black only
    /// absorbs (smoke).
    pub color: [f32; 3],
    /// How far forward the medium throws its light, as the fog's `glow` (`0` = evenly in every
    /// direction).
    pub glow: f32,
}

impl PtVolume {
    /// A white, evenly scattering volume of `density`.
    pub fn new(shape: VolumeShape, world: DMat4, density: f32) -> Self {
        Self {
            shape,
            world,
            density,
            color: [1.0; 3],
            glow: 0.0,
        }
    }

    /// The volume of a scene node: `params` placed by the node's world matrix.
    pub fn from_params(params: &VolumeParams, world: DMat4) -> Self {
        Self {
            shape: params.shape,
            world,
            density: params.density,
            color: params.color,
            glow: params.glow,
        }
    }

    /// Whether the volume can be traced (an invalid one is ignored, like an invalid fog).
    pub fn is_valid(&self) -> bool {
        let det = self.world.determinant();
        self.world.is_finite()
            && det.is_finite()
            && det.abs() > 1e-12
            && self.density.is_finite()
            && self.density > 0.0
            && self.color.iter().all(|c| (0.0..=1.0).contains(c))
            && self.glow.is_finite()
    }

    /// Whether the world position `at` is inside the shape (reference for the shader).
    pub fn contains(&self, at: DVec3) -> bool {
        let local = self.world.inverse().transform_point3(at);
        match self.shape {
            VolumeShape::Sphere => local.length_squared() <= 1.0,
            VolumeShape::Box => local.abs().max_element() <= 1.0,
        }
    }
}

/// The uniform block of the volumes ([`VOLUMES_FLOATS`] floats; see `Params` in
/// `pathtrace.wgsl`): positions are relative to the camera, so the matrix sent maps a
/// camera-relative position to the local space (composed in `f64`).
pub(crate) fn params(volumes: &[PtVolume], camera: &PtCamera) -> Vec<f32> {
    let mut out = vec![0.0; VOLUMES_FLOATS];
    if !camera.eye.is_finite() {
        return out;
    }
    let mut count = 0;
    for v in volumes.iter().filter(|v| v.is_valid()).take(MAX_VOLUMES) {
        let to_local = v.world.inverse() * DMat4::from_translation(camera.eye);
        let cols = to_local.to_cols_array_2d();
        let base = 4 + count * VOLUME_VEC4 * 4;
        for row in 0..3 {
            for col in 0..4 {
                out[base + row * 4 + col] = cols[col][row] as f32;
            }
        }
        let [r, g, b] = v.color;
        out[base + 12..base + 16].copy_from_slice(&[r, g, b, anisotropy(v.glow)]);
        out[base + 16..base + 20].copy_from_slice(&[v.density, shape_code(v.shape), 0.0, 0.0]);
        count += 1;
    }
    out[0] = count as f32;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> PtCamera {
        PtCamera::look_at(DVec3::new(0.0, 0.0, 10.0), DVec3::ZERO, DVec3::Y, 1.0)
    }

    #[test]
    fn invalid_volumes_are_dropped_and_the_count_is_capped() {
        let ok = PtVolume::new(VolumeShape::Sphere, DMat4::IDENTITY, 0.5);
        let flat = PtVolume {
            world: DMat4::from_scale(DVec3::new(1.0, 0.0, 1.0)),
            ..ok
        };
        let thin = PtVolume { density: 0.0, ..ok };
        let dark = PtVolume {
            color: [2.0, 0.0, 0.0],
            ..ok
        };
        let p = params(&[flat, ok, thin, dark], &camera());
        assert_eq!(p.len(), VOLUMES_FLOATS);
        assert_eq!(p[0], 1.0);
        let many = vec![ok; MAX_VOLUMES + 3];
        assert_eq!(params(&many, &camera())[0], MAX_VOLUMES as f32);
        assert_eq!(params(&[], &camera())[0], 0.0);
    }

    #[test]
    fn the_matrix_maps_a_camera_relative_point_to_the_local_space() {
        let world = DMat4::from_translation(DVec3::new(3.0, 0.0, -4.0))
            * DMat4::from_scale(DVec3::new(2.0, 1.0, 1.0));
        let v = PtVolume {
            glow: 1.0,
            color: [0.1, 0.2, 0.3],
            ..PtVolume::new(VolumeShape::Box, world, 0.25)
        };
        let p = params(&[v], &camera());
        let row = |r: usize| &p[4 + r * 4..4 + r * 4 + 4];
        // The volume's centre, seen from the camera at z = 10, is at (3, 0, -14).
        let centre = [3.0f32, 0.0, -14.0];
        for r in 0..3 {
            let m = row(r);
            let local = m[0] * centre[0] + m[1] * centre[1] + m[2] * centre[2] + m[3];
            assert!(local.abs() < 1e-5, "row {r}: {local}");
        }
        // One unit along x from the centre is half a local unit (scale 2).
        let m = row(0);
        let local = m[0] * (centre[0] + 1.0) + m[3] + m[2] * centre[2];
        assert!((local - 0.5).abs() < 1e-5);
        assert_eq!(&p[16..20], &[0.1, 0.2, 0.3, 0.45]);
        assert_eq!(&p[20..24], &[0.25, 2.0, 0.0, 0.0]);
    }

    #[test]
    fn a_node_volume_keeps_its_medium_and_takes_the_node_matrix() {
        let params = VolumeParams {
            shape: VolumeShape::Box,
            density: 0.3,
            color: [0.2, 0.4, 0.6],
            glow: 1.5,
        };
        let world = DMat4::from_scale(DVec3::new(2.0, 3.0, 4.0));
        let v = PtVolume::from_params(&params, world);
        assert!(v.is_valid());
        assert_eq!(
            (v.shape, v.world, v.density, v.color, v.glow),
            (VolumeShape::Box, world, 0.3, [0.2, 0.4, 0.6], 1.5)
        );
    }

    #[test]
    fn contains_follows_the_shape() {
        let world = DMat4::from_translation(DVec3::new(0.0, 5.0, 0.0))
            * DMat4::from_scale(DVec3::new(4.0, 1.0, 2.0));
        let sphere = PtVolume::new(VolumeShape::Sphere, world, 1.0);
        let cube = PtVolume::new(VolumeShape::Box, world, 1.0);
        let corner = DVec3::new(3.5, 5.9, 1.9);
        assert!(!sphere.contains(corner));
        assert!(cube.contains(corner));
        assert!(sphere.contains(DVec3::new(3.9, 5.0, 0.0)));
        assert!(!cube.contains(DVec3::new(4.1, 5.0, 0.0)));
    }
}
