//! An asteroid belt of 200 000 rocks through instancing and level of detail (P4.5): drawn in one
//! frame, every level used, the frame-time benchmark and the documentation capture.

mod common;

use std::sync::Arc;
use std::time::Instant;

use common::*;
use glam::{DVec3, Quat, Vec3};
use space3d_gen::{ASTEROIDS_ID, ParamValue, Recipe, asteroid_model};
use space3d_render::{Camera, Instance, InstanceBatch, ViewportRenderer};

/// Pixel thresholds for a 720-pixel-high view, as the application sets them.
const LEVELS: [f32; 3] = [0.04 * 720.0, 0.012 * 720.0, 0.004 * 720.0];

/// A belt of `count` rocks: its radius and the meshes and batches to draw it.
fn belt(
    count: i64,
    renderer: &mut ViewportRenderer,
    material: u32,
) -> (f64, Arc<Vec<InstanceBatch>>) {
    let mut recipe = Recipe::new(ASTEROIDS_ID, 42).unwrap();
    recipe.params.set("count", ParamValue::Int(count));
    let model = asteroid_model(&recipe).unwrap();
    let mut batches = Vec::new();
    for (v, variant) in model.variants.iter().enumerate() {
        let mut levels = Vec::new();
        for (l, mesh) in variant.levels.iter().enumerate() {
            let key = 1_000 + (v * 3 + l) as u64;
            renderer.upload_mesh(key, &mesh.flat_mesh());
            let mut level = level(key, LEVELS[l]);
            level.material = material;
            levels.push(level);
        }
        let instances: Vec<Instance> = model
            .placements
            .iter()
            .filter(|p| p.variant as usize == v)
            .map(|p| {
                let [x, y, z, w] = p.rotation;
                instance(
                    DVec3::from(p.position),
                    Quat::from_xyzw(x, y, z, w),
                    Vec3::from(p.scale),
                )
            })
            .collect();
        batches.push(InstanceBatch {
            box_pixels: 1.0,
            ..batch(levels, instances)
        });
    }
    (model.params.radius, Arc::new(batches))
}

#[test]
fn a_belt_of_200k_rocks_draws_in_one_frame() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = ViewportRenderer::new(&device, &queue);
    renderer.resize([W, H]);
    let (radius, batches) = belt(200_000, &mut renderer, 0);
    // From above the belt, close enough for the nearest rocks to show their full shape.
    let camera = Camera {
        target: DVec3::new(radius * 0.8, 0.0, 0.0),
        distance: radius * 0.12,
        pitch: 0.5,
        ..Camera::default()
    };
    let mut stats = renderer.render_instanced(&camera, &[], &batches);
    let started = Instant::now();
    const FRAMES: u32 = 3;
    for _ in 0..FRAMES {
        stats = renderer.render_instanced(&camera, &[], &batches);
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let ms = started.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES);
    eprintln!("{stats:?}\nframe: {ms:.1} ms (CPU culling + submit + GPU wait)");

    assert_eq!(stats.total, 200_000);
    assert!(stats.drawn() > 1_000, "much of the belt is in view");
    assert!(
        stats.per_level.iter().sum::<usize>() == stats.drawn(),
        "{stats:?}"
    );
    assert!(
        stats.per_level[0] > 0 && stats.per_level.iter().skip(1).any(|&n| n > 0),
        "levels mix: {:?}",
        stats.per_level
    );
    // LOD keeps the geometry bounded: far fewer triangles than every rock in full detail.
    assert!(
        stats.triangles < 30_000_000,
        "{} triangles",
        stats.triangles
    );
    let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));
    let lit = (0..W * H)
        .filter(|&i| luma(pixel(&img, i % W, i / W)) > 60)
        .count();
    assert!(lit > 300, "rocks cover part of the view ({lit} lit pixels)");
}

#[test]
fn a_belt_seen_from_far_away_is_cheap_and_still_drawn() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = ViewportRenderer::new(&device, &queue);
    renderer.resize([W, H]);
    let (radius, batches) = belt(20_000, &mut renderer, 0);
    let mut at = |distance: f64| {
        let camera = Camera {
            target: DVec3::new(radius * 0.8, 0.0, 0.0),
            distance,
            pitch: 0.6,
            ..Camera::default()
        };
        renderer.render_instanced(&camera, &[], &batches)
    };
    let near = at(radius * 0.1);
    let far = at(radius * 4.0);
    assert!(near.triangles > far.triangles, "{near:?} vs {far:?}");
    assert_eq!(
        far.per_level[0], 0,
        "nothing is close enough for full detail"
    );
    assert!(
        far.drawn() > 0,
        "the far belt is still drawn, as small rocks or boxes"
    );
}

/// Frame time of the 200k belt from several distances: `cargo test -p space3d-render --test
/// asteroids -- --ignored --nocapture` (add `SPACE3D_TEST_GPU=hardware` for the real GPU).
#[test]
#[ignore = "benchmark"]
fn belt_frame_times() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = ViewportRenderer::new(&device, &queue);
    renderer.resize([W, H]);
    let (radius, batches) = belt(200_000, &mut renderer, 0);
    for factor in [0.05, 0.12, 0.3, 0.7, 1.5, 3.0] {
        let camera = Camera {
            target: DVec3::new(radius * 0.8, 0.0, 0.0),
            distance: radius * factor,
            pitch: 0.4,
            ..Camera::default()
        };
        renderer.render_instanced(&camera, &[], &batches);
        let started = Instant::now();
        let mut stats = Default::default();
        for _ in 0..10 {
            stats = renderer.render_instanced(&camera, &[], &batches);
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let ms = started.elapsed().as_secs_f64() * 100.0;
        eprintln!(
            "x{factor}: {ms:.1} ms/frame, drawn {} (levels {:?}), culled {}, tiny {}, {} tris",
            stats.drawn(),
            stats.per_level,
            stats.culled,
            stats.too_small,
            stats.triangles
        );
    }
}

/// Writes a 1280x720 picture of the belt to `$SPACE3D_ASTEROIDS_PNG` (documentation capture).
#[test]
#[ignore = "writes a file"]
fn belt_screenshot() {
    let Some(path) = std::env::var_os("SPACE3D_ASTEROIDS_PNG") else {
        return;
    };
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = ViewportRenderer::new(&device, &queue);
    let (w, h) = (1280u32, 720u32);
    renderer.resize([w, h]);
    renderer.set_materials(&[space3d_render::MaterialParams {
        base_color: [0.38, 0.34, 0.30],
        metallic: 0.0,
        roughness: 0.9,
        emission: [0.0; 3],
        emission_strength: 0.0,
        checker: false,
        uv_scale: 1.0,
        ..space3d_render::MaterialParams::DEFAULT
    }]);
    let (radius, batches) = belt(200_000, &mut renderer, 1);
    let camera = Camera {
        target: DVec3::new(radius * 0.75, 0.0, 0.0),
        distance: radius * 0.1,
        pitch: 0.22,
        yaw: 0.4,
        ..Camera::default()
    };
    let stats = renderer.render_instanced(&camera, &[], &batches);
    eprintln!("{stats:?}");
    let pixels = read_rgba_sized(
        &device,
        &queue,
        renderer.color_texture().expect("target"),
        w,
        h,
    );
    let file = std::fs::File::create(path).expect("create png");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .expect("write png");
}
