//! Headless GPU tests of the procedural emission map: windows and strips light only part of the
//! surface, follow the lit share, cell size and seed, unlit windows stay dark glass, strong
//! emission keeps its hue, and a uniform map changes nothing.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{DrawObject, EmissionMapParams, MaterialParams, ViewportRenderer};

const ORANGE: [f32; 3] = [1.0, 0.5, 0.1];

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: ViewportRenderer,
    /// The frame without the cube (grid, axes, sky): ignored when counting glow.
    empty: Vec<u8>,
}

impl Rig {
    fn new() -> Option<Self> {
        let Some((device, queue)) = device() else {
            eprintln!("no GPU adapter available; skipping");
            return None;
        };
        let mut renderer = renderer_with_cube(&device, &queue);
        let empty = shot(&device, &queue, &mut renderer, &[]);
        Some(Self {
            device,
            queue,
            renderer,
            empty,
        })
    }

    /// The cube with a dark body, glowing orange at `strength`, cut by `map`.
    fn image(&mut self, base: [f32; 3], strength: f32, map: EmissionMapParams) -> Vec<u8> {
        self.renderer.set_materials(&[MaterialParams {
            base_color: base,
            roughness: 0.6,
            emission: ORANGE,
            emission_strength: strength,
            emission_map: map,
            ..MaterialParams::DEFAULT
        }]);
        let cube = DrawObject {
            material: 1,
            ..DrawObject::new(CUBE, big_cube())
        };
        shot(&self.device, &self.queue, &mut self.renderer, &[cube])
    }
}

/// A cube two units wide, so that a cell is several pixels.
fn big_cube() -> DMat4 {
    DMat4::from_scale_rotation_translation(
        DVec3::splat(2.0),
        glam::DQuat::IDENTITY,
        DVec3::new(0.0, 1.0, 0.0),
    )
}

const DARK: [f32; 3] = [0.03, 0.03, 0.03];

fn windows(cell: f32, fill: f32, lit: f32) -> EmissionMapParams {
    EmissionMapParams {
        pattern: 2,
        cell_size: cell,
        aspect: 1.5,
        fill,
        lit,
        variation: 0.0,
        seed: 3,
    }
}

fn bands(cell: f32, fill: f32) -> EmissionMapParams {
    EmissionMapParams {
        pattern: 1,
        ..windows(cell, fill, 1.0)
    }
}

fn covered(img: &[u8], empty: &[u8]) -> usize {
    changed_pixels(img, empty)
}

impl Rig {
    /// Pixels of the cube that glow: red clearly above what a dark body ever shows.
    fn glowing(&self, img: &[u8]) -> usize {
        (0..W * H)
            .filter(|&i| {
                let (x, y) = (i % W, i / W);
                pixel(img, x, y) != pixel(&self.empty, x, y) && pixel(img, x, y)[0] > 150
            })
            .count()
    }

    /// Glowing pixels of the dark cube lit at 4 by `map`.
    fn glow(&mut self, map: EmissionMapParams) -> usize {
        let img = self.image(DARK, 4.0, map);
        self.glowing(&img)
    }

    /// Window edges of the dark cube lit at 4 by `map`.
    fn cuts(&mut self, map: EmissionMapParams) -> usize {
        let img = self.image(DARK, 4.0, map);
        self.edges(&img)
    }

    /// Glowing / not glowing transitions between horizontal neighbours: the windows' edges.
    fn edges(&self, img: &[u8]) -> usize {
        let on = |x, y| pixel(img, x, y) != pixel(&self.empty, x, y) && pixel(img, x, y)[0] > 150;
        (0..H)
            .flat_map(|y| (1..W).map(move |x| (x, y)))
            .filter(|&(x, y)| on(x, y) != on(x - 1, y))
            .count()
    }
}

#[test]
fn a_solid_map_changes_nothing_whatever_its_other_fields() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let plain = rig.image(DARK, 4.0, EmissionMapParams::SOLID);
    let odd = EmissionMapParams {
        pattern: 0,
        cell_size: 0.02,
        aspect: 4.0,
        fill: 0.05,
        lit: 0.0,
        variation: 1.0,
        seed: 99,
    };
    assert_eq!(changed_pixels(&plain, &rig.image(DARK, 4.0, odd)), 0);
    assert!(rig.glowing(&plain) > 200, "the whole cube glows");
}

#[test]
fn windows_light_only_part_of_the_surface_and_follow_the_lit_share() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let solid = rig.glow(EmissionMapParams::SOLID);
    let mut lit = |share| rig.glow(windows(0.5, 0.6, share));
    let (none, some, most, all) = (lit(0.0), lit(0.4), lit(0.8), lit(1.0));
    // Unlit windows are glass: at most a few glints of the key light, never a lit window.
    assert!(some > 100, "{some}");
    assert!(none * 10 < some, "no window lit: {none} glowing vs {some}");
    assert!(most > some, "{most} vs {some}");
    assert!(all > most, "{all} vs {most}");
    assert!(all < solid / 2, "windows {all} vs whole surface {solid}");
}

#[test]
fn strips_are_continuous_rows_and_thinner_strips_cover_less() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let thin = rig.glow(bands(0.5, 0.2));
    let thick = rig.glow(bands(0.5, 0.7));
    assert!(thin > 20, "{thin}");
    assert!(thick > thin * 3 / 2, "thick {thick} vs thin {thin}");
    // Rows run unbroken along the first UV axis: fewer edges than a window grid of the same cell.
    let grid = rig.image(DARK, 4.0, windows(0.5, 0.7, 1.0));
    let strips = rig.image(DARK, 4.0, bands(0.5, 0.7));
    assert!(
        rig.edges(&strips) < rig.edges(&grid),
        "strips cut by fewer edges"
    );
}

#[test]
fn smaller_cells_mean_more_windows() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let mut cuts = |cell| rig.cuts(windows(cell, 0.6, 1.0));
    let (coarse, fine) = (cuts(1.0), cuts(0.4));
    assert!(fine > coarse * 3 / 2, "fine {fine} vs coarse {coarse}");
}

#[test]
fn the_seed_changes_the_layout_and_the_same_seed_repeats_it() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let at = |seed| EmissionMapParams {
        seed,
        ..windows(0.4, 0.7, 0.5)
    };
    let a = rig.image(DARK, 4.0, at(3));
    let again = rig.image(DARK, 4.0, at(3));
    let b = rig.image(DARK, 4.0, at(4));
    assert_eq!(changed_pixels(&a, &again), 0);
    assert!(changed_pixels(&a, &b) > 50);
}

#[test]
fn unlit_windows_are_dark_glass_not_bare_paint() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let empty = shot(&rig.device, &rig.queue, &mut rig.renderer, &[]);
    let light_paint = [0.7, 0.7, 0.7];
    let mean = |img: &[u8]| {
        let n = covered(img, &empty).max(1) as f32;
        (0..W * H)
            .filter(|&i| pixel(img, i % W, i / W) != pixel(&empty, i % W, i / W))
            .map(|i| luma(pixel(img, i % W, i / W)) as f32)
            .sum::<f32>()
            / n
    };
    // Emission black: only the glass shows. No window lit, so no glow at all.
    let mut dark = |map| {
        rig.renderer.set_materials(&[MaterialParams {
            base_color: light_paint,
            roughness: 0.6,
            emission_map: map,
            ..MaterialParams::DEFAULT
        }]);
        let cube = DrawObject {
            material: 1,
            ..DrawObject::new(CUBE, big_cube())
        };
        let img = shot(&rig.device, &rig.queue, &mut rig.renderer, &[cube]);
        mean(&img)
    };
    let (paint, glass) = (dark(EmissionMapParams::SOLID), dark(windows(0.5, 0.7, 0.0)));
    assert!(glass < paint * 0.9, "glass {glass} vs paint {paint}");
}

#[test]
fn strong_emission_keeps_its_hue_instead_of_going_pale() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for strength in [1.0, 4.0, 8.0] {
        let img = rig.image(DARK, strength, EmissionMapParams::SOLID);
        let p = pixel(&img, W / 2, H / 2);
        assert!(p[0] > p[1] && p[1] > p[2], "strength {strength}: {p:?}");
        // A plain clamp would show (255, 255, 231) at 8: pale yellow.
        assert!(
            p[1] < 230 && p[2] < 175,
            "strength {strength} is washed out: {p:?}"
        );
    }
}

#[test]
fn extreme_settings_keep_the_silhouette_and_never_fail() {
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let empty = shot(&rig.device, &rig.queue, &mut rig.renderer, &[]);
    let plain = covered(&rig.image(DARK, 4.0, EmissionMapParams::SOLID), &empty);
    for pattern in [1, 2] {
        for (cell, aspect, fill) in [(0.02, 4.0, 0.05), (100.0, 0.25, 1.0), (1e-3, 1.0, 0.5)] {
            let map = EmissionMapParams {
                pattern,
                cell_size: cell,
                aspect,
                fill,
                lit: 0.5,
                variation: 1.0,
                seed: 1 << 20,
            };
            let img = rig.image(DARK, 1000.0, map);
            let seen = covered(&img, &empty);
            // A few pixels may happen to equal the background; the silhouette is the same.
            assert!(
                seen.abs_diff(plain) < plain / 100,
                "{seen} vs {plain}: pattern {pattern}, cell {cell}"
            );
        }
    }
}
