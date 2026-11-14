//! Headless GPU tests of stretched planets in the viewport: a node scaled differently on its
//! axes draws an ellipsoid (silhouette, atmosphere shell), as the path tracer does (ADR-0055),
//! and a star stays round. The silhouette is compared with the closed form of the tangent cone.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{PlanetKind, PlanetParams, StarKind, StarParams};

const SW: u32 = 256;
const SH: u32 = 192;
const DISTANCE: f64 = 12.0;
const FOV: f64 = 45.0;

struct Rig {
    gpu: (wgpu::Device, wgpu::Queue),
    renderer: ViewportRenderer,
}

impl Rig {
    fn new() -> Option<Self> {
        let gpu = device()?;
        let mut renderer = renderer_with_cube(&gpu.0, &gpu.1);
        renderer.resize([SW, SH]);
        Some(Self { gpu, renderer })
    }

    /// The scene seen from `+z` at [`DISTANCE`], looking at the origin.
    fn render(&mut self, objects: &[DrawObject]) -> Vec<u8> {
        let camera = Camera {
            target: DVec3::ZERO,
            distance: DISTANCE,
            yaw: 0.0,
            pitch: 0.0,
            fov_y: FOV.to_radians(),
        };
        self.renderer.render(&camera, objects);
        let texture = self.renderer.color_texture().expect("target");
        read_rgba_sized(&self.gpu.0, &self.gpu.1, texture, SW, SH)
    }
}

fn planet(atmosphere: f32, scale: DVec3, turn: f64) -> DrawObject {
    let params = PlanetParams {
        atmosphere,
        clouds: 0.0,
        city_lights: 0.0,
        ..PlanetParams::new(PlanetKind::Moon, 4)
    };
    DrawObject {
        planet: Some(params),
        ..DrawObject::new(
            CUBE,
            DMat4::from_rotation_z(turn) * DMat4::from_scale(scale),
        )
    }
}

/// What the picture adds to `background`: the pixel count and the bounding box half-sizes.
struct Shape {
    area: f64,
    half_width: f64,
    half_height: f64,
}

fn shape(image: &[u8], background: &[u8]) -> Shape {
    let (mut x0, mut x1, mut y0, mut y1) = (SW, 0, SH, 0);
    let mut area = 0.0;
    for y in 0..SH {
        for x in 0..SW {
            let i = ((y * SW + x) * 4) as usize;
            if image[i..i + 4] != background[i..i + 4] {
                area += 1.0;
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
        }
    }
    Shape {
        area,
        half_width: f64::from(x1 + 1 - x0) / 2.0,
        half_height: f64::from(y1 + 1 - y0) / 2.0,
    }
}

/// Pixels per unit of the tangent of the view angle.
fn pixels_per_tan() -> f64 {
    f64::from(SH) / 2.0 / (FOV.to_radians() / 2.0).tan()
}

/// The silhouette of an ellipsoid of semi-axes `a`, `b` (across the view) and `c` (along it),
/// seen from `DISTANCE` on its `c` axis: an ellipse of semi-tangents `a / sqrt(d^2 - c^2)` and
/// `b / sqrt(d^2 - c^2)` (the cone tangent to it), in pixels.
fn silhouette(a: f64, b: f64, c: f64) -> (f64, f64) {
    let k = pixels_per_tan() / (DISTANCE * DISTANCE - c * c).sqrt();
    (a * k, b * k)
}

#[test]
fn a_stretched_planet_has_the_silhouette_of_an_ellipsoid() {
    let Some(mut rig) = Rig::new() else { return };
    let background = rig.render(&[]);
    let (a, b, c) = (3.0, 1.2, 2.0);
    let image = rig.render(&[planet(0.0, DVec3::new(a, b, c), 0.0)]);
    let got = shape(&image, &background);
    let (hx, hy) = silhouette(a, b, c);
    eprintln!(
        "half sizes {:.1} x {:.1} (want {hx:.1} x {hy:.1}), area {:.0} (want {:.0})",
        got.half_width,
        got.half_height,
        got.area,
        std::f64::consts::PI * hx * hy
    );
    assert!((got.half_width - hx).abs() < 1.5, "width");
    assert!((got.half_height - hy).abs() < 1.5, "height");
    assert!(
        (got.area - std::f64::consts::PI * hx * hy).abs() < 0.03 * got.area,
        "area"
    );
    // A sphere of the mean radius is not that: the test can fail.
    assert!((got.half_width - got.half_height).abs() > 10.0);
}

#[test]
fn the_ellipsoid_follows_the_rotation_of_its_node() {
    let Some(mut rig) = Rig::new() else { return };
    let background = rig.render(&[]);
    // The same ellipse turned by 30 degrees about the view axis: same area, and the box of a
    // rotated ellipse.
    let turn = 30f64.to_radians();
    let (a, b, c) = (3.0, 1.2, 2.0);
    let image = rig.render(&[planet(0.0, DVec3::new(a, b, c), turn)]);
    let got = shape(&image, &background);
    let (hx, hy) = silhouette(a, b, c);
    let (s, k) = turn.sin_cos();
    let wide = ((hx * k).powi(2) + (hy * s).powi(2)).sqrt();
    let tall = ((hx * s).powi(2) + (hy * k).powi(2)).sqrt();
    eprintln!(
        "half sizes {:.1} x {:.1} (want {wide:.1} x {tall:.1})",
        got.half_width, got.half_height
    );
    assert!((got.half_width - wide).abs() < 1.5);
    assert!((got.half_height - tall).abs() < 1.5);
    assert!((got.area - std::f64::consts::PI * hx * hy).abs() < 0.03 * got.area);
}

#[test]
fn the_atmosphere_shell_is_as_thick_as_the_planet_is_wide() {
    let Some(mut rig) = Rig::new() else { return };
    // A flattened world: its air is thick along the long axis and thin along the short one (the
    // shell is the ellipsoid times a fixed ratio), so the halo sticks out 2.5 times further
    // sideways than up. On a sphere both would be equal.
    let scale = DVec3::new(3.0, 1.2, 3.0);
    let bare = rig.render(&[planet(0.0, scale, 0.0)]);
    let aired = rig.render(&[planet(1.0, scale, 0.0)]);
    let (body, halo) = (
        shape(&bare, &rig.render(&[])),
        shape(&aired, &rig.render(&[])),
    );
    let (side, up) = (
        halo.half_width - body.half_width,
        halo.half_height - body.half_height,
    );
    eprintln!(
        "the halo sticks out by {side:.1} px sideways, {up:.1} up (planet {:.1} x {:.1})",
        body.half_width, body.half_height
    );
    assert!(side > 2.0 && up > 0.5, "no halo");
    assert!(side > 1.7 * up, "{side} vs {up}");
}

/// Bounding box half-sizes of the pixels brighter than `luma` (the star's disc, not its glow).
fn bright_half_sizes(image: &[u8], threshold: u32) -> (f64, f64) {
    let (mut x0, mut x1, mut y0, mut y1) = (SW, 0, SH, 0);
    for y in 0..SH {
        for x in 0..SW {
            let i = ((y * SW + x) * 4) as usize;
            let l = u32::from(image[i]) + u32::from(image[i + 1]) + u32::from(image[i + 2]);
            if l > threshold {
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
        }
    }
    (f64::from(x1 + 1 - x0) / 2.0, f64::from(y1 + 1 - y0) / 2.0)
}

#[test]
fn a_star_stays_round_whatever_its_scale() {
    let Some(mut rig) = Rig::new() else { return };
    let star = |scale: DVec3| DrawObject {
        star: Some(StarParams {
            corona: 0.0,
            flare: 0.0,
            ..StarParams::new(StarKind::Sun, 5)
        }),
        ..DrawObject::new(CUBE, DMat4::from_scale(scale))
    };
    let round = bright_half_sizes(&rig.render(&[star(DVec3::splat(2.0))]), 500);
    let squashed = bright_half_sizes(&rig.render(&[star(DVec3::new(2.0, 0.7, 5.0))]), 500);
    eprintln!(
        "{round:?} and {squashed:?} (a radius of 2 is {:.1} px)",
        2.0 * pixels_per_tan() / DISTANCE
    );
    assert!(round.0 > 20.0, "the star is not there");
    assert!((round.0 - round.1).abs() < 1.5);
    assert!((round.0 - squashed.0).abs() < 1.5);
    assert!((round.1 - squashed.1).abs() < 1.5);
}

/// The picture of the docs: `SPACE3D_ELLIPSOID_OUT=file.ppm cargo test -p space3d-render --test
/// ellipsoid demo_ellipsoid -- --ignored` writes a squashed, ringed world with its air.
#[test]
#[ignore = "writes an image"]
fn demo_ellipsoid() {
    let (Some(mut rig), Some(path)) = (Rig::new(), std::env::var_os("SPACE3D_ELLIPSOID_OUT"))
    else {
        return;
    };
    let mut world = planet(1.0, DVec3::new(3.0, 1.6, 2.2), 0.3);
    if let Some(p) = world.planet.as_mut() {
        p.kind = PlanetKind::Terrestrial;
        p.ring = 0.8;
        p.ring_inner = 1.5;
        p.ring_outer = 2.3;
    }
    let image = rig.render(&[world]);
    let mut ppm = format!("P6\n{SW} {SH}\n255\n").into_bytes();
    ppm.extend(image.chunks(4).flat_map(|p| p[..3].to_vec()));
    std::fs::write(path, ppm).unwrap();
}
