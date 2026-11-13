//! Headless GPU tests of the procedural hull layers: panel lines appear, follow the plate size,
//! line width and seed, wear exposes bare metal, dirt darkens, and "off" changes nothing.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{DrawObject, HullParams, MaterialParams, ViewportRenderer};

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: ViewportRenderer,
}

impl Rig {
    fn new() -> Option<Self> {
        let Some((device, queue)) = device() else {
            eprintln!("no GPU adapter available; skipping");
            return None;
        };
        let renderer = renderer_with_cube(&device, &queue);
        Some(Self {
            device,
            queue,
            renderer,
        })
    }

    /// The cube painted with a hull material of base colour `color`.
    fn image(&mut self, color: [f32; 3], hull: HullParams) -> Vec<u8> {
        self.renderer.set_materials(&[MaterialParams {
            base_color: color,
            roughness: 0.6,
            hull,
            ..MaterialParams::DEFAULT
        }]);
        let cube = DrawObject {
            material: 1,
            ..DrawObject::new(CUBE, DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)))
        };
        shot(&self.device, &self.queue, &mut self.renderer, &[cube])
    }
}

const GREY: [f32; 3] = [0.5, 0.5, 0.5];

fn plates(size: f32, width: f32) -> HullParams {
    HullParams {
        plates: 1.0,
        plate_size: size,
        line_width: width,
        ..HullParams::OFF
    }
}

/// Pixels of `img` that the cube covers: those that differ from an object-free render.
fn lumas(img: &[u8], empty: &[u8]) -> Vec<u32> {
    (0..W * H)
        .map(|i| (pixel(img, i % W, i / W), pixel(empty, i % W, i / W)))
        .filter(|(p, q)| p != q)
        .map(|(p, _)| luma(p))
        .collect()
}

fn mean(v: &[u32]) -> f32 {
    v.iter().sum::<u32>() as f32 / v.len().max(1) as f32
}

/// Number of pixels clearly darker than the plain material's mean.
fn dark_count(v: &[u32], plain_mean: f32) -> usize {
    v.iter().filter(|&&x| (x as f32) < plain_mean * 0.7).count()
}

/// Number of horizontally adjacent covered pixel pairs whose brightness differs by more than
/// `step`: the plate boundaries and lines the cube shows (its own edges are the same everywhere).
fn steps(img: &[u8], empty: &[u8], step: u32) -> usize {
    let covered = |x, y| pixel(img, x, y) != pixel(empty, x, y);
    let mut n = 0;
    for y in 0..H {
        for x in 1..W {
            if covered(x, y) && covered(x - 1, y) {
                let (a, b) = (luma(pixel(img, x, y)), luma(pixel(img, x - 1, y)));
                n += usize::from(a.abs_diff(b) > step);
            }
        }
    }
    n
}

#[test]
fn a_block_with_every_strength_at_zero_changes_nothing() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let plain = rig.image(GREY, HullParams::OFF);
    let off = HullParams {
        plate_size: 0.1,
        line_width: 0.2,
        seed: 9,
        ..HullParams::OFF
    };
    assert_eq!(changed_pixels(&plain, &rig.image(GREY, off)), 0);
}

#[test]
fn panel_lines_add_dark_pixels_and_follow_plate_size_and_line_width() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let empty = shot(&rig.device, &rig.queue, &mut rig.renderer, &[]);
    let plain_img = rig.image(GREY, HullParams::OFF);
    let plain = lumas(&plain_img, &empty);
    let base = mean(&plain);
    assert_eq!(dark_count(&plain, base), 0);

    // Lines are dark pixels; a wider line covers more of the plate.
    let mut dark = |size, width| {
        let v = lumas(&rig.image(GREY, plates(size, width)), &empty);
        assert_eq!(v.len(), plain.len(), "the silhouette must not change");
        dark_count(&v, base)
    };
    let (wide, thin) = (dark(1.0, 0.25), dark(1.0, 0.08));
    assert!(thin > 10, "no panel line visible: {thin} dark pixels");
    assert!(wide > thin * 2, "wide {wide} vs thin {thin}");

    // Smaller plates cut the faces into more pieces: more boundaries.
    let mut cuts = |size| steps(&rig.image(GREY, plates(size, 0.25)), &empty, 40);
    let (coarse, fine) = (cuts(2.0), cuts(0.5));
    assert!(fine > coarse * 3 / 2, "fine {fine} vs coarse {coarse}");
}

#[test]
fn the_seed_changes_the_layout_and_the_same_seed_repeats_it() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let at = |seed| HullParams {
        seed,
        ..plates(0.5, 0.1)
    };
    let a = rig.image(GREY, at(3));
    let again = rig.image(GREY, at(3));
    let b = rig.image(GREY, at(4));
    assert_eq!(changed_pixels(&a, &again), 0);
    assert!(changed_pixels(&a, &b) > 20);
}

#[test]
fn wear_exposes_bare_metal_on_dark_paint_and_grows_with_strength() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let empty = shot(&rig.device, &rig.queue, &mut rig.renderer, &[]);
    let dark_paint = [0.02, 0.02, 0.02];
    let mut total = |wear| {
        let hull = HullParams {
            wear,
            ..plates(0.5, 0.05)
        };
        mean(&lumas(&rig.image(dark_paint, hull), &empty))
    };
    let (none, some, lots) = (total(0.0), total(0.4), total(1.0));
    assert!(some > none, "wear 0.4: {some} vs none {none}");
    assert!(lots > some, "wear 1: {lots} vs wear 0.4 {some}");
}

#[test]
fn dirt_darkens_light_paint_and_grows_with_strength() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let empty = shot(&rig.device, &rig.queue, &mut rig.renderer, &[]);
    let white = [0.8, 0.8, 0.8];
    let mut total = |dirt| {
        let hull = HullParams {
            dirt,
            ..plates(0.5, 0.05)
        };
        mean(&lumas(&rig.image(white, hull), &empty))
    };
    let (clean, some, lots) = (total(0.0), total(0.4), total(1.0));
    assert!(some < clean, "dirt 0.4: {some} vs clean {clean}");
    assert!(lots < some, "dirt 1: {lots} vs dirt 0.4 {some}");
}

#[test]
fn plate_variation_gives_each_plate_its_own_tone_without_any_line() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let empty = shot(&rig.device, &rig.queue, &mut rig.renderer, &[]);
    let varied = HullParams {
        variation: 1.0,
        plate_size: 0.5,
        ..HullParams::OFF
    };
    let plain = steps(&rig.image(GREY, HullParams::OFF), &empty, 8);
    let tones = steps(&rig.image(GREY, varied), &empty, 8);
    assert!(tones > plain + 20, "{tones} tone steps vs {plain} plain");
}

#[test]
fn extreme_settings_keep_the_silhouette_and_never_fail() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let empty = shot(&rig.device, &rig.queue, &mut rig.renderer, &[]);
    let plain = lumas(&rig.image(GREY, HullParams::OFF), &empty).len();
    for (size, width) in [(0.02, 0.25), (100.0, 0.25), (0.5, 0.0), (1e-3, 0.03)] {
        let hull = HullParams {
            plates: 1.0,
            plate_size: size,
            line_width: width,
            variation: 1.0,
            wear: 1.0,
            dirt: 1.0,
            seed: 1 << 20,
        };
        let v = lumas(&rig.image(GREY, hull), &empty);
        assert_eq!(v.len(), plain, "size {size}, width {width}");
    }
}
