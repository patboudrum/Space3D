//! Atmosphere halos and translucent rings in the tracer, against an independent CPU integration
//! of the same single-scattering model (`shaders/pathtrace_atmo.wgsl`, mirrored by `halo` below
//! with a thousand steps instead of sixteen) and closed forms.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtCamera, PtPlanet, PtScene, PtStar, RenderOptions};
use space3d_spacekit::{
    LightKind, PlanetKind, PlanetParams, StarKind, StarParams, atmosphere_shell, ring_color_at,
    ring_density,
};

const W: u32 = 64;
const H: u32 = 64;
const COLOUR: [f32; 3] = [0.3, 0.5, 1.0];
/// Mie optical depth relative to the Rayleigh one (`MIE_SHARE` of the shader).
const MIE_SHARE: f64 = 0.3;

/// Direction through the point `(x + fx, y + fy)` of the image (`fx`, `fy` in `0..1` inside a pixel).
fn dir_at(c: &PtCamera, x: u32, y: u32, fx: f64, fy: f64) -> DVec3 {
    let tan = (c.fov_y * 0.5).tan();
    let nx = (f64::from(x) + fx) / f64::from(W) * 2.0 - 1.0;
    let ny = 1.0 - (f64::from(y) + fy) / f64::from(H) * 2.0;
    (c.forward + c.right * (nx * tan) + c.up * (ny * tan)).normalize()
}

fn pixel_dir(c: &PtCamera, x: u32, y: u32) -> DVec3 {
    dir_at(c, x, y, 0.5, 0.5)
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A bare moon with an atmosphere of strength `atmosphere` and the colour [`COLOUR`], radius 1.
fn planet(atmosphere: f32) -> PlanetParams {
    PlanetParams {
        atmosphere,
        atmosphere_color: COLOUR,
        clouds: 0.0,
        city_lights: 0.0,
        relief: 0.0,
        ..PlanetParams::new(PlanetKind::Moon, 5)
    }
}

/// A sun of radiance `radiance` shining along `shine`.
fn sun(shine: DVec3, radiance: f32) -> space3d_pathtracer::PtLight {
    light(LightKind::Sun, DVec3::ZERO, shine, |l| {
        l.intensity = radiance;
        l.size = 0.0;
    })
}

fn scene(atmosphere: f32, shine: DVec3) -> PtScene {
    PtScene {
        planets: vec![PtPlanet {
            planet: planet(atmosphere),
            world: DMat4::IDENTITY,
            id: 0,
        }],
        lights: vec![sun(shine, 1.0)],
        ..PtScene::default()
    }
}

fn camera_at(eye: DVec3, target: DVec3) -> PtCamera {
    PtCamera::look_at(eye, target, DVec3::Y, 30f64.to_radians())
}

/// The model of the shader by numerical integration: light scattered towards the eye along the
/// ray from `eye` along `d` (cut by the unit planet when it is hit) and the share let through.
/// `to_light` points to the light, `key` is its Lambert radiance (before the halo's boost of 1.3).
fn halo(eye: DVec3, d: DVec3, to_light: DVec3, key: f64, atmosphere: f32) -> ([f64; 3], [f64; 3]) {
    halo_with(eye, d, to_light, key, atmosphere, MIE_SHARE)
}

fn halo_with(
    eye: DVec3,
    d: DVec3,
    to_light: DVec3,
    key: f64,
    atmosphere: f32,
    mie_share: f64,
) -> ([f64; 3], [f64; 3]) {
    let shell = f64::from(atmosphere_shell(atmosphere));
    let b = -eye.dot(d);
    let q = eye + d * b;
    let disc = shell * shell - q.length_squared();
    if disc <= 0.0 {
        return ([0.0; 3], [1.0; 3]);
    }
    let (t0, mut t1) = ((b - disc.sqrt()).max(0.0), b + disc.sqrt());
    let planet = 1.0 - q.length_squared();
    if planet > 0.0 && b - planet.sqrt() > 0.0 {
        t1 = t1.min(b - planet.sqrt());
    }
    if t1 <= t0 {
        return ([0.0; 3], [1.0; 3]);
    }
    let thickness = shell - 1.0;
    let (c, g) = (d.dot(to_light), 0.76f64);
    let phase_r = 0.6 + 0.4 * c * c;
    let phase_m = (1.0 - g * g) / (1.0 + g * g - 2.0 * g * c).powf(1.5);
    let steps = 1000;
    let ds = (t1 - t0) / f64::from(steps);
    let (mut light, mut trans) = ([0.0; 3], [1.0; 3]);
    // The extinction's colour: the tint's hue at its mean level (blue goes first).
    let mean = COLOUR.iter().map(|&c| f64::from(c)).sum::<f64>() / 3.0;
    for i in 0..steps {
        let pos = eye + d * (t0 + (f64::from(i) + 0.5) * ds);
        let alt = ((pos.length() - 1.0) / thickness).clamp(0.0, 1.0);
        let air = (1.0 - alt) * ds * 2.5 / thickness;
        let optical_r = (-alt * 5.0).exp() * air;
        let optical_m = (-alt * 15.0).exp() * air * mie_share;
        let mu = pos.normalize().dot(to_light);
        let lit = smoothstep(-0.25, 0.35, mu);
        let twilight = (-mu * mu * 18.0).exp();
        let red = [1.0, 0.45, 0.2];
        for k in 0..3 {
            let tint = f64::from(COLOUR[k]) * (1.0 - twilight * 0.55) + red[k] * twilight * 0.55;
            light[k] +=
                key * 1.3 * lit * trans[k] * (tint * phase_r * optical_r + phase_m * optical_m);
            trans[k] *= (-(f64::from(COLOUR[k]) / mean * optical_r + optical_m)).exp();
        }
    }
    (light, trans)
}

/// Sums, over the pixels whose ray misses the planet but crosses the shell, the rendered green
/// channel and the model's, split into the left and right half of the image.
fn limb_sums(
    image: &[[f32; 4]],
    camera: &PtCamera,
    to_light: DVec3,
    key: f64,
    atmosphere: f32,
) -> [(f64, f64); 2] {
    limb_sums_with(image, camera, to_light, key, atmosphere, MIE_SHARE)
}

fn limb_sums_with(
    image: &[[f32; 4]],
    camera: &PtCamera,
    to_light: DVec3,
    key: f64,
    atmosphere: f32,
    mie_share: f64,
) -> [(f64, f64); 2] {
    let mut sums = [(0.0, 0.0); 2];
    for y in 0..H {
        for x in 0..W {
            let d = pixel_dir(camera, x, y);
            let b = -camera.eye.dot(d);
            // Not the pixels on the planet's edge: a sample may land on the ground.
            let footprint = 2.0 * (camera.fov_y * 0.5).tan() * camera.eye.length() / f64::from(H);
            if b > 0.0 && (camera.eye + d * b).length() < 1.0 + 1.5 * footprint {
                continue;
            }
            // The halo changes fast across a pixel at the rim: average the model over the pixel.
            let mut want = 0.0;
            for (i, j) in (0..16).map(|k| (k % 4, k / 4)) {
                let d = dir_at(
                    camera,
                    x,
                    y,
                    (f64::from(i) + 0.5) / 4.0,
                    (f64::from(j) + 0.5) / 4.0,
                );
                want += halo_with(camera.eye, d, to_light, key, atmosphere, mie_share).0[1] / 16.0;
            }
            let side = usize::from(x >= W / 2);
            sums[side].0 += f64::from(image[(y * W + x) as usize][1]);
            sums[side].1 += want;
        }
    }
    sums
}

fn assert_close(name: &str, (got, want): (f64, f64), tolerance: f64) {
    eprintln!("{name}: {:.3} (got {got:.2}, model {want:.2})", got / want);
    assert!(
        want > 0.2,
        "{name}: the model gives almost nothing ({want})"
    );
    assert!(
        (got - want).abs() <= tolerance * want,
        "{name}: {got} vs {want}"
    );
}

#[test]
fn the_limb_is_lit_on_the_sun_side_and_dark_on_the_other() {
    let Some(gpu) = device() else { return };
    // The sun shines from the left (+x side is dark): the halo hugs the lit limb only.
    let to_light = DVec3::new(-1.0, 0.0, 0.0);
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0), DVec3::ZERO);
    let image = render(&gpu, &scene(0.8, -to_light), &camera, &options(W, H, 4));
    let [lit, dark] = limb_sums(&image, &camera, to_light, 1.0, 0.8);
    assert_close("lit limb", lit, 0.08);
    assert!(
        dark.0 < 0.35 * lit.0,
        "the dark limb glows: {dark:?} vs {lit:?}"
    );
    dump("p7.1d-atmosphere", &image, W);
}

#[test]
fn light_from_behind_the_planet_makes_a_bright_rim() {
    let Some(gpu) = device() else { return };
    // Looking at the sun past the limb: the forward lobe of the thin Mie layer dominates.
    let to_light = DVec3::new(0.0, 0.0, -1.0);
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0), DVec3::ZERO);
    let image = render(&gpu, &scene(0.5, -to_light), &camera, &options(W, H, 4));
    let [a, b] = limb_sums(&image, &camera, to_light, 1.0, 0.5);
    assert_close("rim", (a.0 + b.0, a.1 + b.1), 0.08);
}

#[test]
fn a_thin_white_mie_layer_hugs_the_ground_against_the_light() {
    let Some(gpu) = device() else { return };
    // A close look at the top of the limb with the sun behind the planet: the Mie layer, thin
    // and low, adds a white glare in the last few hundredths above the ground.
    let to_light = DVec3::new(0.0, 0.0, -1.0);
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 0.0, 4.0),
        DVec3::new(0.0, 1.03, 0.0),
        DVec3::Y,
        1.5f64.to_radians(),
    );
    let image = render(&gpu, &scene(0.5, -to_light), &camera, &options(W, H, 8));
    let [a, b] = limb_sums(&image, &camera, to_light, 1.0, 0.5);
    let total = (a.0 + b.0, a.1 + b.1);
    assert_close("Mie glare", total, 0.08);
    // The model without the layer is well below: the test can tell the layer is there.
    let [a0, b0] = limb_sums_with(&image, &camera, to_light, 1.0, 0.5, 0.0);
    let without = (a0.1 + b0.1) / total.1;
    assert!(without < 0.9, "the glare is not Mie's: {without}");
}

#[test]
fn a_thicker_atmosphere_shows_more_and_none_shows_nothing() {
    let Some(gpu) = device() else { return };
    let to_light = DVec3::new(-1.0, 0.2, 0.3).normalize();
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0), DVec3::ZERO);
    let mut total = Vec::new();
    for atmosphere in [0.0, 0.3, 1.0] {
        let image = render(
            &gpu,
            &scene(atmosphere, -to_light),
            &camera,
            &options(W, H, 4),
        );
        let [lit, _] = limb_sums(&image, &camera, to_light, 1.0, atmosphere);
        total.push(lit.0);
        if atmosphere == 1.0 {
            assert_close("thick atmosphere", lit, 0.08);
        }
    }
    assert_eq!(total[0], 0.0, "a planet without atmosphere has no halo");
    assert!(total[1] > 1.0 && total[2] > total[1], "{total:?}");
}

#[test]
fn the_ground_is_seen_through_the_air() {
    let Some(gpu) = device() else { return };
    // The disc's pixels are the bare surface dimmed by the air in front of it plus the air's own
    // light: compare with the same planet without atmosphere.
    let to_light = DVec3::new(-0.6, 0.3, 0.74).normalize();
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0), DVec3::ZERO);
    // No bounce: the air's light that the ground would receive (a skylight) is another matter.
    let opts = RenderOptions {
        bounces: 0,
        ..options(W, H, 16)
    };
    let bare = render(&gpu, &scene(0.0, -to_light), &camera, &opts);
    let air = render(&gpu, &scene(1.0, -to_light), &camera, &opts);
    let (mut got, mut want) = ([0.0; 3], [0.0; 3]);
    for y in 0..H {
        for x in 0..W {
            let d = pixel_dir(&camera, x, y);
            let b = -camera.eye.dot(d);
            // Near the limb the ray grazes the ground and the air is long; keep the whole disc.
            if (camera.eye + d * b).length() > 0.97 {
                continue;
            }
            let (light, trans) = halo(camera.eye, d, to_light, 1.0, 1.0);
            let i = (y * W + x) as usize;
            for k in 0..3 {
                got[k] += f64::from(air[i][k]);
                want[k] += f64::from(bare[i][k]) * trans[k] + light[k];
            }
        }
    }
    // Per colour: the air takes the blue first, so the ground behind it turns warm.
    for (k, name) in ["red", "green", "blue"].iter().enumerate() {
        assert_close(
            &format!("disc through the air ({name})"),
            (got[k], want[k]),
            0.06,
        );
    }
}

#[test]
fn the_air_can_be_crossed_from_inside() {
    let Some(gpu) = device() else { return };
    // A camera 0.05 above the ground looking along the horizon: the rays start in the air.
    let to_light = DVec3::new(0.0, 1.0, 0.0);
    let eye = DVec3::new(0.0, 0.0, 1.05);
    let camera = camera_at(eye, eye + DVec3::X);
    let image = render(&gpu, &scene(0.7, -to_light), &camera, &options(W, H, 4));
    // The left half looks down at the ground: only the right half has air to compare.
    let [_, up] = limb_sums(&image, &camera, to_light, 1.0, 0.7);
    assert_close("inside", up, 0.1);
}

#[test]
fn a_star_lights_the_halo_by_its_solid_angle() {
    let Some(gpu) = device() else { return };
    // A star of radius 2 and intensity 1 at distance 40 on the left: a Lambert radiance of
    // `radiance (r / d)^2` times the mean of the limb-darkened disc.
    let star = StarParams {
        intensity: 1.0,
        temperature: 5800.0,
        granulation: 0.0,
        ..StarParams::new(StarKind::Sun, 3)
    };
    let mut s = scene(0.8, DVec3::X);
    s.lights.clear();
    s.stars = vec![PtStar {
        star,
        world: DMat4::from_translation(DVec3::new(-40.0, 0.0, 0.0))
            * DMat4::from_scale(DVec3::splat(2.0)),
        id: 0,
    }];
    let camera = camera_at(DVec3::new(0.0, 0.0, 4.0), DVec3::ZERO);
    let image = render(&gpu, &s, &camera, &options(W, H, 4));
    let radiance = star
        .color()
        .map(|c| f64::from(c) * 100.0 * 0.05 * 0.05 * 0.78);
    let reference = limb_sums(&image, &camera, DVec3::NEG_X, radiance[1], 0.8);
    assert_close("star-lit limb", reference[0], 0.1);
}

#[test]
fn a_ring_scatters_the_light_that_comes_from_behind_it() {
    let Some(gpu) = device() else { return };
    // Seen from above, the sun below: the camera sees the ring's shadow side, which still
    // shows half of what the lit side shows (the ring's transmission), at the same density.
    let ring = PlanetParams {
        ring: 1.0,
        ring_inner: 1.5,
        ring_outer: 2.5,
        atmosphere: 0.0,
        ..PlanetParams::new(PlanetKind::Gas, 4)
    };
    let camera = top_camera(9.0, 40.0);
    let ring_sum = |shine: DVec3| {
        let s = PtScene {
            planets: vec![PtPlanet {
                planet: ring,
                world: DMat4::IDENTITY,
                id: 0,
            }],
            lights: vec![sun(shine, 1.0)],
            ..PtScene::default()
        };
        let image = render(&gpu, &s, &camera, &options(W, H, 128));
        let (mut got, mut want, mut n) = (0.0f64, 0.0f64, 0.0);
        for y in 0..H {
            for x in 0..W {
                let d = pixel_dir(&camera, x, y);
                let r = (camera.eye + d * (-camera.eye.y / d.y)).length() as f32;
                if !(1.6..2.4).contains(&r) {
                    continue;
                }
                got += f64::from(image[(y * W + x) as usize][1]);
                want += f64::from(ring_density(&ring, r) * ring_color_at(&ring, r)[1]);
                n += 1.0;
            }
        }
        assert!(n > 300.0);
        (got / n, want / n)
    };
    let lit = ring_sum(DVec3::NEG_Y);
    let far = ring_sum(DVec3::Y);
    assert!((lit.0 - lit.1).abs() < 0.07 * lit.1, "lit side: {lit:?}");
    assert!(
        (far.0 - 0.5 * far.1).abs() < 0.07 * far.1,
        "shadow side: {far:?} (half of the lit side expected)"
    );
}

/// The picture of the docs: `SPACE3D_PT_DUMP=dir cargo test -p space3d-pathtracer --test
/// atmosphere demo_atmosphere -- --ignored` writes `p7.1d-atmosphere-demo.png` (the folder must
/// exist): a crescent world with its halo and a ringed giant whose ring is lit from behind.
#[test]
#[ignore = "writes an image"]
fn demo_atmosphere() {
    let Some(gpu) = device() else { return };
    let tilt = DMat4::from_quat(glam::DQuat::from_euler(glam::EulerRot::XYZ, 0.5, 0.0, -0.2));
    let giant = PlanetParams {
        ring: 0.8,
        ring_inner: 1.4,
        ring_outer: 2.3,
        atmosphere: 0.5,
        ..PlanetParams::new(PlanetKind::Gas, 8)
    };
    let star = StarParams {
        intensity: 0.7,
        temperature: 5600.0,
        granulation: 0.0,
        ..StarParams::new(StarKind::Sun, 3)
    };
    let scene = PtScene {
        planets: vec![
            PtPlanet {
                planet: PlanetParams {
                    atmosphere: 0.9,
                    ..PlanetParams::new(PlanetKind::Terrestrial, 21)
                },
                world: DMat4::from_translation(DVec3::new(-2.6, -0.2, 0.0))
                    * DMat4::from_scale(DVec3::splat(2.4)),
                id: 0,
            },
            PtPlanet {
                planet: giant,
                world: DMat4::from_translation(DVec3::new(4.6, 0.6, -5.0))
                    * tilt
                    * DMat4::from_scale(DVec3::splat(1.5)),
                id: 0,
            },
        ],
        stars: vec![PtStar {
            star,
            world: DMat4::from_translation(DVec3::new(-11.0, 3.0, -28.0))
                * DMat4::from_scale(DVec3::splat(2.0)),
            id: 0,
        }],
        ..PtScene::default()
    };
    let camera = camera_at(DVec3::new(0.0, 0.4, 13.0), DVec3::new(0.6, 0.2, 0.0));
    let camera = PtCamera {
        fov_y: 38f64.to_radians(),
        ..camera
    };
    let image = render(&gpu, &scene, &camera, &options(960, 540, 192));
    dump("p7.1d-atmosphere-demo", &image, 960);
}
