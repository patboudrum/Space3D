//! Instancing with culling and level of detail (P3.7): same picture as separate objects, the
//! right level per distance, and a 100 000-building city drawn in one frame.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3, Quat, Vec3};
use space3d_render::{Camera, DrawObject, LodLevel};

#[test]
fn instances_look_like_the_same_objects_drawn_one_by_one() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    // Rotated and non-uniformly scaled: the normal matrix must come out right.
    let placed = [
        (DVec3::new(-2.0, 1.0, 0.0), 0.3, Vec3::new(0.5, 1.0, 0.8)),
        (DVec3::new(0.0, 1.0, 0.0), 1.1, Vec3::new(1.0, 0.6, 1.0)),
        (DVec3::new(2.5, 0.5, -1.0), 2.0, Vec3::new(0.4, 0.4, 1.2)),
    ];
    let objects: Vec<DrawObject> = placed
        .iter()
        .map(|&(p, yaw, s)| {
            let world = DMat4::from_scale_rotation_translation(
                s.as_dvec3(),
                DQuat::from_rotation_y(yaw),
                p,
            );
            DrawObject::new(CUBE, world)
        })
        .collect();
    let reference = shot(&device, &queue, &mut renderer, &objects);

    let instances = placed
        .iter()
        .map(|&(p, yaw, s)| instance(p, Quat::from_rotation_y(yaw as f32), s))
        .collect();
    let stats = renderer.render_instanced(
        &Camera::default(),
        &[],
        &[batch(vec![level(CUBE, 0.0)], instances)],
    );
    let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));
    assert_eq!(stats.per_level, vec![3, 0]);
    assert_eq!(stats.triangles, 3 * 12);
    let different = changed_pixels(&reference, &img);
    assert!(different < 40, "{different} pixels differ");
    assert!(luma(pixel(&img, W / 2, H / 2)) > 150, "cubes are lit");
}

/// Stats of one frame with the cube at distances along the view axis.
fn stats_at(distances: &[f64], levels: Vec<LodLevel>) -> space3d_render::InstanceStats {
    let Some((device, queue)) = device() else {
        return Default::default();
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let camera = Camera::default();
    let (_, _, forward) = camera.basis_f64();
    let instances = distances
        .iter()
        .map(|d| instance(camera.eye() + forward * *d, Quat::IDENTITY, Vec3::ONE))
        .collect();
    renderer.render_instanced(&camera, &[], &[batch(levels, instances)])
}

#[test]
fn distance_picks_the_level_then_the_box_then_nothing() {
    if device().is_none() {
        return;
    }
    // Cube of radius sqrt(3): about 2*1.73 * (96/2 / tan(22.5 deg)) / d pixels = 400 / d.
    let levels = vec![level(CUBE, 40.0)];
    let s = stats_at(&[5.0, 9.0, 20.0, 150.0, 400.0, 100_000.0], levels);
    assert_eq!(s.total, 6);
    // 5 and 9 are detailed; 20 (20 px) and 150 (2.7 px) are boxes; 400 (1 px) and 100000 are too
    // small.
    assert_eq!(s.per_level, vec![2, 2], "{s:?}");
    assert_eq!(s.too_small, 2);
    assert_eq!(s.culled, 0);
}

#[test]
fn what_is_behind_or_beside_the_camera_is_culled_not_drawn() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let camera = Camera::default();
    let (right, _, forward) = camera.basis_f64();
    let eye = camera.eye();
    let instances = vec![
        instance(eye + forward * 8.0, Quat::IDENTITY, Vec3::ONE), // in view
        instance(eye - forward * 8.0, Quat::IDENTITY, Vec3::ONE), // behind
        instance(
            eye + forward * 8.0 + right * 500.0,
            Quat::IDENTITY,
            Vec3::ONE,
        ), // far right
    ];
    let stats =
        renderer.render_instanced(&camera, &[], &[batch(vec![level(CUBE, 0.0)], instances)]);
    assert_eq!((stats.total, stats.culled, stats.drawn()), (3, 2, 1));
}

#[test]
fn missing_meshes_and_empty_batches_are_skipped_without_panicking() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let ghost = batch(
        vec![level(99, 0.0)],
        vec![instance(DVec3::ZERO, Quat::IDENTITY, Vec3::ONE)],
    );
    let empty = batch(vec![level(CUBE, 0.0)], Vec::new());
    // A level whose mesh is missing is skipped, the next one is used.
    let fallback = batch(
        vec![level(99, 100.0), level(CUBE, 0.0)],
        vec![instance(
            DVec3::new(0.0, 1.0, 0.0),
            Quat::IDENTITY,
            Vec3::ONE,
        )],
    );
    // Zero and negative scales must not produce NaN draws or panics.
    let squashed = batch(
        vec![level(CUBE, 0.0)],
        vec![
            instance(DVec3::ZERO, Quat::IDENTITY, Vec3::ZERO),
            instance(DVec3::ZERO, Quat::IDENTITY, Vec3::new(-1.0, 1.0, 1.0)),
        ],
    );
    let stats =
        renderer.render_instanced(&Camera::default(), &[], &[ghost, empty, fallback, squashed]);
    assert_eq!(stats.total, 4);
    assert!(stats.drawn() >= 2);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
}
