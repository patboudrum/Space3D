//! Instances and the two-level hierarchy: the same picture as the flattened scene, a fraction of
//! the triangles.

mod common;

use std::sync::Arc;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::{FlatMesh, primitives};
use space3d_pathtracer::{PathTracer, PtCamera, PtMaterial, PtObject, PtScene, Render};
use space3d_spacekit::LightKind;

const W: u32 = 64;
const H: u32 = 48;

fn cube() -> Arc<FlatMesh> {
    flat(primitives::cube(1.0))
}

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

/// The same scene with every object on its own copy of its mesh: nothing is instanced.
fn flattened(scene: &PtScene) -> PtScene {
    let mut out = scene.clone();
    for o in &mut out.objects {
        o.mesh = Arc::new((*o.mesh).clone());
    }
    out
}

fn begin(
    gpu: &(wgpu::Device, wgpu::Queue),
    scene: &PtScene,
    camera: &PtCamera,
    samples: u32,
) -> Render {
    PathTracer::new(&gpu.0, &gpu.1)
        .begin(scene, camera, &options(W, H, samples))
        .expect("begin")
}

fn finish(mut job: Render) -> Vec<[f32; 4]> {
    job.finish();
    job.read_linear().expect("read")
}

/// Mean absolute difference per channel over the image.
fn difference(a: &[[f32; 4]], b: &[[f32; 4]]) -> f32 {
    let sum: f32 = a
        .iter()
        .zip(b)
        .map(|(p, q)| (0..3).map(|k| (p[k] - q[k]).abs()).sum::<f32>())
        .sum();
    sum / (3.0 * a.len() as f32)
}

/// A lit floor and boxes of one mesh turned, stretched, mirrored and lifted: they shade and
/// cast shadows on each other and on the floor.
fn boxes_scene() -> PtScene {
    let mesh = cube();
    let place = |x: f64, z: f64, scale: DVec3, turn: f64| {
        DMat4::from_scale_rotation_translation(
            scale,
            DQuat::from_rotation_y(turn),
            DVec3::new(x, scale.y.abs() * 0.5, z),
        )
    };
    let mut objects = vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)];
    for (x, z, scale, turn) in [
        (-2.5, -1.0, DVec3::new(1.0, 2.0, 1.0), 0.3),
        (0.0, 0.5, DVec3::new(2.0, 1.0, 0.7), 1.1),
        (2.5, -0.5, DVec3::new(-1.2, 1.5, 1.2), -0.6), // mirrored
        (-1.0, 2.5, DVec3::new(0.8, 0.8, 2.5), 2.0),
        (3.0, 2.8, DVec3::new(1.0, 3.0, 1.0), 0.0),
    ] {
        objects.push(PtObject::new(mesh.clone(), place(x, z, scale, turn), 2));
    }
    PtScene {
        objects,
        materials: vec![matte([0.7; 3]), matte([0.8, 0.5, 0.3])],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.5, -1.0, -0.3),
            |l| l.intensity = 3.0,
        )],
        sky: [0.2, 0.25, 0.3],
        ..PtScene::default()
    }
}

fn oblique_camera() -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, 9.0, 11.0),
        DVec3::new(0.0, 0.5, 0.0),
        DVec3::Y,
        40f64.to_radians(),
    )
}

#[test]
fn instanced_boxes_look_like_the_flattened_scene() {
    let Some(gpu) = device() else { return };
    let scene = boxes_scene();
    let camera = oblique_camera();
    let instanced = begin(&gpu, &scene, &camera, 128);
    let reference = begin(&gpu, &flattened(&scene), &camera, 128);
    // Five boxes share their 12 triangles; the flattened scene stores 5 x 12 and the floor.
    assert_eq!(instanced.stored_triangle_count(), 12 + 2);
    assert_eq!(reference.stored_triangle_count(), 5 * 12 + 2);
    assert_eq!(instanced.triangle_count(), reference.triangle_count());
    assert_eq!(instanced.instance_count(), 5 + 1);
    let (a, b) = (finish(instanced), finish(reference));
    dump("p7.1e-boxes", &a, W);
    // Same seed, same paths: the pictures agree to rounding (a stray pixel at an edge at most).
    let d = difference(&a, &b);
    assert!(d < 0.004, "mean difference {d}");
    // The scene is not trivially empty: lit floor, lit boxes, shadows.
    let (lit, shadow) = (mean(&a, W, 2, 40, 10, 46), mean(&a, W, 25, 22, 31, 26));
    assert!(lit[0] > 0.3, "{lit:?}");
    assert!(a.iter().any(|p| p[0] < lit[0] * 0.5) && shadow[0] < lit[0] + 1.0);
}

#[test]
fn instances_land_where_their_matrices_put_them() {
    let Some(gpu) = device() else { return };
    // A 7 x 7 grid of unit cubes seen from above under a sun straight down: each cube's top
    // is white-lit, the floor between them black. The cube at grid (i, j) has height 1 + i / 2
    // (non-uniform scale) so a wrong instance or matrix lands on the wrong pixel.
    let mesh = cube();
    let mut objects = vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)];
    let n = 7;
    for i in 0..n {
        for j in 0..n {
            let h = 1.0 + f64::from(i) * 0.5;
            let m = DMat4::from_scale_rotation_translation(
                DVec3::new(0.8, h, 0.8),
                DQuat::IDENTITY,
                DVec3::new(f64::from(i) * 2.0 - 6.0, h * 0.5, f64::from(j) * 2.0 - 6.0),
            );
            objects.push(PtObject::new(mesh.clone(), m, 2));
        }
    }
    let scene = PtScene {
        objects,
        materials: vec![matte([0.0; 3]), matte([1.0; 3])],
        lights: vec![light(LightKind::Sun, DVec3::ZERO, DVec3::NEG_Y, |l| {
            l.intensity = 1.0
        })],
        ..PtScene::default()
    };
    // Almost orthographic (200 up, 9 degrees) so that the tall cubes hide no floor point.
    let camera = top_camera(200.0, 9.15);
    let (w, h) = (160u32, 120u32);
    let job = PathTracer::new(&gpu.0, &gpu.1)
        .begin(&scene, &camera, &options(w, h, 16))
        .expect("begin");
    assert_eq!(job.stored_triangle_count(), 12 + 2);
    assert_eq!(job.triangle_count(), 49 * 12 + 2);
    let image = finish(job);
    dump("p7.1e-grid", &image, w);
    // Pixel of the world point (x, y, z) (camera 200 above, top-down: x right, z down).
    let tan = (9.15f64 / 2.0).to_radians().tan();
    let pixel = |x: f64, z: f64, y: f64| {
        let scale = 1.0 / ((200.0 - y) * tan);
        let aspect = f64::from(w) / f64::from(h);
        (
            ((x * scale / aspect + 1.0) * 0.5 * f64::from(w)) as u32,
            ((z * scale + 1.0) * 0.5 * f64::from(h)) as u32,
        )
    };
    let at = |x: f64, z: f64, y: f64| {
        let (px, py) = pixel(x, z, y);
        image[(py * w + px) as usize][0]
    };
    for i in 0..n {
        for j in 0..n {
            let h = 1.0 + f64::from(i) * 0.5;
            let (cx, cz) = (f64::from(i) * 2.0 - 6.0, f64::from(j) * 2.0 - 6.0);
            let top = at(cx, cz, h);
            let gap = at(cx + 1.0, cz + 1.0, 0.0);
            assert!(top > 0.5, "cube ({i},{j}) top {top}");
            assert!(gap < 0.15, "gap beside ({i},{j}): {gap}");
        }
    }
}

#[test]
fn glowing_instances_light_the_floor_as_their_scaled_areas_say() {
    let Some(gpu) = device() else { return };
    // Four glowing quads high above a matte floor (albedo 0.5): two instances of one mesh with
    // radiance 20, two of another with radiance 5, each stretched and turned differently. The
    // floor under them shows albedo / pi * sum(L A cos cos / d^2), each quad's area A being its
    // scaled area. This exercises the emitter list (an entry per instance, world areas, one
    // rank list per mesh) and the MIS tags that find an entry from a hit.
    let (bright, dim) = (plane(1.0), plane(1.0));
    let quads = [
        (
            &bright,
            2,
            20.0,
            DVec3::new(0.0, 6.0, 0.0),
            DVec3::new(1.0, 1.0, 0.5),
            0.0,
        ),
        (
            &bright,
            2,
            20.0,
            DVec3::new(3.0, 6.0, -3.0),
            DVec3::new(1.5, 1.0, 1.0),
            0.8,
        ),
        (
            &dim,
            3,
            5.0,
            DVec3::new(-3.0, 5.0, 2.0),
            DVec3::new(1.5, 1.0, 1.5),
            0.3,
        ),
        (
            &dim,
            3,
            5.0,
            DVec3::new(1.0, 5.0, -4.0),
            DVec3::new(2.0, 1.0, 1.0),
            -0.5,
        ),
    ];
    let mut objects = vec![PtObject::new(plane(60.0), DMat4::IDENTITY, 1)];
    for (mesh, material, _, at, scale, turn) in &quads {
        let m = DMat4::from_scale_rotation_translation(*scale, DQuat::from_rotation_y(*turn), *at);
        objects.push(PtObject::new((*mesh).clone(), m, *material));
    }
    let scene = PtScene {
        objects,
        materials: vec![matte([0.5; 3]), glow(20.0), glow(5.0)],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(4.0, 1.5, 0.0),
        DVec3::ZERO,
        DVec3::Y,
        30f64.to_radians(),
    );
    let job = begin(&gpu, &scene, &camera, 768);
    assert_eq!(job.stored_triangle_count(), 2 + 2 + 2);
    let image = finish(job);
    let m = mean(&image, W, 30, 22, 34, 26);
    // The floor point at the image centre is the origin (the middle 4 x 4 pixels cover ~ 0.1).
    let expected: f64 = quads
        .iter()
        .map(|(_, _, l, at, scale, _)| {
            let d2 = at.length_squared();
            let cos = at.y / d2.sqrt();
            l * scale.x * scale.z * cos * cos / d2
        })
        .sum::<f64>()
        * 0.5
        / std::f64::consts::PI;
    for c in m {
        assert!(
            (f64::from(c) - expected).abs() < 0.06 * expected,
            "{m:?} vs {expected}"
        );
    }
    let flat_m = mean(
        &finish(begin(&gpu, &flattened(&scene), &camera, 768)),
        W,
        30,
        22,
        34,
        26,
    );
    for k in 0..3 {
        assert!(
            (m[k] - flat_m[k]).abs() < 0.03 * flat_m[k],
            "{m:?} vs flattened {flat_m:?}"
        );
    }
}

#[test]
fn a_glowing_enclosure_of_instances_is_a_white_furnace() {
    let Some(gpu) = device() else { return };
    // The six walls of a glowing box are instances of scaled quads: four side walls of one mesh
    // (radiance 1), floor and ceiling of another (radiance 3, so an emitter entry's probability
    // per area differs between the two meshes). A white ball inside must light up exactly as
    // in the same box built from plain triangles; with uniform walls it shows their radiance.
    let sides = plane(1.0);
    let caps = plane(1.0);
    let size = 30.0;
    let build = |cap_glow: f32| {
        let mut objects = vec![PtObject::new(sphere(1.0), DMat4::IDENTITY, 1)];
        for (axis, sign) in [
            (0, 1.0),
            (0, -1.0),
            (1, 1.0),
            (1, -1.0),
            (2, 1.0),
            (2, -1.0),
        ] {
            let (rot, shift) = match axis {
                0 => (
                    DQuat::from_rotation_z(-std::f64::consts::FRAC_PI_2 * sign),
                    DVec3::X * sign,
                ),
                1 => (
                    DQuat::from_rotation_z(if sign > 0.0 {
                        std::f64::consts::PI
                    } else {
                        0.0
                    }),
                    DVec3::Y * sign,
                ),
                _ => (
                    DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2 * sign),
                    DVec3::Z * sign,
                ),
            };
            let m =
                DMat4::from_scale_rotation_translation(DVec3::splat(size), rot, shift * size * 0.5);
            let (mesh, material) = if axis == 1 { (&caps, 3) } else { (&sides, 2) };
            objects.push(PtObject::new(mesh.clone(), m, material));
        }
        PtScene {
            objects,
            materials: vec![matte([1.0; 3]), glow(1.0), glow(cap_glow)],
            ..PtScene::default()
        }
    };
    let camera = top_camera(4.0, 30.0);
    let box_of = |image: &[[f32; 4]]| mean(image, W, 28, 20, 36, 28);
    // Uniform walls: a furnace.
    let uniform = build(1.0);
    let job = begin(&gpu, &uniform, &camera, 256);
    assert_eq!(
        job.stored_triangle_count(),
        2 + 2 + sphere(1.0).indices.len() / 3
    );
    for c in box_of(&finish(job)) {
        assert!((0.96..=1.03).contains(&c), "furnace {c}");
    }
    // Different walls: the same as the box of plain triangles, and brighter than the furnace.
    let mixed = build(3.0);
    let (a, b) = (
        box_of(&finish(begin(&gpu, &mixed, &camera, 512))),
        box_of(&finish(begin(&gpu, &flattened(&mixed), &camera, 512))),
    );
    for k in 0..3 {
        assert!(
            a[k] > 1.5 && (a[k] - b[k]).abs() < 0.02 * b[k],
            "{a:?} vs flattened {b:?}"
        );
    }
}

#[test]
fn a_thousand_instances_cost_one_mesh() {
    let Some(gpu) = device() else { return };
    let mesh = cube();
    let mut objects = vec![PtObject::new(plane(400.0), DMat4::IDENTITY, 1)];
    for i in 0..40 {
        for j in 0..25 {
            let m = DMat4::from_translation(DVec3::new(
                f64::from(i) * 3.0 - 60.0,
                0.5,
                f64::from(j) * 3.0 - 36.0,
            ));
            objects.push(PtObject::new(mesh.clone(), m, 2));
        }
    }
    let scene = PtScene {
        objects,
        materials: vec![matte([0.5; 3]), matte([0.9; 3])],
        lights: vec![light(
            LightKind::Sun,
            DVec3::ZERO,
            DVec3::new(-0.4, -1.0, -0.2),
            |l| l.intensity = 2.0,
        )],
        ..PtScene::default()
    };
    let camera = PtCamera::look_at(
        DVec3::new(0.0, 30.0, 45.0),
        DVec3::ZERO,
        DVec3::Y,
        50f64.to_radians(),
    );
    let job = begin(&gpu, &scene, &camera, 8);
    assert_eq!(job.instance_count(), 1000 + 1);
    assert_eq!(job.stored_triangle_count(), 12 + 2);
    assert_eq!(job.triangle_count(), 12_000 + 2);
    let image = finish(job);
    dump("p7.1e-city", &image, W);
    assert!(image.iter().all(|p| p[0].is_finite()) && mean(&image, W, 0, 0, W, H)[0] > 0.1);
}
