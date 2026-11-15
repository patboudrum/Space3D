//! Planets, rings and stars in the tracer, against the CPU references of `space3d-spacekit`
//! (`planet_surface`, `ring_density`, `star_color`) and closed forms.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_pathtracer::{
    PtCamera, PtObject, PtPlanet, PtScene, PtStar, RenderOptions, STAR_REFERENCE_DISTANCE,
};
use space3d_spacekit::{
    LightKind, PlanetKind, PlanetParams, StarKind, StarParams, planet_surface, ring_color_at,
    ring_density,
};

const W: u32 = 64;
const H: u32 = 64;

fn near(value: f32, expected: f32, tolerance: f32) -> bool {
    (value - expected).abs() <= tolerance * expected.abs().max(1e-3)
}

/// Direction of the ray through the centre of pixel `(x, y)`.
fn pixel_dir(c: &PtCamera, w: u32, h: u32, x: u32, y: u32) -> DVec3 {
    let tan = (c.fov_y * 0.5).tan();
    let nx = (f64::from(x) + 0.5) / f64::from(w) * 2.0 - 1.0;
    let ny = 1.0 - (f64::from(y) + 0.5) / f64::from(h) * 2.0;
    (c.forward + c.right * (nx * tan * f64::from(w) / f64::from(h)) + c.up * (ny * tan)).normalize()
}

/// Outward normal where the ray from `o` along `d` meets the unit sphere at the origin.
fn unit_sphere_normal(o: DVec3, d: DVec3) -> Option<DVec3> {
    let b = o.dot(d);
    let disc = b * b - (o.length_squared() - 1.0);
    (disc > 0.0).then(|| o + d * (-b - disc.sqrt()))
}

/// A sun of radiance 1 shining along `dir`.
fn sun(dir: DVec3) -> space3d_pathtracer::PtLight {
    light(LightKind::Sun, DVec3::ZERO, dir, |l| {
        l.intensity = 1.0;
        l.size = 0.0;
    })
}

fn front_camera(distance: f64) -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, 0.0, distance),
        DVec3::ZERO,
        DVec3::Y,
        30f64.to_radians(),
    )
}

fn planet_scene(planet: PlanetParams, world: DMat4, sun_dir: DVec3) -> PtScene {
    PtScene {
        planets: vec![PtPlanet {
            planet,
            world,
            id: 0,
        }],
        lights: vec![sun(sun_dir)],
        ..PtScene::default()
    }
}

fn star_at(centre: DVec3, radius: f64, intensity: f32, kelvin: f32) -> PtStar {
    PtStar {
        star: StarParams {
            intensity,
            temperature: kelvin,
            granulation: 0.0,
            ..StarParams::new(StarKind::Sun, 3)
        },
        world: DMat4::from_translation(centre) * DMat4::from_scale(DVec3::splat(radius)),
        id: 0,
    }
}

#[test]
fn a_star_is_a_disc_of_the_right_size_and_radiance() {
    let Some(gpu) = device() else { return };
    let star = star_at(DVec3::ZERO, 1.0, 1.0, 5800.0);
    let scene = PtScene {
        stars: vec![star],
        ..PtScene::default()
    };
    let camera = front_camera(6.0);
    let image = render(&gpu, &scene, &camera, &options(W, H, 16));
    // Granulation off: the centre shows the full radiance, the limb 35 % of it.
    let level = star
        .star
        .color()
        .map(|c| c * STAR_REFERENCE_DISTANCE.powi(2));
    let centre = image[(H / 2 * W + W / 2) as usize];
    for k in 0..3 {
        assert!(near(centre[k], level[k], 0.03), "{centre:?} vs {level:?}");
    }
    // Pixels brighter than half the limb level: the disc seen at distance 6 (radius sin = 1/6).
    let inside = image.iter().filter(|p| p[0] > 0.175 * level[0]).count() as f64;
    let r_px = (1.0 / 35f64.sqrt()) / (15f64.to_radians().tan()) * f64::from(H) / 2.0;
    let expected = std::f64::consts::PI * r_px * r_px;
    assert!(
        (inside - expected).abs() < 0.05 * expected,
        "{inside} vs {expected}"
    );
    // Nothing else is lit.
    assert!(image[0][0] < 1e-6);
}

#[test]
fn a_planets_surface_is_the_viewports_and_follows_its_rotation() {
    let Some(gpu) = device() else { return };
    // A head-on sun on a diffuse-ish surface: radiance ~ albedo * cos. Compare the mean over a
    // patch of pixels with the CPU surface along the same directions (rotated into planet space).
    let turn = DQuat::from_euler(glam::EulerRot::XYZ, 0.9, 0.5, -0.4);
    let camera = front_camera(6.0);
    // No relief (its bumps bend the normal, which the CPU surface does not model), and a sun well
    // off the view axis: the glint of glossy surfaces falls 30 degrees from the axis, so only the
    // pixels within 22 degrees of it are compared.
    let to_sun = DVec3::new(0.8, 0.3, 0.52).normalize();
    for kind in PlanetKind::ALL {
        for world in [DMat4::IDENTITY, DMat4::from_quat(turn)] {
            let planet = PlanetParams {
                clouds: 0.0,
                city_lights: 0.0,
                relief: 0.0,
                atmosphere: 0.0,
                ..PlanetParams::new(kind, 11)
            };
            let scene = planet_scene(planet, world, -to_sun);
            let image = render(&gpu, &scene, &camera, &options(W, H, 64));
            let rot = DMat4::from_quat(world.to_scale_rotation_translation().1).inverse();
            let (mut got, mut want, mut n) = ([0.0f64; 3], [0.0f64; 3], 0.0);
            for y in 0..H {
                for x in 0..W {
                    let d = pixel_dir(&camera, W, H, x, y);
                    let Some(normal) = unit_sphere_normal(camera.eye, d).filter(|n| n.z > 0.93)
                    else {
                        continue;
                    };
                    let local = rot.transform_vector3(normal).as_vec3().to_array();
                    let albedo = planet_surface(&planet, local).albedo;
                    let cos = normal.dot(to_sun);
                    let p = image[(y * W + x) as usize];
                    for k in 0..3 {
                        got[k] += f64::from(p[k]);
                        want[k] += f64::from(albedo[k]) * cos;
                    }
                    n += 1.0;
                }
            }
            assert!(n > 100.0, "{kind:?}: only {n} pixels");
            for k in 0..3 {
                let (g, w) = ((got[k] / n) as f32, (want[k] / n) as f32);
                assert!(near(g, w, 0.10), "{kind:?} channel {k}: {g} vs {w}");
            }
        }
    }
}

#[test]
fn city_lights_glow_on_the_night_side_only() {
    let Some(gpu) = device() else { return };
    let camera = front_camera(6.0);
    // A seed with cities on the visible side (the surface is a pure function of the seed).
    let visible = |planet: &PlanetParams| -> (f64, f64) {
        let mut sum = 0.0;
        let mut n = 0.0;
        for y in 0..H {
            for x in 0..W {
                let d = pixel_dir(&camera, W, H, x, y);
                if let Some(normal) = unit_sphere_normal(camera.eye, d).filter(|n| n.z > 0.5) {
                    sum += f64::from(planet_surface(planet, normal.as_vec3().to_array()).city);
                    n += 1.0;
                }
            }
        }
        (sum, n)
    };
    let planet = (1..80)
        .map(|seed| PlanetParams {
            clouds: 0.0,
            city_lights: 1.0,
            atmosphere: 0.0,
            ..PlanetParams::new(PlanetKind::Terrestrial, seed)
        })
        .find(|p| {
            let (sum, n) = visible(p);
            sum / n > 0.05
        })
        .expect("a planet with cities");
    // Sun behind the planet: the visible side is dark, only the cities shine.
    let night = render(
        &gpu,
        &planet_scene(planet, DMat4::IDENTITY, DVec3::Z),
        &camera,
        &options(W, H, 16),
    );
    let (mut got, mut want, mut n) = ([0.0f64; 3], [0.0f64; 3], 0.0);
    for y in 0..H {
        for x in 0..W {
            let d = pixel_dir(&camera, W, H, x, y);
            let Some(normal) = unit_sphere_normal(camera.eye, d).filter(|n| n.z > 0.5) else {
                continue;
            };
            let city = f64::from(planet_surface(&planet, normal.as_vec3().to_array()).city);
            let p = night[(y * W + x) as usize];
            for (k, glow) in [1.0, 0.72, 0.38].into_iter().enumerate() {
                got[k] += f64::from(p[k]);
                want[k] += 2.0 * glow * city;
            }
            n += 1.0;
        }
    }
    assert!(
        want[0] / n > 0.05,
        "the visible side should have some cities"
    );
    for k in 0..3 {
        let (g, w) = ((got[k] / n) as f32, (want[k] / n) as f32);
        assert!(near(g, w, 0.04), "channel {k}: {g} vs {w}");
    }
    // Sun in front: daylight hides the lights (the image is the plain diffuse one).
    let day = render(
        &gpu,
        &planet_scene(planet, DMat4::IDENTITY, DVec3::NEG_Z),
        &camera,
        &options(W, H, 16),
    );
    let lit = mean(&day, W, 28, 28, 36, 36);
    let dark = mean(&night, W, 28, 28, 36, 36);
    assert!(lit[0] > 2.0 * dark[0], "{lit:?} vs {dark:?}");
}

fn ringed(opacity: f32) -> PlanetParams {
    PlanetParams {
        ring: opacity,
        ring_inner: 1.5,
        ring_outer: 2.5,
        ..PlanetParams::new(PlanetKind::Gas, 4)
    }
}

#[test]
fn a_ring_shows_its_density_and_colour() {
    let Some(gpu) = device() else { return };
    // Seen from above under a sun overhead: a ring pixel is the ring's colour with probability
    // equal to its opacity, and the sky (black) otherwise.
    let planet = ringed(1.0);
    let camera = top_camera(9.0, 40.0);
    let scene = planet_scene(planet, DMat4::IDENTITY, DVec3::NEG_Y);
    let image = render(&gpu, &scene, &camera, &options(W, H, 96));
    let (mut got, mut want, mut n) = ([0.0f64; 3], [0.0f64; 3], 0.0);
    for y in 0..H {
        for x in 0..W {
            let d = pixel_dir(&camera, W, H, x, y);
            let t = -camera.eye.y / d.y;
            let r = (camera.eye + d * t).length() as f32;
            if !(1.6..2.4).contains(&r) {
                continue;
            }
            let (a, c) = (ring_density(&planet, r), ring_color_at(&planet, r));
            let p = image[(y * W + x) as usize];
            for k in 0..3 {
                got[k] += f64::from(p[k]);
                want[k] += f64::from(a * c[k]);
            }
            n += 1.0;
        }
    }
    assert!(n > 300.0);
    for k in 0..3 {
        let (g, w) = ((got[k] / n) as f32, (want[k] / n) as f32);
        assert!(near(g, w, 0.07), "channel {k}: {g} vs {w}");
    }
    dump("p7.1d-ring", &image, W);
}

#[test]
fn rings_and_planets_cast_shadows_on_the_floor() {
    let Some(gpu) = device() else { return };
    // A floor 3 below a ringed planet, the sun straight down: the planet's disc is in shadow, the
    // ring's annulus lets (1 - opacity) of the light through. The camera stays below the ring's
    // plane's annulus: only rays that pass the ring and the planet well clear are compared.
    let planet = ringed(1.0);
    let (w, h) = (96, 96);
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 6.0, 14.0),
        DVec3::new(0.0, -3.0, 0.0),
        DVec3::Y,
        40f64.to_radians(),
    );
    let mut scene = planet_scene(planet, DMat4::IDENTITY, DVec3::NEG_Y);
    scene.objects = vec![PtObject::new(
        plane(80.0),
        DMat4::from_translation(DVec3::new(0.0, -3.0, 0.0)),
        1,
    )];
    scene.materials = vec![matte([1.0; 3])];
    let opts = RenderOptions {
        bounces: 0,
        ..options(w, h, 128)
    };
    let image = render(&gpu, &scene, &camera, &opts);
    let mut groups = [(0.0f64, 0.0f64, 0.0f64); 3]; // (got, want, count) for planet / ring / open
    for y in 0..h {
        for x in 0..w {
            let d = pixel_dir(&camera, w, h, x, y);
            if d.y >= -1e-3 {
                continue;
            }
            // Closest approach of the ray to the planet: the ring's outer edge is at 2.5.
            let closest = (camera.eye - d * camera.eye.dot(d)).length();
            let t = (-3.0 - camera.eye.y) / d.y;
            let at = camera.eye + d * t;
            let rho = (at.x * at.x + at.z * at.z).sqrt();
            if closest < 2.8 || rho > 20.0 {
                continue;
            }
            let (group, want) = if rho < 0.9 {
                (0, 0.0)
            } else if (1.6..2.4).contains(&rho) {
                (1, 1.0 - f64::from(ring_density(&planet, rho as f32)))
            } else if rho > 2.7 {
                (2, 1.0)
            } else {
                continue;
            };
            let g = &mut groups[group];
            g.0 += f64::from(image[(y * w + x) as usize][1]);
            g.1 += want;
            g.2 += 1.0;
        }
    }
    for (name, (got, want, n)) in ["planet", "ring", "open floor"].iter().zip(groups) {
        assert!(n >= 10.0, "{name}: only {n} pixels");
        let (got, want) = ((got / n) as f32, (want / n) as f32);
        // The floor is a white Lambert surface lit head-on by a sun of radiance 1: 1 in the open.
        assert!((got - want).abs() < 0.05, "{name}: {got} vs {want}");
    }
}

/// A white floor at y = 0 and a camera above it looking down.
fn floor_scene() -> (PtScene, PtCamera) {
    let scene = PtScene {
        objects: vec![PtObject::new(plane(200.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.5; 3])],
        ..PtScene::default()
    };
    (scene, top_camera(4.0, 20.0))
}

#[test]
fn a_star_lights_the_floor_like_its_solid_angle() {
    let Some(gpu) = device() else { return };
    // Irradiance below a small star: pi * L * (r / d)^2, with the limb darkening averaged over
    // the disc (1 - 0.65 / 3). A matte floor of albedo 0.5 shows albedo * that / pi.
    let (mut scene, camera) = floor_scene();
    let star = star_at(DVec3::new(0.0, 10.0, 0.0), 1.0, 1.0, 5800.0);
    scene.stars = vec![star];
    let image = render(&gpu, &scene, &camera, &options(W, H, 256));
    let m = mean(&image, W, 28, 28, 36, 36);
    let level = star
        .star
        .color()
        .map(|c| c * STAR_REFERENCE_DISTANCE.powi(2));
    for k in 0..3 {
        let expected = 0.5 * level[k] * 0.01 * (1.0 - 0.65 / 3.0);
        assert!(
            near(m[k], expected, 0.06),
            "channel {k}: {m:?} vs {expected}"
        );
    }
}

#[test]
fn a_big_star_is_weighed_between_lamp_sampling_and_bounces() {
    let Some(gpu) = device() else { return };
    // A star of radius 3 centred 5 above the floor covers a good part of the sky, so the cosine
    // bounces find it often and the two strategies must share the work. Irradiance on the axis,
    // integrated over the star's visible cap with its limb darkening:
    //   E = int L(mu) cos(theta) mu / |v|^2 dA,  dA = 2 pi r^2 sin(psi) dpsi.
    let (r, d) = (3.0f64, 5.0f64);
    let mut e = 0.0;
    let steps = 20_000;
    let psi_max = (r / d).acos();
    for i in 0..steps {
        let psi = (f64::from(i) + 0.5) / f64::from(steps) * psi_max;
        let (sin, cos) = psi.sin_cos();
        // `psi` is measured from the star's lowest point, the one facing the floor point.
        let v = DVec3::new(r * sin, d - r * cos, 0.0);
        let len = v.length();
        let mu = (-(DVec3::new(sin, -cos, 0.0)).dot(v) / len).max(0.0);
        let limb = 1.0 - 0.65 * (1.0 - mu);
        e += limb * (v.y / len) * mu / (len * len)
            * 2.0
            * std::f64::consts::PI
            * r
            * r
            * sin
            * (psi_max / f64::from(steps));
    }
    let (mut scene, _) = floor_scene();
    let star = star_at(DVec3::new(0.0, d, 0.0), r, 1.0, 5800.0);
    scene.stars = vec![star];
    let camera = top_camera(1.5, 20.0);
    let image = render(&gpu, &scene, &camera, &options(W, H, 512));
    let m = mean(&image, W, 30, 30, 34, 34);
    let level = star
        .star
        .color()
        .map(|c| f64::from(c * STAR_REFERENCE_DISTANCE.powi(2)));
    for k in 0..3 {
        // Floor radiance = albedo / pi * E, with E per unit of the star's centre radiance.
        let expected = (0.5 / std::f64::consts::PI * e * level[k]) as f32;
        assert!(
            near(m[k], expected, 0.04),
            "channel {k}: {m:?} vs {expected}"
        );
    }
}

#[test]
fn a_planet_eclipses_a_star() {
    let Some(gpu) = device() else { return };
    let (mut scene, camera) = floor_scene();
    scene.stars = vec![star_at(DVec3::new(0.0, 10.0, 0.0), 1.0, 1.0, 5800.0)];
    let open = mean(
        &render(&gpu, &scene, &camera, &options(W, H, 64)),
        W,
        28,
        28,
        36,
        36,
    );
    scene.planets = vec![PtPlanet {
        planet: PlanetParams::new(PlanetKind::Moon, 2),
        world: DMat4::from_translation(DVec3::new(0.0, 6.0, 0.0))
            * DMat4::from_scale(DVec3::splat(2.0)),
        id: 0,
    }];
    let hidden = mean(
        &render(&gpu, &scene, &camera, &options(W, H, 64)),
        W,
        28,
        28,
        36,
        36,
    );
    assert!(open[0] > 0.2, "{open:?}");
    assert!(hidden[0] < 0.03 * open[0], "{hidden:?} vs {open:?}");
}

#[test]
fn geometry_in_front_of_a_star_hides_it() {
    let Some(gpu) = device() else { return };
    let scene = PtScene {
        stars: vec![star_at(DVec3::ZERO, 1.0, 1.0, 5800.0)],
        objects: vec![PtObject::new(
            sphere(0.25),
            DMat4::from_translation(DVec3::new(0.0, 0.0, 3.0)),
            1,
        )],
        materials: vec![matte([0.5; 3])],
        ..PtScene::default()
    };
    let camera = front_camera(6.0);
    let image = render(&gpu, &scene, &camera, &options(W, H, 8));
    // The ball covers 10 pixels around the centre, the star 20: centre hidden, disc edge lit.
    let centre = image[(H / 2 * W + W / 2) as usize][0];
    let edge = image[(H / 2 * W + W / 2 + 14) as usize][0];
    assert!(centre < 5.0, "{centre}");
    assert!(edge > 15.0, "{edge}");
}

/// The picture of the docs: `SPACE3D_PT_DUMP=dir cargo test -p space3d-pathtracer --test bodies
/// demo_bodies -- --ignored` writes `p7.1d-bodies.png` (the folder must exist).
#[test]
#[ignore = "writes an image"]
fn demo_bodies() {
    let Some(gpu) = device() else { return };
    let tilt = DMat4::from_quat(DQuat::from_euler(glam::EulerRot::XYZ, 0.35, 0.0, -0.25));
    let ringed_giant = PlanetParams {
        ring: 0.9,
        ring_inner: 1.4,
        ring_outer: 2.4,
        ..PlanetParams::new(PlanetKind::Gas, 8)
    };
    let scene = PtScene {
        planets: vec![
            PtPlanet {
                planet: ringed_giant,
                world: DMat4::from_translation(DVec3::new(3.0, 0.0, -3.0))
                    * tilt
                    * DMat4::from_scale(DVec3::splat(2.2)),
                id: 0,
            },
            PtPlanet {
                planet: PlanetParams::new(PlanetKind::Terrestrial, 21),
                world: DMat4::from_translation(DVec3::new(-3.2, -0.6, 3.0))
                    * DMat4::from_scale(DVec3::splat(1.0)),
                id: 0,
            },
            PtPlanet {
                planet: PlanetParams::new(PlanetKind::Moon, 3),
                world: DMat4::from_translation(DVec3::new(0.2, 1.4, 5.0))
                    * DMat4::from_scale(DVec3::splat(0.35)),
                id: 0,
            },
        ],
        stars: vec![star_at(DVec3::new(-10.0, 2.5, 1.0), 1.3, 0.5, 5200.0)],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(2.0, 2.5, 14.0),
        DVec3::new(0.5, 0.0, 0.0),
        DVec3::Y,
        38f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(960, 540, 192));
    dump("p7.1d-bodies", &image, 960);
}
