//! Profiling counters and the culling of plain objects (P9.5).

mod common;

use common::*;
use glam::DMat4;
use space3d_render::{Camera, DrawObject};

fn cube_world(world: DMat4) -> DrawObject {
    DrawObject::new(CUBE, world)
}

#[test]
fn objects_behind_or_far_to_the_side_are_culled_and_the_image_does_not_change() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let seen = cube_at(1.0, false, None);
    let reference = shot(&device, &queue, &mut renderer, std::slice::from_ref(&seen));
    let alone = renderer.frame_stats().clone();
    assert_eq!((alone.objects_drawn, alone.objects_culled), (1, 0));

    let camera = Camera::default();
    let (right, _, forward) = camera.basis_f64();
    let eye = camera.eye();
    let objects = [
        seen,
        cube_world(DMat4::from_translation(eye - forward * 30.0)),
        cube_world(DMat4::from_translation(
            eye + forward * 30.0 + right * 5000.0,
        )),
    ];
    let img = shot(&device, &queue, &mut renderer, &objects);
    let stats = renderer.frame_stats();
    assert_eq!((stats.objects_drawn, stats.objects_culled), (1, 2));
    assert_eq!(
        changed_pixels(&reference, &img),
        0,
        "culling changed the picture"
    );
    // One cube of 12 triangles; sky + cube + grid.
    assert_eq!(stats.triangles, alone.triangles);
    assert_eq!(stats.draw_calls, alone.draw_calls);
}

#[test]
fn a_selected_object_is_never_culled_and_a_speck_is() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let camera = Camera::default();
    let (_, _, forward) = camera.basis_f64();
    let far = camera.eye() + forward * 1.0e6;
    let speck = cube_world(DMat4::from_translation(far));
    let selected = DrawObject {
        selected: true,
        ..cube_world(DMat4::from_translation(far))
    };
    renderer.render(&camera, &[speck]);
    assert_eq!(renderer.frame_stats().objects_culled, 1);
    renderer.render(&camera, &[selected]);
    assert_eq!(renderer.frame_stats().objects_culled, 0);
}

#[test]
fn the_stats_count_triangles_calls_and_memory() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.render(&Camera::default(), &[cube_at(1.0, false, None)]);
    let s = renderer.frame_stats();
    assert_eq!(s.triangles, 12);
    assert!(
        s.draw_calls >= 2,
        "sky and the cube at least: {}",
        s.draw_calls
    );
    assert!(s.total_ms >= s.prepare_ms && s.total_ms > 0.0);
    // The cube and the planet sphere are uploaded, each with its proxy box.
    assert!(s.mesh_bytes > 1000, "{}", s.mesh_bytes);
    assert!(s.buffer_bytes >= 1 << 16, "{}", s.buffer_bytes);
}

#[test]
fn the_frame_buffers_give_memory_back_after_a_big_scene_is_gone() {
    use glam::{DVec3, Quat, Vec3};
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let camera = Camera {
        distance: 60.0,
        ..Camera::default()
    };
    // 40 000 cubes around the target: far more than the 64 KiB the buffer starts with.
    let instances = (0..40_000)
        .map(|i| {
            let (x, z) = ((i % 200) as f64 * 0.3, (i / 200) as f64 * 0.3);
            instance(
                DVec3::new(x - 30.0, 0.0, z - 30.0),
                Quat::IDENTITY,
                Vec3::splat(0.1),
            )
        })
        .collect();
    let city = batch(vec![level(CUBE, 0.0)], instances);
    renderer.render_instanced(&camera, &[], std::slice::from_ref(&city));
    let big = renderer.frame_stats().buffer_bytes;
    assert!(big > 1 << 19, "the city should need a big buffer: {big}");
    // The scene is gone: nothing shrinks at once...
    renderer.render(&camera, &[]);
    assert_eq!(renderer.frame_stats().buffer_bytes, big);
    // ...but it does once the buffer has stayed oversized for a few seconds.
    std::thread::sleep(std::time::Duration::from_millis(5300));
    renderer.render(&camera, &[]);
    renderer.render(&camera, &[]);
    let small = renderer.frame_stats().buffer_bytes;
    assert!(small < big / 4, "{small} of {big} bytes kept");
    // And a new city is drawn again.
    let stats = renderer.render_instanced(&camera, &[], std::slice::from_ref(&city));
    assert!(stats.drawn() > 10_000, "{}", stats.drawn());
}

#[test]
fn the_render_targets_are_counted() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.render(&Camera::default(), &[cube_at(1.0, false, None)]);
    // Colour and scene (4 bytes a pixel each) plus a 32-bit depth.
    let expected = u64::from(W) * u64::from(H) * 12;
    assert_eq!(renderer.frame_stats().target_bytes, expected);
}

#[test]
fn gpu_times_appear_when_the_device_can_time_and_never_otherwise() {
    let Some((device, queue)) = device() else {
        return;
    };
    let can_time = device.features().contains(
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
    );
    let mut renderer = renderer_with_cube(&device, &queue);
    let objects = [cube_at(1.0, false, None)];
    let mut times = None;
    for _ in 0..20 {
        // Reading the picture back waits for the GPU, so the timestamps have landed.
        shot(&device, &queue, &mut renderer, &objects);
        times = renderer.frame_stats().gpu.or(times);
    }
    renderer.render(&Camera::default(), &objects);
    if !can_time {
        eprintln!("no timestamp queries on this adapter; checking the absence only");
        assert_eq!(times, None);
        return;
    }
    let times = times.expect("a timestamp-capable device reports times");
    // Real work took some time, and no more than a second on any machine.
    assert!(
        times.total_ms() > 0.0 && times.total_ms() < 1000.0,
        "{times:?}"
    );
    assert!(times.scene_ms > 0.0, "the main pass drew a cube: {times:?}");
}
