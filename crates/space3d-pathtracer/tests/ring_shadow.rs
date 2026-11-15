//! A planet's ring shades its own halo (`ring_shadow` in `shaders/pathtrace_atmo.wgsl`): the
//! light that reaches a point of the air crosses the ring's plane once and the ring lets through
//! what its opacity leaves. The camera sits in the ring's plane (the ring is edge on, invisible)
//! so only the halo is compared, against an independent CPU integration of the same model. The
//! ring of **another** planet shades the halo the same way (`eclipse` calls `ring_shadow`).

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_pathtracer::{PtCamera, PtPlanet, PtScene};
use space3d_spacekit::{LightKind, PlanetKind, PlanetParams, atmosphere_shell, ring_density};

const W: u32 = 64;
const H: u32 = 64;
const COLOUR: [f32; 3] = [0.3, 0.5, 1.0];
const MIE_SHARE: f64 = 0.3;

fn planet(ring: f32) -> PlanetParams {
    PlanetParams {
        atmosphere: 0.8,
        atmosphere_color: COLOUR,
        clouds: 0.0,
        city_lights: 0.0,
        relief: 0.0,
        ring,
        ring_inner: 1.4,
        ring_outer: 2.6,
        ..PlanetParams::new(PlanetKind::Moon, 5)
    }
}

fn scene(ring: f32, to_light: DVec3) -> PtScene {
    PtScene {
        planets: vec![PtPlanet {
            planet: planet(ring),
            world: DMat4::IDENTITY,
            id: 0,
        }],
        lights: vec![light(LightKind::Sun, DVec3::ZERO, -to_light, |l| {
            l.intensity = 1.0;
            l.size = 0.0;
        })],
        ..PtScene::default()
    }
}

/// In the ring's plane (`y = 0`), so the ring is edge on and no ray of the image crosses it.
fn camera() -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, 0.0, 6.0),
        DVec3::ZERO,
        DVec3::Y,
        30f64.to_radians(),
    )
}

fn dir_at(c: &PtCamera, x: u32, y: u32, fx: f64, fy: f64) -> DVec3 {
    let tan = (c.fov_y * 0.5).tan();
    let nx = (f64::from(x) + fx) / f64::from(W) * 2.0 - 1.0;
    let ny = 1.0 - (f64::from(y) + fy) / f64::from(H) * 2.0;
    (c.forward + c.right * (nx * tan) + c.up * (ny * tan)).normalize()
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The share of the light that a ring lets through to a point of the air (1 for no ring).
type Shade<'a> = &'a dyn Fn(DVec3) -> f64;

/// The planet's own ring (opacity `ring`, 0 for none), in the plane `y = 0`.
fn own_ring(ring: f32, to_light: DVec3) -> impl Fn(DVec3) -> f64 {
    ring_through(ring, DVec3::ZERO, 1.0, to_light)
}

/// A ring of radius scale `scale` around `centre` (in the plane `y = centre.y`): the light that
/// reaches `pos` crosses it once and gets what its opacity leaves.
fn ring_through(ring: f32, centre: DVec3, scale: f64, to_light: DVec3) -> impl Fn(DVec3) -> f64 {
    move |pos| {
        if ring <= 0.0 || to_light.y.abs() < 1e-4 {
            return 1.0;
        }
        let t = (centre.y - pos.y) / to_light.y;
        if t <= 0.0 {
            return 1.0;
        }
        let at = pos + to_light * t - centre;
        1.0 - f64::from(ring_density(
            &planet(ring),
            (at.x.hypot(at.z) / scale) as f32,
        ))
    }
}

/// The green light the halo sends along `d` from the eye (the model of the shader, 200 steps),
/// `shade` dimming the light at each step.
fn halo_green(eye: DVec3, d: DVec3, to_light: DVec3, shade: Shade) -> f64 {
    let shell = f64::from(atmosphere_shell(0.8));
    let b = -eye.dot(d);
    let q = eye + d * b;
    let disc = shell * shell - q.length_squared();
    if disc <= 0.0 {
        return 0.0;
    }
    let (t0, mut t1) = ((b - disc.sqrt()).max(0.0), b + disc.sqrt());
    let ground = 1.0 - q.length_squared();
    if ground > 0.0 && b - ground.sqrt() > 0.0 {
        t1 = t1.min(b - ground.sqrt());
    }
    if t1 <= t0 {
        return 0.0;
    }
    let thickness = shell - 1.0;
    let (c, g) = (d.dot(to_light), 0.76f64);
    let phase_r = 0.6 + 0.4 * c * c;
    let phase_m = (1.0 - g * g) / (1.0 + g * g - 2.0 * g * c).powf(1.5);
    let steps = 200;
    let ds = (t1 - t0) / f64::from(steps);
    let mean = COLOUR.iter().map(|&c| f64::from(c)).sum::<f64>() / 3.0;
    let (mut light, mut trans) = (0.0, 1.0);
    for i in 0..steps {
        let pos = eye + d * (t0 + (f64::from(i) + 0.5) * ds);
        let alt = ((pos.length() - 1.0) / thickness).clamp(0.0, 1.0);
        let air = (1.0 - alt) * ds * 2.5 / thickness;
        let optical_r = (-alt * 5.0).exp() * air;
        let optical_m = (-alt * 15.0).exp() * air * MIE_SHARE;
        let mu = pos.normalize().dot(to_light);
        let twilight = (-mu * mu * 18.0).exp();
        let tint = f64::from(COLOUR[1]) * (1.0 - twilight * 0.55) + 0.45 * twilight * 0.55;
        let lit = smoothstep(-0.25, 0.35, mu) * shade(pos);
        light += 1.3 * lit * trans * (tint * phase_r * optical_r + phase_m * optical_m);
        trans *= (-(f64::from(COLOUR[1]) / mean * optical_r + optical_m)).exp();
    }
    light
}

/// Rendered and modelled halo summed over the pixels that look at the air only (not the
/// planet's disc and its rim), for the rows `rows`.
fn sums(
    image: &[[f32; 4]],
    to_light: DVec3,
    shade: Shade,
    rows: std::ops::Range<u32>,
) -> (f64, f64) {
    let cam = camera();
    let footprint = 2.0 * (cam.fov_y * 0.5).tan() * cam.eye.length() / f64::from(H);
    let (mut got, mut want) = (0.0, 0.0);
    for y in rows {
        for x in 0..W {
            let d = dir_at(&cam, x, y, 0.5, 0.5);
            let b = -cam.eye.dot(d);
            if b > 0.0 && (cam.eye + d * b).length() < 1.0 + 1.5 * footprint {
                continue;
            }
            for (i, j) in (0..4).map(|k| (k % 2, k / 2)) {
                let d = dir_at(
                    &cam,
                    x,
                    y,
                    (f64::from(i) + 0.5) / 2.0,
                    (f64::from(j) + 0.5) / 2.0,
                );
                want += halo_green(cam.eye, d, to_light, shade) / 4.0;
            }
            got += f64::from(image[(y * W + x) as usize][1]);
        }
    }
    (got, want)
}

fn elevated_sun() -> DVec3 {
    let a = 25f64.to_radians();
    DVec3::new(-a.cos(), a.sin(), 0.0)
}

#[test]
fn the_ring_shades_the_halo_it_stands_over() {
    let Some(gpu) = device() else { return };
    // The sun is 25 degrees above the ring's plane, on the left: the southern half of the halo
    // (below the plane) looks at the sun through the ring, the northern half does not.
    let to_light = elevated_sun();
    let image = render(&gpu, &scene(1.0, to_light), &camera(), &options(W, H, 4));
    let free = render(&gpu, &scene(0.0, to_light), &camera(), &options(W, H, 4));
    dump("p7.1d-ring-shadow", &image, W);
    let south = sums(&image, to_light, &own_ring(1.0, to_light), H / 2..H);
    let south_free = sums(&free, to_light, &own_ring(0.0, to_light), H / 2..H);
    let north = sums(&image, to_light, &own_ring(1.0, to_light), 0..H / 2);
    let north_free = sums(&free, to_light, &own_ring(0.0, to_light), 0..H / 2);
    eprintln!("south {south:?} free {south_free:?}; north {north:?} free {north_free:?}");
    // The model is sensitive to the ring (a test that cannot fail proves nothing).
    assert!(
        south.1 < 0.85 * south_free.1,
        "the ring hardly shades anything"
    );
    assert!(
        (south.0 - south.1).abs() < 0.1 * south.1,
        "south: {} vs {}",
        south.0,
        south.1
    );
    assert!(
        south.0 < 0.85 * south_free.0,
        "the halo is not in the ring's shadow"
    );
    // Above the plane the ring is behind the light's line of sight: nothing changes.
    assert!(
        (north.0 - north_free.0).abs() < 0.03 * north_free.0,
        "north: {} vs {}",
        north.0,
        north_free.0
    );
}

#[test]
fn a_light_in_the_rings_plane_sees_it_edge_on() {
    let Some(gpu) = device() else { return };
    let to_light = DVec3::new(-1.0, 0.0, 0.0);
    let image = render(&gpu, &scene(1.0, to_light), &camera(), &options(W, H, 4));
    let free = render(&gpu, &scene(0.0, to_light), &camera(), &options(W, H, 4));
    let (got, want) = (
        sums(&image, to_light, &own_ring(1.0, to_light), 0..H),
        sums(&free, to_light, &own_ring(0.0, to_light), 0..H),
    );
    eprintln!("{got:?} vs {want:?}");
    assert!(want.0 > 1.0, "no halo to compare");
    assert!(
        (got.0 - want.0).abs() < 0.03 * want.0,
        "{} vs {}",
        got.0,
        want.0
    );
}

/// A bare world at the origin (halo, no ring) and, `height` above it, a big world with a ring:
/// radius 2, so its ring (1.4 to 2.6 radii) is a band 2.8 to 5.2 across, in the plane
/// `y = height`. Its own halo is off, and it is out of the camera's field.
fn two_worlds(ring: f32, height: f64, to_light: DVec3) -> PtScene {
    let mut s = scene(0.0, to_light);
    s.planets.push(PtPlanet {
        planet: PlanetParams {
            atmosphere: 0.0,
            ..planet(ring)
        },
        world: DMat4::from_scale_rotation_translation(
            DVec3::splat(2.0),
            DQuat::IDENTITY,
            DVec3::new(0.0, height, 0.0),
        ),
        id: 0,
    });
    s
}

/// A sun tilted 22 degrees from the vertical, towards -x: the line from the halo to the sun
/// crosses a plane 10 above at about 4 to the left, over the band of a ring of radius 2.8 to 5.2.
fn tilted_sun() -> DVec3 {
    DVec3::new(-0.4, 1.0, 0.0).normalize()
}

#[test]
fn the_ring_of_another_world_shades_the_halo() {
    let Some(gpu) = device() else { return };
    let to_light = tilted_sun();
    let height = 10.0;
    let image = render(
        &gpu,
        &two_worlds(1.0, height, to_light),
        &camera(),
        &options(W, H, 4),
    );
    let free = render(
        &gpu,
        &two_worlds(0.0, height, to_light),
        &camera(),
        &options(W, H, 4),
    );
    dump("p7.1d-other-ring-shadow", &image, W);
    let shade = ring_through(1.0, DVec3::new(0.0, height, 0.0), 2.0, to_light);
    let none = ring_through(0.0, DVec3::ZERO, 1.0, to_light);
    let got = sums(&image, to_light, &shade, 0..H);
    let bare = sums(&free, to_light, &none, 0..H);
    eprintln!("ring {got:?} bare {bare:?}");
    // The model is sensitive to the ring (a test that cannot fail proves nothing).
    assert!(got.1 < 0.85 * bare.1, "the ring hardly shades anything");
    assert!(
        (got.0 - got.1).abs() < 0.1 * got.1,
        "{} vs {}",
        got.0,
        got.1
    );
    assert!(
        got.0 < 0.85 * bare.0,
        "the halo is not in the ring's shadow"
    );
    // Without a ring the two worlds do not touch each other's halo.
    assert!(
        (bare.0 - bare.1).abs() < 0.05 * bare.1,
        "{} vs {}",
        bare.0,
        bare.1
    );
}

#[test]
fn a_ring_on_the_far_side_of_the_light_shades_nothing() {
    let Some(gpu) = device() else { return };
    let to_light = tilted_sun();
    // The same ring, below the world: the sun is above, the line to it never reaches the ring.
    let image = render(
        &gpu,
        &two_worlds(1.0, -10.0, to_light),
        &camera(),
        &options(W, H, 4),
    );
    let free = render(
        &gpu,
        &two_worlds(0.0, -10.0, to_light),
        &camera(),
        &options(W, H, 4),
    );
    let none = ring_through(0.0, DVec3::ZERO, 1.0, to_light);
    let (got, want) = (
        sums(&image, to_light, &none, 0..H),
        sums(&free, to_light, &none, 0..H),
    );
    assert!(want.0 > 1.0, "no halo to compare");
    assert!(
        (got.0 - want.0).abs() < 0.03 * want.0,
        "{} vs {}",
        got.0,
        want.0
    );
}

/// The picture of the docs: `SPACE3D_PT_DUMP=dir cargo test -p space3d-pathtracer --test
/// ring_shadow demo_ring_shadow -- --ignored` writes `p7.1d-ring-shadow-demo.png` (the folder
/// must exist): a ringed world seen a little above its ring, the halo cut by the ring's shadow.
#[test]
#[ignore = "writes an image"]
fn demo_ring_shadow() {
    let Some(gpu) = device() else { return };
    let to_light = elevated_sun();
    let mut scene = scene(0.9, to_light);
    scene.planets[0].planet.atmosphere = 1.0;
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 0.5, 6.5),
        DVec3::ZERO,
        DVec3::Y,
        40f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(960, 540, 192));
    dump("p7.1d-ring-shadow-demo", &image, 960);
}

/// The picture of the docs: `SPACE3D_PT_DUMP=dir cargo test -p space3d-pathtracer --test
/// ring_shadow demo_other_ring -- --ignored` writes `p7.1d-other-ring-demo.png` (the folder must
/// exist): a world whose halo is striped by the ring of a giant above it, out of the picture.
#[test]
#[ignore = "writes an image"]
fn demo_other_ring() {
    let Some(gpu) = device() else { return };
    let mut scene = two_worlds(0.9, 10.0, tilted_sun());
    scene.planets[0].planet.atmosphere = 1.0;
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 0.0, 6.0),
        DVec3::ZERO,
        DVec3::Y,
        40f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(960, 540, 192));
    dump("p7.1d-other-ring-demo", &image, 960);
}
