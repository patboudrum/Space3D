//! Many small light sources: the light tree against closed forms, and how much noise it saves.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_pathtracer::{PtMaterial, PtObject, PtScene};

const W: u32 = 48;
const H: u32 = 36;
const ALBEDO: f32 = 0.5;
const GLOW: f32 = 20.0;

/// Black surface that only emits `strength` (radiance, both sides).
fn glow(strength: f32) -> PtMaterial {
    PtMaterial {
        base_color: [0.0; 3],
        metallic: 0.0,
        roughness: 1.0,
        specular: 0.0,
        emission: [strength; 3],
        ..PtMaterial::DEFAULT
    }
}

/// Pseudo-random numbers in `-0.5..0.5` (a fixed sequence).
fn sequence() -> impl FnMut() -> f64 {
    let mut s = 99u32;
    move || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(s >> 8) / f64::from(1u32 << 24) - 0.5
    }
}

/// A source: where it is and how it is turned (its normal is the rotated `+Y`).
type Source = (DVec3, DQuat);

fn upright(c: [f64; 3]) -> Source {
    (DVec3::from_array(c), DQuat::IDENTITY)
}

/// Floor radiance at the origin under square sources of side `size`, each cut into
/// `cuts x cuts` cells: `albedo / pi * sum(L dA cos cos / d^2)` (two-sided sources).
fn closed_form(sources: &[Source], size: f64, cuts: u32) -> f32 {
    let mut e = 0.0;
    for &(c, q) in sources.iter().filter(|s| s.0.y > 0.0) {
        let cell = (size / f64::from(cuts)).powi(2);
        for i in 0..cuts {
            for j in 0..cuts {
                let local = |k: u32| size * ((f64::from(k) + 0.5) / f64::from(cuts) - 0.5);
                let at = c + q * DVec3::new(local(i), 0.0, local(j));
                let d2 = at.length_squared();
                let cos_s = (q * DVec3::Y).dot(at).abs() / d2.sqrt();
                e += f64::from(GLOW) * cell * cos_s * (at.y / d2.sqrt()) / d2;
            }
        }
    }
    (f64::from(ALBEDO) / std::f64::consts::PI * e) as f32
}

fn lit_floor(sources: &[Source], size: f64) -> PtScene {
    let quad = plane(size);
    let mut objects = vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)];
    objects.extend(
        sources
            .iter()
            .map(|&(c, q)| PtObject::new(quad.clone(), DMat4::from_rotation_translation(q, c), 2)),
    );
    PtScene {
        objects,
        materials: vec![matte([ALBEDO; 3]), glow(GLOW)],
        ..PtScene::default()
    }
}

/// 256 small sources 3 above the floor, each turned every which way, and as many 3 below it
/// (hidden by the floor).
fn field() -> Vec<Source> {
    let mut rnd = sequence();
    let mut cells = Vec::new();
    for k in 0..256 {
        let (i, j) = (f64::from(k / 16), f64::from(k % 16));
        let c = (i - 7.5 + 0.6 * rnd(), j - 7.5 + 0.6 * rnd());
        let axis = DVec3::new(rnd(), rnd(), rnd()).normalize_or_zero();
        let turn = DQuat::from_axis_angle(axis, 6.0 * rnd().abs());
        cells.push((c, turn));
    }
    let above = cells.iter().map(|&((x, z), q)| (DVec3::new(x, 3.0, z), q));
    let below = cells
        .iter()
        .map(|&((x, z), q)| (DVec3::new(x + 0.3, -3.0, z - 0.2), q));
    above.chain(below).collect()
}

/// 256 small sources scattered in a volume around the point the floor is looked at in (2 to 6
/// above it), each turned every which way: near and far sources share every box of the tree.
fn swarm() -> Vec<Source> {
    let mut rnd = sequence();
    (0..256)
        .map(|_| {
            let c = DVec3::new(16.0 * rnd(), 2.2 + 3.8 * (rnd() + 0.5), 16.0 * rnd());
            let axis = DVec3::new(rnd(), rnd(), rnd()).normalize_or_zero();
            (c, DQuat::from_axis_angle(axis, 6.0 * rnd().abs()))
        })
        .collect()
}

/// Relative standard deviation of the central pixels, and their mean.
fn spread(image: &[[f32; 4]]) -> (f32, f32) {
    let mut v = Vec::new();
    for y in 12..24 {
        for x in 16..32 {
            v.push(image[(y * W + x) as usize][1]);
        }
    }
    let m = v.iter().sum::<f32>() / v.len() as f32;
    let var = v.iter().map(|a| (a - m).powi(2)).sum::<f32>() / v.len() as f32;
    (var.sqrt() / m, m)
}

#[test]
fn hundreds_of_small_sources_light_the_floor_like_their_sum() {
    let Some(gpu) = device() else { return };
    let sources = field();
    let image = render(
        &gpu,
        &lit_floor(&sources, 0.3),
        &top_camera(2.0, 40.0),
        &options(W, H, 256),
    );
    let (_, mean) = spread(&image);
    let expected = closed_form(&sources, 0.3, 3);
    assert!(
        (mean - expected).abs() <= 0.05 * expected,
        "{mean} vs {expected}"
    );
}

#[test]
fn big_sources_found_by_bounces_are_weighed_like_the_ones_sampled() {
    let Some(gpu) = device() else { return };
    // Six 2 x 2 sources 1.2 above a matte floor: a cosine bounce finds them often, so the
    // weight of each strategy depends on the probability the tree gave the triangle it found.
    let centres: Vec<Source> = (0..6)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::PI / 3.0;
            upright([2.5 * a.cos(), 1.2, 2.5 * a.sin()])
        })
        .collect();
    let image = render(
        &gpu,
        &lit_floor(&centres, 2.0),
        &top_camera(4.0, 20.0),
        &options(W, H, 512),
    );
    let (_, mean) = spread(&image);
    let expected = closed_form(&centres, 2.0, 24);
    assert!(
        (mean - expected).abs() <= 0.04 * expected,
        "{mean} vs {expected}"
    );
}

#[test]
fn the_tree_spends_its_rays_on_the_sources_that_matter() {
    let Some(gpu) = device() else { return };
    let sources = field();
    let image = render(
        &gpu,
        &lit_floor(&sources, 0.3),
        &top_camera(2.0, 40.0),
        &options(W, H, 16),
    );
    let (noise, _) = spread(&image);
    eprintln!("relative noise at 16 samples: {noise:.4}");
    assert!(noise < 0.25, "{noise}");
}

#[test]
fn a_swarm_around_the_point_is_unbiased_and_not_too_noisy() {
    let Some(gpu) = device() else { return };
    let sources = swarm();
    let scene = lit_floor(&sources, 0.3);
    let image = render(&gpu, &scene, &top_camera(2.0, 40.0), &options(W, H, 256));
    let (_, mean) = spread(&image);
    let expected = closed_form(&sources, 0.3, 3);
    assert!(
        (mean - expected).abs() <= 0.05 * expected,
        "{mean} vs {expected}"
    );
    let image = render(&gpu, &scene, &top_camera(2.0, 40.0), &options(W, H, 16));
    let (noise, _) = spread(&image);
    eprintln!("swarm, relative noise at 16 samples: {noise:.4}");
    assert!(noise < 0.18, "{noise}");
}
