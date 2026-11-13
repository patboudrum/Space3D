//! A city of over 100 000 buildings through instancing and level of detail (P3.7): drawn in one
//! frame, every level used, and the frame-time benchmark and documentation capture.

mod common;

use std::sync::Arc;
use std::time::Instant;

use common::*;
use glam::{DVec3, Quat, Vec3};
use space3d_gen::{CityParams, ParamValue, Recipe, city_layout};
use space3d_render::{Camera, Instance, InstanceBatch, ViewportRenderer};

fn building(windows: f64, seed: u64) -> space3d_mesh::FlatMesh {
    let mut recipe = Recipe::new("building", seed).unwrap();
    recipe.params.set("windows", ParamValue::Float(windows));
    recipe.params.set("bands", ParamValue::Float(windows));
    recipe
        .params
        .set("beacons", ParamValue::Bool(windows > 0.0));
    recipe.generate().unwrap().flat_mesh()
}

/// A city of `blocks`² blocks drawn as one batch per prototype (each with three levels).
fn city_scene(
    blocks: u32,
) -> (
    Vec<InstanceBatch>,
    CityParams,
    Vec<(u64, space3d_mesh::FlatMesh)>,
) {
    let params = CityParams {
        blocks,
        ..CityParams::default()
    };
    let placements = city_layout(&params, 42).unwrap();
    let mut meshes = Vec::new();
    let mut batches = Vec::new();
    for variant in 0..params.variants {
        let (full, bare) = (100 + u64::from(variant) * 2, 101 + u64::from(variant) * 2);
        meshes.push((full, building(0.5, u64::from(variant))));
        meshes.push((bare, building(0.0, u64::from(variant))));
        let instances: Vec<Instance> = placements
            .iter()
            .filter(|p| p.variant == variant)
            .map(|p| {
                let [sx, sy, sz] = p.scale.map(|s| s as f32);
                instance(
                    DVec3::new(p.position[0], 0.0, p.position[1]),
                    Quat::from_rotation_y(p.yaw as f32),
                    Vec3::new(sx, sy, sz),
                )
            })
            .collect();
        batches.push(batch(
            vec![level(full, 150.0), level(bare, 25.0)],
            instances,
        ));
    }
    (batches, params, meshes)
}

#[test]
fn a_city_of_over_100k_buildings_draws_in_one_frame() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let (batches, params, meshes) = city_scene(170);
    let mut renderer = ViewportRenderer::new(&device, &queue);
    renderer.resize([W, H]);
    for (key, mesh) in &meshes {
        renderer.upload_mesh(*key, mesh);
    }
    // Looking at the city from above at a distance where levels mix.
    let camera = Camera {
        target: DVec3::ZERO,
        distance: params.extent() * 0.05,
        pitch: 0.35,
        ..Camera::default()
    };
    let batches = Arc::new(batches);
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

    assert!(stats.total > 100_000, "{} buildings", stats.total);
    assert!(stats.drawn() > 5_000, "much of the city is in view");
    assert!(
        stats.per_level.iter().all(|&n| n > 0),
        "every level is used: {:?}",
        stats.per_level
    );
    assert!(stats.per_level.iter().sum::<usize>() == stats.drawn());
    // LOD keeps the geometry bounded: far fewer triangles than drawing every building in full.
    assert!(
        stats.triangles < 40_000_000,
        "{} triangles",
        stats.triangles
    );
    let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));
    let lit = (0..W * H)
        .filter(|&i| luma(pixel(&img, i % W, i / W)) > 60)
        .count();
    assert!(
        lit > 500,
        "the city should cover the view ({lit} lit pixels)"
    );
}

#[test]
fn closer_cameras_use_more_detailed_levels() {
    let Some((device, queue)) = device() else {
        return;
    };
    let (batches, params, meshes) = city_scene(20);
    let mut renderer = ViewportRenderer::new(&device, &queue);
    renderer.resize([W, H]);
    for (key, mesh) in &meshes {
        renderer.upload_mesh(*key, mesh);
    }
    let mut at = |distance: f64| {
        let camera = Camera {
            target: DVec3::ZERO,
            distance,
            pitch: 0.5,
            ..Camera::default()
        };
        renderer.render_instanced(&camera, &[], &batches)
    };
    let near = at(params.extent() * 0.15);
    let far = at(params.extent() * 3.0);
    let full = |s: &space3d_render::InstanceStats| s.per_level.first().copied().unwrap_or(0);
    assert!(full(&near) > 0, "something is close enough for full detail");
    assert_eq!(full(&far), 0, "nothing is that close from far away");
    assert!(
        far.drawn() > 0,
        "the far city is still drawn, as boxes at least"
    );
}

/// Frame time of the 100k city from several distances: `cargo test -p space3d-render --test
/// instances -- --ignored --nocapture` (add `SPACE3D_TEST_GPU=hardware` for the real GPU).
#[test]
#[ignore = "benchmark"]
fn city_frame_times() {
    let Some((device, queue)) = device() else {
        return;
    };
    let (batches, params, meshes) = city_scene(170);
    let mut renderer = ViewportRenderer::new(&device, &queue);
    renderer.resize([W, H]);
    for (key, mesh) in &meshes {
        renderer.upload_mesh(*key, mesh);
    }
    for factor in [0.05, 0.12, 0.3, 0.7, 1.5] {
        let camera = Camera {
            target: DVec3::ZERO,
            distance: params.extent() * factor,
            pitch: 0.35,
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

/// Writes a 1280x720 picture of the city to `$SPACE3D_CITY_PNG` (documentation capture).
#[test]
#[ignore = "writes a file"]
fn city_screenshot() {
    let Some(path) = std::env::var_os("SPACE3D_CITY_PNG") else {
        return;
    };
    let Some((device, queue)) = device() else {
        return;
    };
    let (mut batches, params, meshes) = city_scene(170);
    for b in &mut batches {
        for l in &mut b.levels {
            l.material = 1;
        }
    }
    let mut renderer = ViewportRenderer::new(&device, &queue);
    let (w, h) = (1280u32, 720u32);
    renderer.resize([w, h]);
    renderer.set_materials(&[space3d_render::MaterialParams {
        base_color: [0.42, 0.50, 0.62],
        metallic: 0.3,
        roughness: 0.5,
        emission: [0.0; 3],
        emission_strength: 0.0,
        checker: false,
        uv_scale: 1.0,
        ..space3d_render::MaterialParams::DEFAULT
    }]);
    for (key, mesh) in &meshes {
        renderer.upload_mesh(*key, mesh);
    }
    let camera = Camera {
        target: DVec3::new(0.0, 20.0, 0.0),
        distance: params.extent() * 0.22,
        pitch: 0.32,
        yaw: 0.5,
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
