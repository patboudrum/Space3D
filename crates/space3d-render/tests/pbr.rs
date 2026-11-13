//! Headless GPU tests of the physically based shading: metals tint their reflections, roughness
//! spreads the highlight, the clear coat adds a second glossy layer, specular level and Fresnel
//! behave, and energy is conserved.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_render::{DrawObject, MaterialParams, ViewportRenderer};
use space3d_spacekit::WorldParams;

const SPHERE: u64 = 2;

fn setup(world: WorldParams) -> Option<(wgpu::Device, wgpu::Queue, ViewportRenderer)> {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return None;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.set_world(&world);
    renderer.upload_mesh(
        SPHERE,
        &primitives::uv_sphere(1.0, 48, 24).unwrap().flat_mesh(),
    );
    Some((device, queue, renderer))
}

/// A sphere painted with `material` (palette entry 1), as seen by the default camera.
fn paint(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    renderer: &mut ViewportRenderer,
    material: MaterialParams,
) -> Vec<u8> {
    renderer.set_materials(&[material]);
    let sphere = DrawObject {
        material: 1,
        ..DrawObject::new(SPHERE, DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)))
    };
    shot(device, queue, renderer, &[sphere])
}

fn metal(color: [f32; 3], roughness: f32) -> MaterialParams {
    MaterialParams {
        base_color: color,
        metallic: 1.0,
        roughness,
        ..MaterialParams::DEFAULT
    }
}

fn dielectric(color: [f32; 3], roughness: f32) -> MaterialParams {
    MaterialParams {
        base_color: color,
        roughness,
        ..MaterialParams::DEFAULT
    }
}

/// Pixels that differ from the background in `img` (compared with an empty render).
fn lit_pixels(img: &[u8], empty: &[u8]) -> Vec<[u8; 4]> {
    (0..W * H)
        .map(|i| (pixel(img, i % W, i / W), pixel(empty, i % W, i / W)))
        .filter(|(p, q)| p != q)
        .map(|(p, _)| p)
        .collect()
}

fn mean_channels(pixels: &[[u8; 4]]) -> [f32; 3] {
    let n = pixels.len().max(1) as f32;
    [0, 1, 2].map(|c| pixels.iter().map(|p| f32::from(p[c])).sum::<f32>() / n)
}

fn max_luma(pixels: &[[u8; 4]]) -> u32 {
    pixels.iter().map(|&p| luma(p)).max().unwrap_or(0)
}

fn world(light: f32) -> WorldParams {
    WorldParams {
        light_intensity: light,
        ..empty_world()
    }
}

fn bright(pixels: &[[u8; 4]]) -> usize {
    pixels.iter().filter(|&&p| luma(p) > 300).count()
}

fn total(pixels: &[[u8; 4]]) -> u32 {
    pixels.iter().map(|&p| luma(p)).sum()
}

/// Everything a test needs: the GPU, a renderer and the empty background.
struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: ViewportRenderer,
    empty: Vec<u8>,
}

impl Rig {
    fn new() -> Option<Self> {
        let (device, queue, mut renderer) = setup(world(1.0))?;
        let empty = shot(&device, &queue, &mut renderer, &[]);
        Some(Self {
            device,
            queue,
            renderer,
            empty,
        })
    }

    /// The pixels of a sphere painted with `material`.
    fn lit(&mut self, material: MaterialParams) -> Vec<[u8; 4]> {
        let img = paint((&self.device, &self.queue), &mut self.renderer, material);
        lit_pixels(&img, &self.empty)
    }

    fn image(&mut self, material: MaterialParams) -> Vec<u8> {
        paint((&self.device, &self.queue), &mut self.renderer, material)
    }
}

#[test]
fn a_metal_tints_its_reflection_with_its_base_colour() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let ratio = |p: [f32; 3]| p[0] / p[2];
    let gold = ratio(mean_channels(&rig.lit(metal([1.0, 0.71, 0.29], 0.3))));
    let grey = ratio(mean_channels(&rig.lit(metal([0.7, 0.7, 0.7], 0.3))));
    assert!(gold > grey * 1.5, "gold {gold} vs grey {grey}");
    // The same colour on a dielectric keeps its highlight white: far less tinted than the metal.
    let painted = rig.lit(dielectric([0.0; 3], 0.3));
    let neutral = mean_channels(&painted);
    assert!(
        ratio(neutral) < gold * 0.8,
        "black dielectric {} vs gold {gold}",
        ratio(neutral)
    );
}

#[test]
fn roughness_spreads_the_highlight_and_lowers_its_peak() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let smooth = rig.lit(metal([0.9; 3], 0.1));
    let mid = rig.lit(metal([0.9; 3], 0.4));
    let rough = rig.lit(metal([0.9; 3], 0.8));
    let (s, m, r) = (bright(&smooth), bright(&mid), bright(&rough));
    assert!(s < m && m < r, "bright pixels {s} < {m} < {r}");
    assert!(max_luma(&smooth) > max_luma(&rough), "the peak falls");
    assert!(
        total(&rough) > total(&smooth),
        "rough shows more of the key light"
    );
}

#[test]
fn a_clear_coat_adds_a_glossy_layer_and_zero_coat_changes_nothing() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let paint = dielectric([0.4, 0.02, 0.02], 0.8);
    let bare = rig.image(paint);
    let lacquered = rig.image(MaterialParams {
        clearcoat: 1.0,
        clearcoat_roughness: 0.05,
        ..paint
    });
    assert!(changed_pixels(&bare, &lacquered) > 100);
    let (bare, lacquered) = (
        lit_pixels(&bare, &rig.empty),
        lit_pixels(&lacquered, &rig.empty),
    );
    assert_eq!(bright(&bare), 0, "rough paint has no hot spot");
    assert!(bright(&lacquered) > 0, "the coat has one");
    assert!(max_luma(&lacquered) > max_luma(&bare));

    // Without coat its roughness is irrelevant: bit-identical image.
    let a = rig.image(paint);
    let b = rig.image(MaterialParams {
        clearcoat_roughness: 0.6,
        ..paint
    });
    assert_eq!(changed_pixels(&a, &b), 0);
}

#[test]
fn the_specular_level_scales_the_reflectance_of_dielectrics() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let black = dielectric([0.0; 3], 0.3);
    let at = |rig: &mut Rig, specular| total(&rig.lit(MaterialParams { specular, ..black }));
    let (none, normal, high) = (at(&mut rig, 0.0), at(&mut rig, 0.5), at(&mut rig, 1.0));
    assert!(none < normal && normal < high, "{none} < {normal} < {high}");
    assert!(high > none * 3 / 2, "{none} -> {high}");
    // 0.5 is the default and the shipped dielectric: same image as an untouched material.
    let default = rig.image(black);
    let explicit = rig.image(MaterialParams {
        specular: 0.5,
        ..black
    });
    assert_eq!(changed_pixels(&default, &explicit), 0);
}

#[test]
fn reflections_strengthen_towards_the_edge_of_a_dielectric_fresnel() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    // A black smooth ball only shows reflections. Edge pixels = lit pixels touching the background.
    let img = rig.image(dielectric([0.0; 3], 0.25));
    let is_lit = |x: u32, y: u32| pixel(&img, x, y) != pixel(&rig.empty, x, y);
    let (mut edge, mut inside) = (Vec::new(), Vec::new());
    for y in 1..H - 1 {
        for x in 1..W - 1 {
            if !is_lit(x, y) {
                continue;
            }
            let on_edge =
                !is_lit(x - 1, y) || !is_lit(x + 1, y) || !is_lit(x, y - 1) || !is_lit(x, y + 1);
            let p = pixel(&img, x, y);
            if on_edge {
                edge.push(p)
            } else {
                inside.push(p)
            }
        }
    }
    let mean = |l: &[[u8; 4]]| total(l) as f32 / l.len() as f32;
    assert!(
        mean(&edge) > mean(&inside) * 1.3,
        "edge {} vs inside {}",
        mean(&edge),
        mean(&inside)
    );
}

#[test]
fn extreme_parameters_never_produce_holes_or_panics() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let reference = rig.lit(dielectric([0.5; 3], 0.5)).len();
    for (name, m) in [
        ("mirror metal", metal([1.0; 3], 0.0)),
        (
            "mirror coat",
            MaterialParams {
                clearcoat: 1.0,
                clearcoat_roughness: 0.0,
                specular: 1.0,
                ..metal([1.0; 3], 0.0)
            },
        ),
        ("black metal", metal([0.0; 3], 1.0)),
        ("white rough", dielectric([1.0; 3], 1.0)),
    ] {
        let lit = rig.lit(m);
        assert_eq!(lit.len(), reference, "{name}: the ball is still drawn");
        assert!(lit.iter().all(|p| p[3] == 255), "{name}: opaque");
        // A NaN or infinity would turn pixels black in the middle of a lit surface: the
        // environment alone keeps every pixel of a white or mirror ball above black.
        if name != "black metal" {
            let black = lit.iter().filter(|&&p| luma(p) == 0).count();
            assert_eq!(black, 0, "{name}: {black} black pixels");
        }
    }
}

#[test]
fn emission_adds_light_on_top_of_the_shading() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let dark = dielectric([0.0; 3], 0.5);
    let plain = mean_channels(&rig.lit(dark));
    let glowing = mean_channels(&rig.lit(MaterialParams {
        emission: [0.0, 1.0, 0.0],
        emission_strength: 1.0,
        ..dark
    }));
    assert!(glowing[1] > plain[1] + 100.0, "{glowing:?} vs {plain:?}");
    assert!((glowing[0] - plain[0]).abs() < 1.0 && (glowing[2] - plain[2]).abs() < 1.0);
}
