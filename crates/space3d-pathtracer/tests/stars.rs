//! The stars the camera sees in the sky: the viewport's starfield, checked against a CPU port of
//! its cell layout (`sky.wgsl`), and the fact that they light nothing.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_pathtracer::{PtCamera, PtMaterial, PtObject, PtPlanet, PtScene};
use space3d_spacekit::{LightKind, PlanetKind, PlanetParams, WorldParams};

const SIZE_LAYER_0: f32 = 0.9;
/// Narrow, so a pixel is small next to the sky's cells (a glow is cut where its cell ends,
/// as in the viewport, and that only matters when the footprint is a good part of a cell).
const FOV: f64 = 1.0;

/// A star as `star_layer` of `sky.wgsl` places it.
struct Star {
    dir: DVec3,
    tint: [f32; 3],
    power: f32,
}

fn hash3(p: [i32; 3]) -> u32 {
    let [x, y, z] = p.map(|v| v as u32);
    let mut h =
        x.wrapping_mul(0x8DA6_B343) ^ y.wrapping_mul(0xD816_3841) ^ z.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16_777_215.0
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The stars of one layer whose cell lies in the given ranges of cell coordinates.
fn layer(world: &WorldParams, scale: f32, salt: i32, lo: [i32; 3], hi: [i32; 3]) -> Vec<Star> {
    let offset = world.seed_offset().map(|v| (v * 1000.0) as i32);
    let mut out = Vec::new();
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                let cell = [x, y, z];
                let key = add(
                    add(cell, offset),
                    [salt * 7919, salt * 104_729, salt * 1_299_709],
                );
                if unit(hash3(key)) > world.star_density * 0.5 {
                    continue;
                }
                let q = [0, 1, 2].map(|k| {
                    let mut d = [0; 3];
                    d[k] = [11, 13, 17][k];
                    cell[k] as f32 + 0.15 + 0.7 * unit(hash3(add(key, d)))
                });
                let len = q.iter().map(|v| v * v).sum::<f32>().sqrt();
                let star = q.map(|v| v / len * scale);
                let inside = star.map(|v| v - v.floor());
                let moved = (0..3).any(|k| star[k].floor() as i32 != cell[k]);
                if moved || inside.iter().any(|v| !(0.12..=0.88).contains(v)) {
                    continue;
                }
                out.push(Star {
                    dir: DVec3::new(f64::from(q[0]), f64::from(q[1]), f64::from(q[2])).normalize(),
                    tint: {
                        let t = unit(hash3(add(key, [21, 4, 2])));
                        let (warm, cold) = ([1.0, 0.75, 0.55], [0.65, 0.8, 1.0]);
                        [0, 1, 2].map(|k| warm[k] + (cold[k] - warm[k]) * t)
                    },
                    power: unit(hash3(add(key, [3, 5, 9]))),
                });
            }
        }
    }
    out
}

/// A world that is only stars.
fn starry(seed: u64, density: f32, brightness: f32) -> WorldParams {
    WorldParams {
        seed,
        star_density: density,
        star_brightness: brightness,
        nebula_amount: 0.0,
        ..WorldParams::default()
    }
}

/// A layer-0 star with nothing else within 1.5 degrees (cells of both layers around +x).
fn lone_star(world: &WorldParams) -> Star {
    let big = layer(world, 70.0, 0, [58, -14, -14], [72, 14, 14]);
    let small = layer(world, 24.0, 1, [18, -6, -6], [26, 6, 6]);
    let far = 1.5f64.to_radians().cos();
    let lone = |s: &Star| {
        big.iter()
            .chain(small.iter())
            .all(|o| std::ptr::eq(o, s) || o.dir.dot(s.dir) < far)
    };
    let index = big
        .iter()
        .position(|s| s.dir.x > 0.99 && lone(s))
        .expect("a lone star");
    big.into_iter().nth(index).expect("star")
}

fn sky_scene(world: WorldParams) -> PtScene {
    PtScene {
        world: Some(world),
        sky: [0.0; 3],
        ..PtScene::default()
    }
}

fn aim(dir: DVec3) -> PtCamera {
    PtCamera::look_at(DVec3::ZERO, dir, DVec3::Y, FOV.to_radians())
}

/// Sum of the pixels within a third of the image height of its centre (the lone star's glow,
/// and only it).
fn flux(image: &[[f32; 4]], w: u32, h: u32) -> [f64; 3] {
    let half = i64::from(h / 3);
    let mut sum = [0.0f64; 3];
    for y in 0..i64::from(h) {
        for x in 0..i64::from(w) {
            if (x - i64::from(w) / 2).abs() <= half && (y - i64::from(h) / 2).abs() <= half {
                let p = image[(y * i64::from(w) + x) as usize];
                (0..3).for_each(|k| sum[k] += f64::from(p[k]));
            }
        }
    }
    sum
}

#[test]
fn a_star_has_the_flux_of_the_viewports_glow() {
    let Some(gpu) = device() else { return };
    let world = starry(1, 0.35, 1.0);
    let star = lone_star(&world);
    let camera = aim(star.dir);
    let power = f64::from(star.power);
    let peak = (0.15 + 4.0 * power * power * power) * f64::from(world.star_brightness);
    // exp(-(r / R)^2) integrates to pi R^2, and R is `size` times the viewport's pixel
    // footprint (two pixels): 2 * 0.9 pixels.
    let r = 2.0 * f64::from(SIZE_LAYER_0);
    let image = render(&gpu, &sky_scene(world), &camera, &options(48, 36, 64));
    let sum = flux(&image, 48, 36);
    for k in 0..3 {
        let expected = peak * f64::from(star.tint[k]) * std::f64::consts::PI * r * r;
        assert!(
            (sum[k] - expected).abs() < 0.05 * expected,
            "channel {k}: {sum:?} vs {expected} (tint {:?})",
            star.tint
        );
    }
    // And it sits at the centre of the image.
    let at = |x: u32, y: u32| image[(y * 48 + x) as usize][1];
    assert!(at(24, 18) > 4.0 * at(24 + 8, 18).max(at(24, 18 + 8)));
}

#[test]
fn the_glow_keeps_its_size_in_pixels_at_any_resolution() {
    let Some(gpu) = device() else { return };
    let world = starry(1, 0.35, 1.0);
    let star = lone_star(&world);
    let camera = aim(star.dir);
    let scene = sky_scene(world);
    let small = flux(&render(&gpu, &scene, &camera, &options(48, 36, 64)), 48, 36);
    let large = flux(&render(&gpu, &scene, &camera, &options(96, 72, 32)), 96, 72);
    // Like the viewport's: a star is about two pixels wide whatever the zoom, so its flux in
    // pixel values does not change with the resolution.
    for k in 0..3 {
        let ratio = large[k] / small[k];
        assert!((ratio - 1.0).abs() < 0.04, "channel {k}: {ratio}");
    }
}

#[test]
fn brightness_scales_the_glow_and_zero_removes_the_stars() {
    let Some(gpu) = device() else { return };
    let base = starry(1, 0.35, 1.0);
    let camera = aim(lone_star(&base).dir);
    let one = flux(
        &render(&gpu, &sky_scene(base), &camera, &options(48, 36, 32)),
        48,
        36,
    );
    let twice = flux(
        &render(
            &gpu,
            &sky_scene(starry(1, 0.35, 2.0)),
            &camera,
            &options(48, 36, 32),
        ),
        48,
        36,
    );
    for k in 0..3 {
        assert!((twice[k] / one[k] - 2.0).abs() < 0.02, "{one:?} {twice:?}");
    }
    for world in [starry(1, 0.0, 1.0), starry(1, 0.35, 0.0)] {
        let dark = render(&gpu, &sky_scene(world), &camera, &options(48, 36, 4));
        assert!(
            dark.iter().all(|p| p[..3] == [0.0; 3]),
            "no stars, no light"
        );
    }
}

#[test]
fn another_seed_is_another_sky_and_the_same_seed_the_same() {
    let Some(gpu) = device() else { return };
    let world = starry(1, 0.35, 1.0);
    let camera = aim(lone_star(&world).dir);
    let a = render(&gpu, &sky_scene(world), &camera, &options(48, 36, 4));
    let again = render(&gpu, &sky_scene(world), &camera, &options(48, 36, 4));
    assert_eq!(a, again);
    let other = render(
        &gpu,
        &sky_scene(world.reroll()),
        &camera,
        &options(48, 36, 4),
    );
    let (a, b) = (flux(&a, 48, 36), flux(&other, 48, 36));
    assert!(
        a[1] > 0.0 && (a[1] - b[1]).abs() > 0.1 * a[1],
        "{a:?} {b:?}"
    );
}

#[test]
fn stars_light_nothing() {
    let Some(gpu) = device() else { return };
    // A floor under a sky that is only the brightest, densest stars: it stays black.
    let scene = PtScene {
        objects: vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)],
        materials: vec![matte([0.8; 3])],
        ..sky_scene(starry(1, 1.0, 4.0))
    };
    let camera = top_camera(3.0, 60.0);
    let image = render(&gpu, &scene, &camera, &options(32, 24, 16));
    assert!(image.iter().all(|p| p[..3] == [0.0; 3]));
}

#[test]
fn a_planet_hides_the_stars_behind_it() {
    let Some(gpu) = device() else { return };
    let world = starry(1, 0.35, 1.0);
    let dir = lone_star(&world).dir;
    let camera = aim(dir);
    let scene = PtScene {
        objects: vec![PtObject::new(
            sphere(1.0),
            DMat4::from_translation(dir * 10.0),
            1,
        )],
        materials: vec![matte([0.0; 3])],
        ..sky_scene(world)
    };
    let covered = render(&gpu, &scene, &camera, &options(48, 36, 4));
    // A black ball a few degrees wide covers the whole field: nothing is left.
    assert!(covered.iter().all(|p| p[..3] == [0.0; 3]));
}

/// A mirror (a plane turned to face the camera, 3 away) that shows the sky in the direction
/// `star` to a camera looking along -Z.
fn mirror_scene(world: WorldParams, star: DVec3, roughness: f32) -> PtScene {
    let look = DVec3::NEG_Z;
    let normal = (star - look).normalize();
    let turn = DMat4::from_rotation_translation(
        glam::DQuat::from_rotation_arc(DVec3::Y, normal),
        look * 3.0,
    );
    PtScene {
        objects: vec![PtObject::new(plane(20.0), turn, 1)],
        materials: vec![PtMaterial {
            base_color: [1.0; 3],
            metallic: 1.0,
            roughness,
            ..PtMaterial::DEFAULT
        }],
        ..sky_scene(world)
    }
}

#[test]
fn a_mirror_shows_the_stars_it_reflects() {
    let Some(gpu) = device() else { return };
    let world = starry(1, 0.35, 1.0);
    let star = lone_star(&world);
    let camera = PtCamera::look_at(DVec3::ZERO, DVec3::NEG_Z, DVec3::Y, FOV.to_radians());
    let scene = mirror_scene(world, star.dir, 0.0);
    let image = render(&gpu, &scene, &camera, &options(48, 36, 64));
    // The whole picture: even a mirror-smooth metal (roughness 0.05, alpha 0.0025) blurs the
    // star by a fraction of a degree, and the GGX tails are long.
    let mut sum = [0.0f64; 3];
    for p in &image {
        (0..3).for_each(|k| sum[k] += f64::from(p[k]));
    }
    // The star's flux seen directly (as in `a_star_has_the_flux_of_the_viewports_glow`) and
    // the share of it that a lobe of alpha 0.0025 leaves inside a +-0.5 degree picture
    // (GGX: t^2 / (a^2 + t^2) with t the half-vector angle, about 0.75).
    let power = f64::from(star.power);
    let peak = (0.15 + 4.0 * power * power * power) * f64::from(world.star_brightness);
    let r = 2.0 * f64::from(SIZE_LAYER_0);
    for k in 0..3 {
        let direct = peak * f64::from(star.tint[k]) * std::f64::consts::PI * r * r;
        let share = sum[k] / direct;
        assert!((0.65..1.02).contains(&share), "channel {k}: {share}");
        // Same colour as the star itself.
        let ratio = (sum[k] / sum[1]) / (f64::from(star.tint[k]) / f64::from(star.tint[1]));
        assert!((ratio - 1.0).abs() < 0.03, "channel {k}: {ratio}");
    }
    // A rough mirror blurs the sky so much that it shows no star (they are not sampled).
    let rough = mirror_scene(world, star.dir, 1.0);
    let image = render(&gpu, &rough, &camera, &options(48, 36, 16));
    assert!(image.iter().all(|p| p[..3] == [0.0; 3]));
}

#[test]
fn stars_in_a_reflection_are_dimmed_by_what_is_in_the_way() {
    let Some(gpu) = device() else { return };
    let world = starry(1, 0.35, 1.0);
    let star = lone_star(&world);
    let camera = PtCamera::look_at(DVec3::ZERO, DVec3::NEG_Z, DVec3::Y, FOV.to_radians());
    let open = mirror_scene(world, star.dir, 0.0);
    let mut scene = open.clone();
    // A black ball on the way of the reflected ray.
    scene.objects.push(PtObject::new(
        sphere(1.0),
        DMat4::from_translation(DVec3::NEG_Z * 3.0 + star.dir * 6.0),
        2,
    ));
    scene.materials.push(matte([0.0; 3]));
    let total = |scene: &PtScene| -> f64 {
        render(&gpu, scene, &camera, &options(48, 36, 16))
            .iter()
            .map(|p| f64::from(p[1]))
            .sum()
    };
    // Only the far tail of the lobe gets past the ball (a few degrees wide): other stars.
    let (seen, hidden) = (total(&open), total(&scene));
    assert!(seen > 0.0 && hidden < 0.02 * seen, "{seen} {hidden}");
}

#[test]
#[ignore = "writes a picture; run by hand with SPACE3D_PT_DUMP=dir"]
fn demo_stars() {
    let Some(gpu) = device() else { return };
    let world = WorldParams {
        star_density: 0.7,
        ..WorldParams::default()
    };
    let planet = PlanetParams {
        atmosphere: 0.8,
        ..PlanetParams::new(PlanetKind::Terrestrial, 5)
    };
    let scene = PtScene {
        world: Some(world),
        sky: [0.004; 3],
        planets: vec![PtPlanet {
            planet,
            world: DMat4::from_translation(DVec3::new(2.2, -0.6, 0.0))
                * DMat4::from_scale(DVec3::splat(2.0)),
            id: 0,
        }],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.6, -0.2, -1.0),
            |l| l.intensity = 1.0,
        )],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 0.0, 9.0),
        DVec3::new(0.8, 0.2, 0.0),
        DVec3::Y,
        50f64.to_radians(),
    );
    let image = render(&gpu, &scene, &camera, &options(960, 540, 128));
    dump("p7.1d-stars", &image, 960);
}
