//! Headless GPU tests of large scales (P4.7): a ship a few units above a planet thousands of
//! units wide, seen from a fraction of a unit to millions of units, at the origin or a billion
//! units away. The sphere impostors must keep exact geometry at any ratio, the picture must not
//! depend on where the scene sits, and the atmosphere must work from the inside.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{PlanetKind, PlanetParams};

const SW: u32 = 256;
const SH: u32 = 192;
/// Where the far copy of every scene sits: a multiple of every grid period used here.
const FAR: DVec3 = DVec3::new(1.0e9, 0.0, -1.0e9);
/// Another far place (the world axes, drawn at the origin, are out of sight from both).
const FARTHER: DVec3 = DVec3::new(-2.0e9, 0.0, 3.0e9);

struct Shot {
    gpu: (wgpu::Device, wgpu::Queue),
    renderer: ViewportRenderer,
}

impl Shot {
    fn new() -> Option<Self> {
        let gpu = device()?;
        let mut renderer = renderer_with_cube(&gpu.0, &gpu.1);
        renderer.resize([SW, SH]);
        Some(Self { gpu, renderer })
    }

    fn render(&mut self, camera: &Camera, objects: &[DrawObject]) -> Vec<u8> {
        self.renderer.render(camera, objects);
        let texture = self.renderer.color_texture().expect("target");
        read_rgba_sized(&self.gpu.0, &self.gpu.1, texture, SW, SH)
    }
}

/// A planet of `radius` centred on `at`, with the given atmosphere setting.
fn planet(radius: f64, at: DVec3, atmosphere: f32) -> DrawObject {
    let mut params = PlanetParams::new(PlanetKind::Terrestrial, 3);
    params.atmosphere = atmosphere;
    DrawObject {
        planet: Some(params),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(at) * DMat4::from_scale(DVec3::splat(radius)),
        )
    }
}

/// A unit cube (half size 0.5) centred on `at`.
fn ship(at: DVec3) -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_translation(at) * DMat4::from_scale(DVec3::splat(0.5)),
    )
}

/// A point `altitude` above the surface of a planet of `radius` centred on `at`, off the poles.
fn above(at: DVec3, radius: f64, altitude: f64) -> DVec3 {
    at + DVec3::new(0.7, 0.3, 0.5).normalize() * (radius + altitude)
}

/// An orbit camera at `distance` from `target`, looking slightly down.
fn orbit(target: DVec3, distance: f64) -> Camera {
    Camera {
        target,
        distance,
        yaw: 0.5,
        pitch: 0.1,
        ..Camera::default()
    }
}

/// An orbit camera whose eye is at `eye` (the orbit distance is 1).
fn camera_at(eye: DVec3, yaw: f64, pitch: f64) -> Camera {
    let mut cam = Camera {
        target: DVec3::ZERO,
        distance: 1.0,
        yaw,
        pitch,
        ..Camera::default()
    };
    cam.target = eye - cam.eye();
    cam
}

fn px(img: &[u8], i: usize) -> [u8; 3] {
    [img[i * 4], img[i * 4 + 1], img[i * 4 + 2]]
}

fn distance(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3).map(|k| u32::from(a[k].abs_diff(b[k]))).sum()
}

/// Pixels where two images differ by more than `threshold` (sum over the colour channels).
fn changed(a: &[u8], b: &[u8], threshold: u32) -> usize {
    (0..(SW * SH) as usize)
        .filter(|&i| distance(px(a, i), px(b, i)) > threshold)
        .count()
}

#[test]
fn a_ship_just_above_a_huge_planet_is_never_cut_by_it() {
    let Some(mut shot) = Shot::new() else { return };
    // 2 units above a planet 6000 wide: far below the sag of any mesh that stands for it.
    for (radius, at) in [(6000.0, DVec3::ZERO), (6000.0, FAR), (6.0e6, FAR)] {
        let hover = above(at, radius, 2.0);
        let cube = [ship(hover)];
        let with_planet = [planet(radius, at, 0.0), ship(hover)];
        for d in [1.5, 4.0, 30.0] {
            let cam = orbit(hover, d);
            let background = shot.render(&cam, &[]);
            let alone = shot.render(&cam, &cube);
            let together = shot.render(&cam, &with_planet);
            let mask: Vec<usize> = (0..(SW * SH) as usize)
                .filter(|&i| distance(px(&background, i), px(&alone, i)) > 0)
                .collect();
            assert!(mask.len() > 40, "r {radius} d {d}: the cube is on screen");
            let hidden = mask
                .iter()
                .filter(|&&i| px(&together, i) != px(&alone, i))
                .count();
            assert_eq!(hidden, 0, "r {radius} d {d}: planet drawn over the cube");
            let ground = changed(&together, &alone, 0);
            assert!(ground > 0, "r {radius} d {d}: the planet is drawn");
        }
    }
}

/// A planet turned so that the point under a camera at the top of the world is not a pole or any
/// other special place of its mesh.
fn tilted_planet(radius: f64, at: DVec3) -> DrawObject {
    let mut p = planet(radius, at, 0.0);
    p.world = DMat4::from_translation(at)
        * DMat4::from_rotation_x(0.65)
        * DMat4::from_rotation_z(0.4)
        * DMat4::from_scale(DVec3::splat(radius));
    p
}

#[test]
fn the_horizon_is_where_the_sphere_puts_it() {
    let Some(mut shot) = Shot::new() else { return };
    // The camera `altitude` above the surface, looking level: the horizon dips by
    // acos(r / (r + h)) below the centre of the view. A mesh standing for the sphere sags
    // by several units at this radius and puts it elsewhere.
    for (radius, altitude, at) in [
        (6000.0, 2.0, DVec3::ZERO),
        (6.0e3, 40.0, FAR),
        (6.0e6, 3.0e3, FAR),
    ] {
        let eye = at + DVec3::new(0.0, radius + altitude, 0.0);
        let cam = camera_at(eye, 0.3, 0.0);
        let empty = shot.render(&cam, &[]);
        let img = shot.render(&cam, &[tilted_planet(radius, at)]);
        let column = SW as usize / 2;
        let row = (0..SH as usize)
            .find(|&y| {
                distance(
                    px(&empty, y * SW as usize + column),
                    px(&img, y * SW as usize + column),
                ) > 0
            })
            .expect("the planet is in view");
        let dip = (radius / (radius + altitude)).acos();
        let scale = f64::from(SH) / 2.0 / (cam.fov_y / 2.0).tan();
        let expected = f64::from(SH) / 2.0 + dip.tan() * scale;
        assert!(
            (row as f64 - expected).abs() < 1.6,
            "r {radius} h {altitude}: horizon at row {row}, expected {expected:.1}"
        );
    }
}

#[test]
fn the_picture_does_not_depend_on_where_the_scene_is() {
    let Some(mut shot) = Shot::new() else { return };
    for (radius, altitude) in [(6000.0, 2.0), (6.0e6, 2.0), (6.0e6, 3.0e5)] {
        let mut worst = 0;
        // A continuous zoom from the ship's scale to the planet's, in 24 steps.
        for k in 0..24 {
            let d = 1.5 * (1.0e6_f64 / 1.5).powf(f64::from(k) / 23.0);
            let mut shots = Vec::new();
            for at in [FARTHER, FAR] {
                let hover = above(at, radius, altitude);
                let scene = [planet(radius, at, 1.0), ship(hover)];
                shots.push(shot.render(&orbit(hover, d), &scene));
            }
            let off = changed(&shots[0], &shots[1], 24);
            worst = worst.max(off);
            assert!(
                off * 200 < (SW * SH) as usize,
                "r {radius} alt {altitude} d {d:.3}: {off} pixels move with the scene's position"
            );
        }
        eprintln!("r {radius} alt {altitude}: worst frame {worst} pixels");
    }
}

#[test]
fn a_continuous_zoom_changes_the_picture_smoothly() {
    let Some(mut shot) = Shot::new() else { return };
    // Zooming out by 2 % per frame, the ship shrinks monotonically and the planet never blinks.
    let at = FAR;
    let radius = 6000.0;
    let hover = above(at, radius, 40.0);
    let scene = [planet(radius, at, 1.0), ship(hover)];
    let mut last: Option<Vec<u8>> = None;
    let mut d = 2.0;
    let mut sizes = Vec::new();
    while d < 4000.0 {
        let cam = orbit(hover, d);
        let img = shot.render(&cam, &scene);
        let alone = shot.render(&cam, &[ship(hover)]);
        let empty = shot.render(&cam, &[]);
        let size = (0..(SW * SH) as usize)
            .filter(|&i| distance(px(&empty, i), px(&alone, i)) > 0)
            .count();
        sizes.push(size);
        if let Some(prev) = &last {
            // One 2 % step moves very few pixels (the picture barely changes between frames).
            assert!(
                changed(prev, &img, 40) * 4 < (SW * SH) as usize,
                "d {d:.2}: the frame jumped"
            );
        }
        last = Some(img);
        d *= 1.02;
    }
    assert!(
        sizes.windows(2).all(|w| w[1] <= w[0]),
        "ship size {sizes:?}"
    );
}

#[test]
fn the_atmosphere_is_seen_from_inside_and_stops_at_nearer_objects() {
    let Some(mut shot) = Shot::new() else { return };
    let radius = 6000.0;
    let at = FAR;
    // A camera 100 units up (inside a shell several hundred thick) looking at the horizon.
    let eye = above(at, radius, 100.0);
    let cam = camera_at(eye, 0.0, 0.0);
    let with = shot.render(&cam, &[planet(radius, at, 1.0)]);
    let without = shot.render(&cam, &[planet(radius, at, 0.0)]);
    assert!(
        changed(&with, &without, 30) * 5 > (SW * SH) as usize,
        "no air around a camera inside the atmosphere"
    );

    // A cube a few units ahead keeps its colour: the air in front of it is a few units thick.
    let ahead = eye + camera_at(eye, 0.0, 0.0).basis_f64().2 * 4.0;
    let cube = ship(ahead);
    let near = shot.render(&cam, &[planet(radius, at, 1.0), cube.clone()]);
    let flat = shot.render(&cam, &[planet(radius, at, 0.0), cube]);
    let (cx, cy) = (SW as usize / 2, SH as usize / 2);
    let i = cy * SW as usize + cx;
    assert!(
        distance(px(&near, i), px(&flat, i)) < 40,
        "the haze lies over a nearby object: {:?} vs {:?}",
        px(&near, i),
        px(&flat, i)
    );
}
