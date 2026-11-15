//! Cascaded shadow maps for the key light: the maths that fits one orthographic map to each slice
//! of the camera's view, on the CPU in `f64`.
//!
//! Everything is camera-relative like the rest of the renderer (the eye is the origin), so far
//! from the world origin the matrices stay precise. Two things keep shadows steady:
//! - each slice is wrapped in a **sphere** whose radius does not depend on the camera's
//!   orientation (turning the camera never resizes the map), rounded up to 1/8 of an octave;
//! - the map's centre is **snapped to whole texels of a world-fixed grid**, so a shadow edge
//!   never crawls while the camera moves.
//!
//! The depth range of a map reaches up to the highest caster that can fall on it (a tall tower
//! beside the slice still shadows it).

use glam::{DMat4, DVec3, DVec4, Mat4};
use space3d_spacekit::{MAX_CASCADES, ShadowParams, cascade_splits};

use crate::camera::Camera;

/// A caster's bounding sphere, relative to the eye.
pub(crate) type Sphere = (DVec3, f64);

/// The depth range of a map never exceeds this many radii, so one absurdly high caster cannot
/// spoil the precision of the rest (it then casts nothing).
const MAX_DEPTH_RADII: f64 = 64.0;

/// One cascade, fitted to a slice of the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cascade {
    /// Camera-relative position -> clip space of the map (reversed Z: larger = nearer the light).
    pub view_proj: Mat4,
    /// Side of a texel in world units.
    pub texel: f32,
    /// Depth range covered by the map, in world units.
    pub range: f32,
    /// The box the map covers, to leave out what cannot reach it.
    pub bounds: Bounds,
}

/// The volume a cascade's map covers, in the light's axes and relative to the eye (f64).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bounds {
    axes: [DVec3; 2],
    /// Centre of the map along `axes`, and its half side plus the filter's reach.
    centre: [f64; 2],
    half: f64,
    /// Smallest position along the light direction the map covers (its far end from the light).
    floor: f64,
    light: DVec3,
    /// A lamp's map instead of a cascade: everything within this sphere (relative to the eye).
    ball: Option<Sphere>,
}

impl Bounds {
    /// The reach of a lamp's maps: whatever overlaps the sphere `(centre, radius)`.
    pub fn ball(centre: DVec3, radius: f64) -> Self {
        Self {
            axes: [DVec3::X, DVec3::Y],
            centre: [0.0; 2],
            half: 0.0,
            floor: 0.0,
            light: DVec3::Z,
            ball: Some((centre, radius)),
        }
    }

    /// Whether the sphere (`centre` relative to the eye, `radius`) may put depth in the map: it
    /// overlaps the map's footprint and is not entirely behind it, seen from the light. What is
    /// nearer the light than the map still casts into it, so there is no upper limit.
    pub fn reaches(&self, centre: DVec3, radius: f64) -> bool {
        if let Some((c, r)) = self.ball {
            return (centre - c).length() <= r + radius;
        }
        let reach = self.half + radius;
        (0..2).all(|k| (centre.dot(self.axes[k]) - self.centre[k]).abs() <= reach)
            && centre.dot(self.light) + radius >= self.floor
    }
}

/// Texels beyond the map's edge that the soft filter still samples.
const FILTER_TEXELS: f64 = 4.0;

/// Every cascade of a frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CascadeSet {
    pub cascades: Vec<Cascade>,
    /// Far edge of each cascade, as a distance along the view axis.
    pub splits: [f64; MAX_CASCADES],
    /// Side of one map in texels.
    pub resolution: u32,
}

/// Orthonormal basis of the light: `(x, y, z)` with `z` towards the light. It depends only on
/// the light direction, never on the camera, so the texel grid is fixed in the world.
pub(crate) fn light_basis(to_light: DVec3) -> (DVec3, DVec3, DVec3) {
    let z = to_light.try_normalize().unwrap_or(DVec3::Y);
    let reference = if z.y.abs() > 0.99 { DVec3::X } else { DVec3::Y };
    let x = reference.cross(z).normalize();
    (x, z.cross(x), z)
}

/// Radius of the sphere around the view slice `near..far`, rounded up to 1/8 of an octave so it
/// only changes in small steps when the camera zooms.
fn slice_radius(near: f64, far: f64, tan: (f64, f64)) -> (f64, f64) {
    let k = tan.0 * tan.0 + tan.1 * tan.1;
    let centre = (0.5 * (near + far) * (1.0 + k)).min(far);
    let to_corner = |z: f64| (z * z * k + (z - centre) * (z - centre)).sqrt();
    let radius = to_corner(far).max(to_corner(near)).max(1e-9);
    ((((radius.log2() * 8.0).ceil()) / 8.0).exp2(), centre)
}

/// Fits the cascades for `camera` seen at `aspect`, with the key light towards `to_light`.
/// `casters` are the bounding spheres of what can cast a shadow.
pub(crate) fn fit(
    camera: &Camera,
    aspect: f64,
    params: &ShadowParams,
    to_light: DVec3,
    casters: &[Sphere],
) -> CascadeSet {
    let (_, _, forward) = camera.basis_f64();
    let eye = camera.eye();
    let tan_y = (camera.fov_y * 0.5).tan();
    let tan = (tan_y * aspect, tan_y);
    let near = camera.near();
    let far = params.reach(camera.distance).max(near * 2.0);
    let splits = cascade_splits(near, far, params.cascades);
    let (lx, ly, lz) = light_basis(to_light);
    let mut cascades = Vec::new();
    for i in 0..params.cascades as usize {
        let slice_near = if i == 0 { near } else { splits[i - 1] };
        let (radius, centre_z) = slice_radius(slice_near, splits[i], tan);
        let centre = forward * centre_z;
        let texel = 2.0 * radius / f64::from(params.resolution);
        // The centre on the world-fixed grid of the light's x and y axes.
        let snap = |axis: DVec3| {
            let world = eye.dot(axis) + centre.dot(axis);
            let snapped = (world / texel).floor() * texel;
            eye.dot(axis) - snapped
        };
        let (ox, oy) = (snap(lx), snap(ly));
        // Highest caster that can reach this map.
        let margin = radius + texel;
        let mut top = radius;
        for &(c, r) in casters {
            let d = c - centre;
            if d.dot(lx).abs() <= margin + r && d.dot(ly).abs() <= margin + r {
                top = top.max(d.dot(lz) + r);
            }
        }
        let top = top.min(MAX_DEPTH_RADII * radius);
        let range = top + radius;
        let cz = centre.dot(lz);
        let rows = [
            DVec4::new(lx.x / radius, lx.y / radius, lx.z / radius, ox / radius),
            DVec4::new(ly.x / radius, ly.y / radius, ly.z / radius, oy / radius),
            DVec4::new(
                lz.x / range,
                lz.y / range,
                lz.z / range,
                (radius - cz) / range,
            ),
            DVec4::new(0.0, 0.0, 0.0, 1.0),
        ];
        let matrix = DMat4::from_cols(rows[0], rows[1], rows[2], rows[3]).transpose();
        cascades.push(Cascade {
            view_proj: matrix.as_mat4(),
            texel: texel as f32,
            range: range as f32,
            bounds: Bounds {
                axes: [lx, ly],
                centre: [-ox, -oy],
                half: radius + FILTER_TEXELS * texel,
                floor: cz - radius,
                light: lz,
                ball: None,
            },
        });
    }
    CascadeSet {
        cascades,
        splits,
        resolution: params.resolution,
    }
}

impl CascadeSet {
    /// The floats appended to the globals block (see `viewport_common.wgsl`): five `vec4`
    /// (`on / strength / filter radius / bias`, splits, texel sizes, depth ranges, `count /
    /// 1 / resolution / fade start`) then the four matrices. All zero when shadows are off.
    pub fn floats(set: Option<(&Self, &ShadowParams)>) -> Vec<f32> {
        let mut f = vec![0.0f32; 5 * 4 + MAX_CASCADES * 16];
        let Some((set, params)) = set else { return f };
        f[..4].copy_from_slice(&[1.0, params.strength, params.softness * 2.0, params.bias]);
        for i in 0..MAX_CASCADES {
            f[4 + i] = set.splits[i] as f32;
            if let Some(c) = set.cascades.get(i) {
                f[8 + i] = c.texel;
                f[12 + i] = c.range;
                f[20 + i * 16..36 + i * 16].copy_from_slice(&c.view_proj.to_cols_array());
            }
        }
        f[16..20].copy_from_slice(&[
            set.cascades.len() as f32,
            1.0 / set.resolution as f32,
            0.85,
            0.0,
        ]);
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    fn params() -> ShadowParams {
        ShadowParams {
            enabled: true,
            ..ShadowParams::default()
        }
    }

    fn sun() -> DVec3 {
        DVec3::new(0.4, 0.8, 0.3).normalize()
    }

    /// Where `world` lands in the texels of cascade `i`, for `camera`.
    fn texel_of(camera: &Camera, set: &CascadeSet, i: usize, world: DVec3) -> (f64, f64) {
        let rel = (world - camera.eye()).as_vec3();
        let clip = set.cascades[i].view_proj * Vec4::from((rel, 1.0));
        let half = f64::from(set.resolution) * 0.5;
        (f64::from(clip.x) * half, f64::from(clip.y) * half)
    }

    #[test]
    fn the_light_basis_is_orthonormal_even_straight_down() {
        for dir in [sun(), DVec3::Y, -DVec3::Y, DVec3::X] {
            let (x, y, z) = light_basis(dir);
            assert!((x.length() - 1.0).abs() < 1e-12 && (y.length() - 1.0).abs() < 1e-12);
            assert!(x.dot(y).abs() < 1e-12 && x.dot(z).abs() < 1e-12 && y.dot(z).abs() < 1e-12);
            assert!(z.dot(dir.normalize()) > 0.999_999);
        }
    }

    #[test]
    fn a_point_in_a_slice_lands_inside_its_map() {
        let camera = Camera::default();
        let set = fit(&camera, 1.5, &params(), sun(), &[]);
        let (_, _, forward) = camera.basis_f64();
        let mut near = camera.near();
        for (i, &far) in set.splits.iter().enumerate() {
            let z = 0.5 * (near + far);
            let p = camera.eye() + forward * z;
            let clip = set.cascades[i].view_proj * Vec4::from(((p - camera.eye()).as_vec3(), 1.0));
            assert!(
                clip.x.abs() < 1.0 && clip.y.abs() < 1.0,
                "cascade {i}: {clip}"
            );
            assert!(
                (0.0..1.0).contains(&clip.z),
                "cascade {i}: depth {}",
                clip.z
            );
            near = far;
        }
    }

    #[test]
    fn a_cascade_reaches_what_overlaps_its_footprint_and_is_not_behind_it() {
        let camera = Camera::default();
        let set = fit(&camera, 1.5, &params(), sun(), &[]);
        let b = set.cascades[0].bounds;
        let (_, _, forward) = camera.basis_f64();
        let (lx, ly, lz) = light_basis(sun());
        let here = forward * 0.5 * (camera.near() + set.splits[0]);
        assert!(b.reaches(here, 0.1), "the slice's own middle");
        // Far to the side, in either light axis: out.
        assert!(!b.reaches(here + lx * 1e4, 1.0));
        assert!(!b.reaches(here - ly * 1e4, 1.0));
        // Between the light and the map: still reaches, however high (it shades the map).
        assert!(b.reaches(here + lz * 1e4, 1.0));
        // Deep behind the map as seen from the light: cannot put depth in it.
        assert!(!b.reaches(here - lz * 1e4, 1.0));
        // A big sphere whose edge touches the footprint counts, a small one beside it does not.
        let edge = here + lx * (b.half + 5.0);
        assert!(b.reaches(edge, 6.0) && !b.reaches(edge, 4.0));
    }

    #[test]
    fn nearer_cascades_cover_less_than_farther_ones() {
        let camera = Camera::default();
        let set = fit(&camera, 1.5, &params(), sun(), &[]);
        let halves: Vec<f64> = set.cascades.iter().map(|c| c.bounds.half).collect();
        assert!(halves.windows(2).all(|w| w[0] < w[1]), "{halves:?}");
    }

    #[test]
    fn moving_the_camera_shifts_shadow_texels_by_whole_numbers() {
        // The texel grid is fixed in the world: a point's texel position changes by an integer
        // when the camera moves, so nothing shimmers (the sub-texel part is identical).
        let point = DVec3::new(3.3, 0.7, -2.1);
        let mut camera = Camera::default();
        let a = fit(&camera, 1.5, &params(), sun(), &[]);
        let before = texel_of(&camera, &a, 0, point);
        camera.target += DVec3::new(0.0371, 0.0, 0.0123);
        let b = fit(&camera, 1.5, &params(), sun(), &[]);
        assert_eq!(a.cascades[0].texel, b.cascades[0].texel, "same radius");
        let after = texel_of(&camera, &b, 0, point);
        for (u, v) in [(before.0, after.0), (before.1, after.1)] {
            let shift = v - u;
            assert!((shift - shift.round()).abs() < 2e-2, "shift {shift}");
        }
    }

    #[test]
    fn turning_the_camera_does_not_resize_the_maps() {
        let mut camera = Camera::default();
        let a = fit(&camera, 1.5, &params(), sun(), &[]);
        camera.yaw += 1.1;
        camera.pitch -= 0.3;
        let b = fit(&camera, 1.5, &params(), sun(), &[]);
        let sizes = |s: &CascadeSet| s.cascades.iter().map(|c| c.texel).collect::<Vec<_>>();
        assert_eq!(sizes(&a), sizes(&b));
    }

    #[test]
    fn a_tall_caster_beside_the_slice_extends_the_depth_range() {
        let camera = Camera::default();
        let empty = fit(&camera, 1.5, &params(), sun(), &[]);
        // A tower 30 units above the target along the light, a little to the side.
        let tower = (camera.target - camera.eye() + sun() * 30.0, 2.0);
        let with = fit(&camera, 1.5, &params(), sun(), &[tower]);
        assert!(with.cascades[0].range > empty.cascades[0].range + 20.0);
        // A caster far off to the side of every map changes nothing.
        let far_away = (DVec3::new(1e6, 0.0, 0.0), 1.0);
        assert_eq!(fit(&camera, 1.5, &params(), sun(), &[far_away]), empty);
    }

    #[test]
    fn far_from_the_origin_the_fit_stays_precise_and_finite() {
        let camera = Camera {
            target: DVec3::new(2.0e8, 50.0, -3.0e8),
            distance: 40.0,
            ..Camera::default()
        };
        let set = fit(&camera, 1.5, &params(), sun(), &[]);
        let (_, _, forward) = camera.basis_f64();
        let p = camera.eye() + forward * 20.0;
        let clip = set.cascades[0].view_proj * Vec4::from(((p - camera.eye()).as_vec3(), 1.0));
        assert!(clip.x.abs() < 1.0 && clip.y.abs() < 1.0, "{clip}");
        assert!(set.cascades.iter().all(|c| c.view_proj.is_finite()));
    }

    #[test]
    fn off_shadows_are_all_zero_and_on_ones_fill_the_block() {
        assert!(CascadeSet::floats(None).iter().all(|&v| v == 0.0));
        let camera = Camera::default();
        let p = params();
        let set = fit(&camera, 1.5, &p, sun(), &[]);
        let f = CascadeSet::floats(Some((&set, &p)));
        assert_eq!(f.len(), 20 + 64);
        assert_eq!(f[0], 1.0);
        assert_eq!(f[16], 4.0);
    }
}
