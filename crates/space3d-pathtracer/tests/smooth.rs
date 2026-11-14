//! Smooth shading normals: a coarse sphere shades as a sphere (terminator included), a cube
//! keeps its edges, and instanced / mirrored / stretched copies shade like the same objects
//! placed one by one.

mod common;

use std::sync::Arc;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::{FlatMesh, primitives};
use space3d_pathtracer::{DEFAULT_SMOOTH_ANGLE, PtCamera, PtObject, PtScene};
use space3d_spacekit::LightKind;

const W: u32 = 64;
const H: u32 = 48;
const ALBEDO: f32 = 0.8;
const RADIANCE: f32 = 2.0;

/// Matte objects under one sun in a black sky.
fn scene(objects: Vec<PtObject>, towards_sun: DVec3, smooth_angle: f32) -> PtScene {
    PtScene {
        objects,
        materials: vec![matte([ALBEDO; 3])],
        lights: vec![light(LightKind::Sun, DVec3::ZERO, -towards_sun, |l| {
            l.intensity = RADIANCE;
            l.size = 0.5;
        })],
        smooth_angle,
        ..PtScene::default()
    }
}

/// The unit direction of the pixel `(x, y)` of the image of `camera`.
fn pixel_ray(camera: &PtCamera, x: u32, y: u32) -> DVec3 {
    let half = (camera.fov_y * 0.5).tan();
    let ndc_x = (f64::from(x) + 0.5) / f64::from(W) * 2.0 - 1.0;
    let ndc_y = 1.0 - (f64::from(y) + 0.5) / f64::from(H) * 2.0;
    let aspect = f64::from(W) / f64::from(H);
    (camera.forward + camera.right * (ndc_x * half * aspect) + camera.up * (ndc_y * half))
        .normalize()
}

/// Where the ray from `eye` first meets the unit sphere at the origin, if it does.
fn hit_unit_sphere(eye: DVec3, dir: DVec3) -> Option<DVec3> {
    let b = eye.dot(dir);
    let disc = b * b - (eye.length_squared() - 1.0);
    (disc > 0.0).then(|| eye + dir * (-b - disc.sqrt()))
}

/// Errors, in units of the brightest possible pixel, between the render of a coarse sphere and
/// Lambert's law on the true sphere, over the pixels well inside the silhouette: (mean, worst).
fn sphere_error(smooth_angle: f32) -> Option<(f32, f32)> {
    let gpu = device()?;
    let sun = DVec3::new(0.5, 0.8, 0.3).normalize();
    let ball = flat(primitives::uv_sphere(1.0, 16, 8));
    let scene = scene(
        vec![PtObject::new(ball, DMat4::IDENTITY, 1)],
        sun,
        smooth_angle,
    );
    let camera = top_camera(40.0, 3.0);
    let image = render(&gpu, &scene, &camera, &options(W, H, 16));
    dump(&format!("smooth_sphere_{smooth_angle}"), &image, W);
    let (mut sum, mut worst, mut count) = (0.0f32, 0.0f32, 0u32);
    for y in 0..H {
        for x in 0..W {
            let ray = pixel_ray(&camera, x, y);
            let Some(p) = hit_unit_sphere(camera.eye, ray) else {
                continue;
            };
            // Away from the silhouette and from the terminator, where the coarse polygon is
            // not the true sphere (silhouette) and facets shadow each other (terminator).
            if p.y < 0.5 || p.dot(sun) < 0.3 {
                continue;
            }
            let expected = (ALBEDO * RADIANCE) as f64 * p.dot(sun).max(0.0);
            let got = image[(y * W + x) as usize][1];
            let error = (got - expected as f32).abs() / (ALBEDO * RADIANCE);
            sum += error;
            worst = worst.max(error);
            count += 1;
        }
    }
    assert!(count > 500, "only {count} pixels on the ball");
    Some((sum / count as f32, worst))
}

#[test]
fn a_coarse_sphere_shades_like_lambert_on_a_sphere() {
    let (Some((mean, worst)), Some((flat_mean, flat_worst))) =
        (sphere_error(DEFAULT_SMOOTH_ANGLE), sphere_error(0.0))
    else {
        return;
    };
    eprintln!("smooth: mean {mean} worst {worst}; flat: mean {flat_mean} worst {flat_worst}");
    // 22.5 degrees between rings and meridians: the facets' own normals are up to 11 degrees
    // off. What is left of the smooth error is the polygon sitting inside the true sphere.
    assert!(mean < 0.02 && worst < 0.06, "smooth: {mean} / {worst}");
    assert!(
        flat_mean > 2.0 * mean,
        "flat shading should show its facets: {flat_mean}"
    );
}

/// What a ball shows of its terminator.
struct Terminator {
    /// The first lit column of each row (`None` for an unlit row).
    edges: Vec<Option<u32>>,
    /// How many pixels of each row are lit.
    widths: Vec<u32>,
    /// The brightest pixel well on the night side of the true sphere (`n.l < -0.25`).
    night: f32,
}

/// A ball of `rings` x `2 * rings` facets under `sun`, seen from above; `mirrored` turns the ball
/// (and the sun) inside out along x, which must not change what is seen but a flip of the image.
fn terminator(sun: DVec3, rings: u32, mirrored: bool) -> Option<Terminator> {
    let gpu = device()?;
    let flip = if mirrored { -1.0 } else { 1.0 };
    let sun = DVec3::new(sun.x * flip, sun.y, sun.z);
    let ball = flat(primitives::uv_sphere(1.0, 2 * rings, rings));
    let matrix = DMat4::from_scale(DVec3::new(flip, 1.0, 1.0));
    let scene = scene(
        vec![PtObject::new(ball, matrix, 1)],
        sun,
        DEFAULT_SMOOTH_ANGLE,
    );
    let camera = top_camera(40.0, 3.0);
    let image = render(&gpu, &scene, &camera, &options(W, H, 64));
    dump(&format!("smooth_terminator_{rings}_{mirrored}"), &image, W);
    let mut found = Terminator {
        edges: Vec::new(),
        widths: Vec::new(),
        night: 0.0,
    };
    for y in 0..H {
        let level = |x: u32| image[(y * W + x) as usize][1] / (ALBEDO * RADIANCE);
        found.edges.push((0..W).find(|&x| level(x) > 0.003));
        found
            .widths
            .push((0..W).filter(|&x| level(x) > 0.003).count() as u32);
        for x in 0..W {
            let ray = pixel_ray(&camera, x, y);
            if let Some(p) = hit_unit_sphere(camera.eye, ray)
                && p.y > 0.15
                && p.dot(sun) < -0.25
            {
                found.night = found.night.max(level(x));
            }
        }
    }
    Some(found)
}

/// The sun low over the side of the ball: the terminator runs over its seen cap.
fn low_sun() -> DVec3 {
    DVec3::new(0.95, 0.2, 0.2).normalize()
}

#[test]
fn the_shadow_terminator_of_a_coarse_sphere_is_not_faceted() {
    let sun = low_sun();
    let (Some(coarse), Some(fine)) = (terminator(sun, 8, false), terminator(sun, 48, false)) else {
        return;
    };
    // Where the coarse ball's terminator is, against the fine ball's, in pixels: facets that
    // shadow each other cut it into steps. (Facets of 22 degrees: the cut-off by the facet's
    // own plane gives 0.73, the shadow rays starting on the facet 0.56, raised 0.38.)
    let both: Vec<f32> = coarse
        .edges
        .iter()
        .zip(&fine.edges)
        .filter_map(|(a, b)| Some((*a)?.abs_diff((*b)?) as f32))
        .collect();
    assert!(
        both.len() > 20,
        "only {} rows have a terminator",
        both.len()
    );
    let error = both.iter().sum::<f32>() / both.len() as f32;
    eprintln!(
        "terminator: {error} px off the fine ball's, night side {}",
        coarse.night
    );
    assert!(error < 0.47, "terminator {error} px off");
    assert!(
        coarse.night < 0.01,
        "light leaks to the night side: {}",
        coarse.night
    );
}

#[test]
fn a_mirrored_ball_has_the_same_terminator() {
    let sun = low_sun();
    let (Some(plain), Some(mirror)) = (terminator(sun, 8, false), terminator(sun, 8, true)) else {
        return;
    };
    // The corner normals of a mirrored mesh wind the other way round: the shadow rays still
    // start raised out of the ball, not into it.
    let rows = plain.widths.len() as f32;
    let error = plain
        .widths
        .iter()
        .zip(&mirror.widths)
        .map(|(a, b)| a.abs_diff(*b) as f32)
        .sum::<f32>()
        / rows;
    eprintln!("mirror: {error} px per row, night side {}", mirror.night);
    assert!(
        error < 0.1,
        "the mirrored terminator differs by {error} px per row"
    );
    assert!(mirror.night < 0.01, "light leaks: {}", mirror.night);
}

#[test]
fn a_cube_keeps_flat_faces_and_hard_edges() {
    let Some(gpu) = device() else { return };
    let sun = DVec3::new(0.3, 0.9, 0.2).normalize();
    let cube = flat(primitives::cube(1.0));
    let scene = scene(
        vec![PtObject::new(cube, DMat4::IDENTITY, 1)],
        sun,
        DEFAULT_SMOOTH_ANGLE,
    );
    let camera = top_camera(40.0, 3.0);
    let image = render(&gpu, &scene, &camera, &options(W, H, 16));
    // The top face, edge to edge, is one brightness: Lambert on its normal (+Y).
    let expected = ALBEDO * RADIANCE * sun.y as f32;
    let (mut worst, mut count) = (0.0f32, 0u32);
    for y in 0..H {
        for x in 0..W {
            let ray = pixel_ray(&camera, x, y);
            let p = camera.eye + ray * ((camera.eye.y - 0.5) / -ray.y);
            if p.x.abs() < 0.46 && p.z.abs() < 0.46 {
                worst = worst.max((image[(y * W + x) as usize][1] - expected).abs() / expected);
                count += 1;
            }
        }
    }
    assert!(count > 300, "{count} pixels on the top face");
    assert!(
        worst < 0.03,
        "top face off by {worst} (expected {expected})"
    );
}

/// A coarse ball on two objects sharing one mesh, stretched, turned and mirrored differently.
fn pair(mesh: &Arc<FlatMesh>, shared: bool) -> Vec<PtObject> {
    let copy = || {
        if shared {
            mesh.clone()
        } else {
            Arc::new((**mesh).clone())
        }
    };
    let place = |x: f64, scale: DVec3, turn: f64| {
        DMat4::from_scale_rotation_translation(
            scale,
            DQuat::from_rotation_z(turn),
            DVec3::new(x, 0.0, 0.0),
        )
    };
    vec![
        PtObject::new(copy(), place(-1.6, DVec3::new(1.4, 0.7, 0.9), 0.5), 1),
        PtObject::new(copy(), place(1.6, DVec3::new(-0.8, 1.2, 0.8), -0.4), 1),
    ]
}

#[test]
fn instances_shade_like_objects_placed_one_by_one() {
    let Some(gpu) = device() else { return };
    let sun = DVec3::new(0.4, 0.7, 0.5).normalize();
    let ball = flat(primitives::uv_sphere(1.0, 12, 6));
    let camera = top_camera(9.0, 40.0);
    let mut renders = Vec::new();
    for shared in [true, false] {
        let s = scene(pair(&ball, shared), sun, DEFAULT_SMOOTH_ANGLE);
        renders.push(render(&gpu, &s, &camera, &options(W, H, 16)));
    }
    dump("smooth_instances", &renders[0], W);
    let difference: f32 = renders[0]
        .iter()
        .zip(&renders[1])
        .map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>())
        .sum::<f32>()
        / (3.0 * (W * H) as f32);
    let brightness: f32 = renders[1].iter().map(|p| p[1]).sum::<f32>() / (W * H) as f32;
    assert!(brightness > 0.04, "the balls are not lit: {brightness}");
    assert!(
        difference < 0.004,
        "instanced and flattened differ by {difference}"
    );
    // And smoothing shows: the same instanced scene shaded flat is a different picture.
    let flat_scene = scene(pair(&ball, true), sun, 0.0);
    let faceted = render(&gpu, &flat_scene, &camera, &options(W, H, 16));
    let gap: f32 = faceted
        .iter()
        .zip(&renders[0])
        .map(|(a, b)| (a[1] - b[1]).abs())
        .sum::<f32>()
        / (W * H) as f32;
    assert!(gap > 0.003, "smooth and flat look the same: {gap}");
}
