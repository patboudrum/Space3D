//! Base colour pictures in both tracers: orientation, colour space, scale, repeat, and the CPU
//! agreeing with the GPU.

mod common;

use std::sync::Arc;

use common::*;
use glam::DMat4;
use space3d_pathtracer::{
    CpuRender, ImageData, PtCamera, PtMaterial, PtObject, PtScene, RenderOptions, cpu_limits,
};

const W: u32 = 64;
const H: u32 = 48;

/// 16 x 16: red top left, green top right, blue bottom left, mid grey (sRGB 188 = 0.5 linear)
/// bottom right.
fn quadrants() -> ImageData {
    let rgba: Vec<u8> = (0..16u32)
        .flat_map(|y| {
            (0..16u32).flat_map(move |x| match (x < 8, y < 8) {
                (true, true) => [255, 0, 0, 255],
                (false, true) => [0, 255, 0, 255],
                (true, false) => [0, 0, 255, 255],
                (false, false) => [188, 188, 188, 255],
            })
        })
        .collect();
    ImageData {
        size: [16, 16],
        rgba: Arc::from(rgba),
    }
}

/// A plane under a white sky, seen from above (image right = +X, up = -Z): with a scale of 1 the
/// picture covers x in 0..1 and z in -1..0, that is the box right of and above the centre.
fn scene(base: [f32; 3], map: Option<u32>, scale: f32) -> PtScene {
    PtScene {
        objects: vec![PtObject::new(plane(40.0), DMat4::IDENTITY, 1)],
        materials: vec![PtMaterial {
            base_map: map,
            uv_scale: scale,
            ..matte(base)
        }],
        images: vec![quadrants()],
        sky: [1.0; 3],
        ..PtScene::default()
    }
}

fn camera() -> PtCamera {
    top_camera(3.0, 40.0)
}

fn gpu(scene: &PtScene) -> Option<Vec<[f32; 4]>> {
    let device = device()?;
    Some(render(&device, scene, &camera(), &options(W, H, 16)))
}

fn cpu(scene: &PtScene) -> Vec<[f32; 4]> {
    let options = RenderOptions {
        samples: 16,
        ..options(W, H, 16)
    };
    let mut job = CpuRender::begin(scene, &camera(), &options).expect("begin");
    job.finish();
    job.read_linear()
}

/// The four quadrants of the picture where a scale of 1 puts them (boxes clear of the edges
/// and of the bilinear blend between texels).
fn quadrant_means(image: &[[f32; 4]]) -> [[f32; 3]; 4] {
    [
        mean(image, W, 35, 4, 41, 11),
        mean(image, W, 45, 4, 51, 11),
        mean(image, W, 35, 15, 41, 22),
        mean(image, W, 45, 15, 51, 22),
    ]
}

fn assert_close(got: [f32; 3], expected: [f32; 3], what: &str) {
    for k in 0..3 {
        assert!(
            (got[k] - expected[k]).abs() < 0.03,
            "{what}: {got:?} instead of {expected:?}"
        );
    }
}

/// Checks the four quadrants against the picture's colours times `reference` (what a plain white
/// plane returns), whichever tracer drew `image`.
fn check_quadrants(image: &[[f32; 4]], reference: f32, tint: f32, who: &str) {
    let got = quadrant_means(image);
    let want = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.5, 0.5, 0.5],
    ];
    for (k, name) in ["top left", "top right", "bottom left", "bottom right"]
        .into_iter()
        .enumerate()
    {
        assert_close(
            got[k],
            want[k].map(|c| c * reference * tint),
            &format!("{who}, {name}"),
        );
    }
}

fn plain_reference(gpu_image: bool) -> f32 {
    let plain = scene([1.0; 3], None, 1.0);
    let image = if gpu_image {
        gpu(&plain).expect("gpu")
    } else {
        cpu(&plain)
    };
    mean(&image, W, 35, 4, 51, 22)[0]
}

#[test]
fn the_gpu_tracer_puts_the_picture_the_right_way_up_in_linear_light() {
    let Some(image) = gpu(&scene([1.0; 3], Some(0), 1.0)) else {
        return;
    };
    check_quadrants(&image, plain_reference(true), 1.0, "gpu");
}

#[test]
fn the_cpu_tracer_puts_the_picture_the_right_way_up_in_linear_light() {
    check_quadrants(
        &cpu(&scene([1.0; 3], Some(0), 1.0)),
        plain_reference(false),
        1.0,
        "cpu",
    );
}

#[test]
fn the_picture_multiplies_the_base_colour() {
    let reference = plain_reference(false);
    check_quadrants(
        &cpu(&scene([0.5; 3], Some(0), 1.0)),
        reference,
        0.5,
        "cpu, half base",
    );
    if let Some(image) = gpu(&scene([0.5; 3], Some(0), 1.0)) {
        check_quadrants(&image, plain_reference(true), 0.5, "gpu, half base");
    }
}

#[test]
fn the_uv_scale_sizes_the_picture() {
    // At 0.5 the picture spans two units: the box x 0..1, z -1..0 is inside its bottom left
    // quarter, blue.
    let scaled = scene([1.0; 3], Some(0), 0.5);
    let inside = |image: &[[f32; 4]]| mean(image, W, 36, 4, 50, 22);
    let cpu_image = cpu(&scaled);
    let r = plain_reference(false);
    assert_close(inside(&cpu_image), [0.0, 0.0, r], "cpu");
    if let Some(image) = gpu(&scaled) {
        assert_close(inside(&image), [0.0, 0.0, plain_reference(true)], "gpu");
    }
}

#[test]
fn the_picture_repeats() {
    // Left of the centre (x in -1..0) is the previous repeat. Its right half (x in -0.5..0)
    // is green above and grey below; clamping instead of repeating would show red and blue.
    let spot = |image: &[[f32; 4]]| {
        (
            mean(image, W, 23, 4, 29, 11),
            mean(image, W, 23, 15, 29, 22),
        )
    };
    let image = scene([1.0; 3], Some(0), 1.0);
    let r = plain_reference(false);
    let (top, bottom) = spot(&cpu(&image));
    assert_close(top, [0.0, r, 0.0], "cpu, left repeat, top");
    assert_close(bottom, [r * 0.5; 3], "cpu, left repeat, bottom");
    if let Some(g) = gpu(&image) {
        let r = plain_reference(true);
        let (top, bottom) = spot(&g);
        assert_close(top, [0.0, r, 0.0], "gpu, left repeat, top");
        assert_close(bottom, [r * 0.5; 3], "gpu, left repeat, bottom");
    }
}

#[test]
fn each_material_reads_its_own_picture() {
    // Two pictures: the quadrants (layer 0) and a flat orange one (layer 1).
    let mut two = scene([1.0; 3], Some(1), 1.0);
    two.images.push(ImageData {
        size: [2, 2],
        rgba: Arc::from([255u8, 128, 0, 255].repeat(4)),
    });
    let orange = [1.0, 0.2158, 0.0];
    let inside = |image: &[[f32; 4]], r: f32| {
        assert_close(
            mean(image, W, 35, 4, 51, 22),
            orange.map(|c| c * r),
            "layer 1",
        );
    };
    inside(&cpu(&two), plain_reference(false));
    // Layer 0 still shows the quadrants when another picture follows it.
    let mut first = two.clone();
    first.materials[0].base_map = Some(0);
    check_quadrants(&cpu(&first), plain_reference(false), 1.0, "cpu, layer 0");
    if let Some(g) = gpu(&two) {
        inside(&g, plain_reference(true));
        let g = gpu(&first).expect("gpu");
        check_quadrants(&g, plain_reference(true), 1.0, "gpu, layer 0");
    }
}

#[test]
fn a_missing_picture_leaves_the_plain_colour() {
    let plain = cpu(&scene([0.6; 3], None, 1.0));
    let dangling = scene([0.6; 3], Some(7), 1.0);
    assert_close(
        mean(&cpu(&dangling), W, 35, 4, 51, 22),
        mean(&plain, W, 35, 4, 51, 22),
        "cpu",
    );
    if let (Some(a), Some(b)) = (gpu(&dangling), gpu(&scene([0.6; 3], None, 1.0))) {
        assert_close(
            mean(&a, W, 35, 4, 51, 22),
            mean(&b, W, 35, 4, 51, 22),
            "gpu",
        );
    }
}

#[test]
fn the_cpu_tracer_draws_pictures_so_they_are_not_a_limit() {
    assert!(cpu_limits(&scene([1.0; 3], Some(0), 1.0)).is_empty());
}

#[test]
fn both_tracers_agree_on_a_picture() {
    let Some(g) = gpu(&scene([1.0; 3], Some(0), 1.0)) else {
        return;
    };
    let c = cpu(&scene([1.0; 3], Some(0), 1.0));
    let (mg, mc) = (quadrant_means(&g), quadrant_means(&c));
    for k in 0..4 {
        assert_close(mg[k], mc[k], "gpu against cpu");
    }
}
