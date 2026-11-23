//! The reference scene (E9.5d): one fixed, seeded scene drawn from three fixed cameras, so that
//! a change in what the renderer draws (counters, exact) or in what it costs (times, budgeted)
//! shows up in CI.
//!
//! - `reference_scene_counters_are_stable` runs everywhere with `cargo test`: draw calls, triangles,
//!   objects and instances must stay within 2 % of the committed values (an intended change to
//!   culling or level of detail updates the table below, in the commit that makes it).
//! - `reference_scene_timed` is `#[ignore]`d (timings need an optimised build and a quiet machine):
//!   `cargo test --release -p space3d-render --test reference_scene -- --ignored --nocapture`.
//!   It prints a Markdown table, writes it to `$SPACE3D_PERF_REPORT` when set (CI puts it in the
//!   job summary) and fails over the budgets below. `SPACE3D_PERF_BUDGET_SCALE=2` doubles them.

mod common;

use std::time::Instant;

use common::city_scene::city_scene;
use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_gen::Recipe;
use space3d_mesh::FlatMesh;
use space3d_render::{Camera, DrawObject, InstanceBatch, ViewportRenderer};

/// Size of the frames drawn (not read back, so no alignment constraint).
const SIZE: [u32; 2] = [960, 540];
/// City blocks per side (about 12 000 buildings).
const BLOCKS: u32 = 60;
/// Mesh keys of the ships and the rock (the city uses 100 and above).
const SHIP_KEY: u64 = 10;
const ROCK_KEY: u64 = 20;

/// One camera of the scene: a name and its distance from the middle of the city, as a part of
/// the city's width, with its pitch.
struct View {
    name: &'static str,
    distance: f64,
    pitch: f64,
}

const VIEWS: [View; 3] = [
    View {
        name: "overview",
        distance: 1.1,
        pitch: 0.45,
    },
    View {
        name: "district",
        distance: 0.12,
        pitch: 0.3,
    },
    View {
        name: "street",
        distance: 0.03,
        pitch: 0.12,
    },
];

/// What each view must draw (draw calls, triangles, plain objects drawn / culled / reduced,
/// instances drawn / culled / too small). Measured on Linux (llvmpipe and RADV: the counts do not
/// depend on the GPU).
const EXPECTED: [[u64; 8]; 3] = [
    [445, 342_096, 433, 15, 433, 13_503, 196, 0],
    [129, 1_018_140, 114, 334, 109, 4_186, 9_513, 0],
    [111, 878_484, 96, 352, 92, 3_384, 10_315, 0],
];

/// Budgets per view, in milliseconds: the CPU work of the renderer itself (culling and packing,
/// `prepare_ms`, the median of the run: 0.3-0.4 ms measured), and the wall time of one frame
/// including the wait for the GPU (47-90 ms measured on `llvmpipe`). Loose on purpose, about
/// 50x and 30x: a shared CI runner with a software rasteriser is slow and noisy; these catch a
/// change of order of magnitude, the table of the report shows the rest. (`total_ms` is only
/// reported: with a software rasteriser the submit itself does the drawing.)
const CPU_BUDGET_MS: f64 = 20.0;
const WALL_BUDGET_MS: f64 = 2500.0;

fn ship(seed: u64) -> FlatMesh {
    Recipe::new("ship", seed)
        .unwrap()
        .generate()
        .unwrap()
        .flat_mesh()
}

fn rock() -> FlatMesh {
    space3d_mesh::primitives::uv_sphere(1.0, 48, 24)
        .unwrap()
        .flat_mesh()
}

/// A fleet of ships and a belt of rocks floating over the city, from a fixed arrangement: no
/// random numbers, the positions come from integer arithmetic.
fn fleet(extent: f64) -> Vec<DrawObject> {
    let mut objects = Vec::new();
    for i in 0..48u32 {
        let (u, v) = (f64::from(i % 8) / 7.0 - 0.5, f64::from(i / 8) / 5.0 - 0.5);
        let world = DMat4::from_scale_rotation_translation(
            DVec3::splat(6.0 + f64::from(i % 3) * 4.0),
            DQuat::from_rotation_y(f64::from(i) * 0.7),
            DVec3::new(
                u * extent * 0.9,
                40.0 + f64::from(i % 4) * 25.0,
                v * extent * 0.9,
            ),
        );
        objects.push(DrawObject::new(SHIP_KEY, world));
    }
    for i in 0..400u32 {
        let (a, r) = (
            f64::from(i) * 0.61,
            extent * (0.3 + f64::from(i % 17) / 40.0),
        );
        let world = DMat4::from_scale_rotation_translation(
            DVec3::splat(1.5 + f64::from(i % 5)),
            DQuat::IDENTITY,
            DVec3::new(a.cos() * r, 120.0 + f64::from(i % 9) * 8.0, a.sin() * r),
        );
        objects.push(DrawObject::new(ROCK_KEY, world));
    }
    objects
}

struct Scene {
    renderer: ViewportRenderer,
    batches: Vec<InstanceBatch>,
    objects: Vec<DrawObject>,
    extent: f64,
}

fn scene(device: &wgpu::Device, queue: &wgpu::Queue) -> Scene {
    let (batches, params, meshes) = city_scene(BLOCKS);
    let mut renderer = ViewportRenderer::new(device, queue);
    renderer.set_world(&empty_world());
    renderer.resize(SIZE);
    for (key, mesh) in &meshes {
        renderer.upload_mesh(*key, mesh);
    }
    renderer.upload_mesh(SHIP_KEY, &ship(7));
    renderer.upload_mesh(ROCK_KEY, &rock());
    let extent = params.extent();
    Scene {
        renderer,
        batches,
        objects: fleet(extent),
        extent,
    }
}

fn camera(scene: &Scene, view: &View) -> Camera {
    Camera {
        target: DVec3::new(0.0, 20.0, 0.0),
        distance: scene.extent * view.distance,
        pitch: view.pitch,
        yaw: 0.5,
        ..Camera::default()
    }
}

/// What one view drew, in the order of [`EXPECTED`].
fn counters(scene: &mut Scene, view: &View) -> [u64; 8] {
    let camera = camera(scene, view);
    let instances = scene
        .renderer
        .render_instanced(&camera, &scene.objects, &scene.batches);
    let s = scene.renderer.frame_stats();
    [
        u64::from(s.draw_calls),
        s.triangles,
        u64::from(s.objects_drawn),
        u64::from(s.objects_culled),
        u64::from(s.objects_reduced),
        instances.drawn() as u64,
        instances.culled as u64,
        instances.too_small as u64,
    ]
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

#[test]
fn reference_scene_counters_are_stable() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut scene = scene(&device, &queue);
    let measured: Vec<[u64; 8]> = VIEWS.iter().map(|v| counters(&mut scene, v)).collect();
    eprintln!("measured: {measured:?}");
    let names = [
        "draw calls",
        "triangles",
        "objects drawn",
        "objects culled",
        "objects reduced",
        "instances drawn",
        "instances culled",
        "instances too small",
    ];
    for ((view, got), want) in VIEWS.iter().zip(&measured).zip(&EXPECTED) {
        for ((name, &got), &want) in names.iter().zip(got).zip(want) {
            let slack = want / 50 + 1;
            assert!(
                got.abs_diff(want) <= slack,
                "{}: {name} = {got}, expected {want} (±{slack})",
                view.name
            );
        }
    }
}

/// Frame times of the three views. `cargo test --release -p space3d-render --test
/// reference_scene -- --ignored --nocapture`; `SPACE3D_TEST_GPU=hardware` for the real GPU.
#[test]
#[ignore = "benchmark"]
fn reference_scene_timed() {
    const WARMUP: usize = 3;
    const FRAMES: usize = 15;
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let scale: f64 = std::env::var("SPACE3D_PERF_BUDGET_SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0);
    let mut scene = scene(&device, &queue);
    let mut report = String::from(
        "| view | CPU ms (median) | prepare ms | wall ms / frame | GPU ms | triangles | draw calls |\n\
         |---|---|---|---|---|---|---|\n",
    );
    let mut failures = Vec::new();
    for view in &VIEWS {
        let camera = camera(&scene, view);
        let mut cpu = Vec::new();
        let mut prepare = Vec::new();
        for _ in 0..WARMUP {
            scene
                .renderer
                .render_instanced(&camera, &scene.objects, &scene.batches);
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let started = Instant::now();
        for _ in 0..FRAMES {
            scene
                .renderer
                .render_instanced(&camera, &scene.objects, &scene.batches);
            let s = scene.renderer.frame_stats();
            cpu.push(f64::from(s.total_ms));
            prepare.push(f64::from(s.prepare_ms));
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let wall = started.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;
        // One more frame so the last timestamps have landed.
        scene
            .renderer
            .render_instanced(&camera, &scene.objects, &scene.batches);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        scene
            .renderer
            .render_instanced(&camera, &scene.objects, &scene.batches);
        let s = scene.renderer.frame_stats();
        let gpu = s
            .gpu
            .map_or("n/a".to_string(), |g| format!("{:.1}", g.total_ms()));
        let (cpu, prepare) = (median(cpu), median(prepare));
        report += &format!(
            "| {} | {cpu:.1} | {prepare:.1} | {wall:.1} | {gpu} | {} | {} |\n",
            view.name, s.triangles, s.draw_calls
        );
        if prepare > CPU_BUDGET_MS * scale {
            failures.push(format!(
                "{}: CPU preparation {prepare:.1} ms over {:.0}",
                view.name,
                CPU_BUDGET_MS * scale
            ));
        }
        if wall > WALL_BUDGET_MS * scale {
            failures.push(format!(
                "{}: wall {wall:.1} ms over {:.0}",
                view.name,
                WALL_BUDGET_MS * scale
            ));
        }
    }
    eprintln!("{report}");
    if let Some(path) = std::env::var_os("SPACE3D_PERF_REPORT") {
        std::fs::write(&path, &report).expect("write the report");
    }
    assert!(failures.is_empty(), "over budget: {failures:?}");
}
