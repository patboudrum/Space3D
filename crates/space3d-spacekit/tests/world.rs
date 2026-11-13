//! The world parameters, the reference nebula and the lighting they give.

use space3d_spacekit::{WorldParams, lighting, nebula_color, value_noise};

fn directions() -> Vec<[f32; 3]> {
    (0..200)
        .map(|i| {
            let a = i as f32 * 2.399_963;
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / 200.0;
            let r = (1.0 - y * y).sqrt();
            [r * a.cos(), y, r * a.sin()]
        })
        .collect()
}

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

#[test]
fn default_world_is_valid() {
    assert_eq!(WorldParams::default().validate(), Ok(()));
}

#[test]
fn out_of_range_values_are_named() {
    let bad = |edit: fn(&mut WorldParams)| {
        let mut w = WorldParams::default();
        edit(&mut w);
        w.validate().unwrap_err().to_string()
    };
    assert!(bad(|w| w.star_density = 1.5).contains("star_density"));
    assert!(bad(|w| w.star_brightness = -1.0).contains("star_brightness"));
    assert!(bad(|w| w.nebula_scale = 0.0).contains("nebula_scale"));
    assert!(bad(|w| w.nebula_glow = f32::NAN).contains("nebula_glow"));
    assert!(bad(|w| w.palette[2][1] = 2.0).contains("palette"));
    assert!(bad(|w| w.light_intensity = f32::INFINITY).contains("light_intensity"));
}

#[test]
fn value_noise_is_bounded_smooth_and_repeatable() {
    let mut previous = value_noise([0.0, 0.3, 0.7]);
    for i in 1..400 {
        let p = [i as f32 * 0.01, 0.3, 0.7];
        let v = value_noise(p);
        assert!((0.0..=1.0).contains(&v));
        assert!((v - previous).abs() < 0.08, "noise jumps at {p:?}");
        assert_eq!(v, value_noise(p));
        previous = v;
    }
    // Negative coordinates use the same lattice rules (no mirror at zero).
    assert_ne!(value_noise([-0.5, 0.3, 0.7]), value_noise([0.5, 0.3, 0.7]));
}

#[test]
fn nebula_is_deterministic_and_seed_dependent() {
    let a = WorldParams::default();
    let b = WorldParams { seed: 2, ..a };
    let dirs = directions();
    assert!(
        dirs.iter()
            .all(|&d| nebula_color(&a, d) == nebula_color(&a, d))
    );
    let differing = dirs
        .iter()
        .filter(|&&d| nebula_color(&a, d) != nebula_color(&b, d))
        .count();
    assert!(differing > 150, "only {differing}/200 directions changed");
}

#[test]
fn nebula_amount_and_glow_drive_brightness() {
    let dirs = directions();
    let mean = |w: &WorldParams| {
        dirs.iter()
            .map(|&d| luminance(nebula_color(w, d)))
            .sum::<f32>()
            / dirs.len() as f32
    };
    let base = WorldParams::default();
    let none = WorldParams {
        nebula_amount: 0.0,
        ..base
    };
    let more = WorldParams {
        nebula_amount: 1.0,
        ..base
    };
    let dim = WorldParams {
        nebula_glow: 0.0,
        ..base
    };
    assert_eq!(mean(&none), 0.0);
    assert!(mean(&more) > mean(&base) && mean(&base) > mean(&dim));
    assert!(mean(&base) > 0.01, "the default nebula should be visible");
}

#[test]
fn palette_colours_the_nebula() {
    let red = WorldParams {
        palette: [[1.0, 0.0, 0.0]; 3],
        ..WorldParams::default()
    };
    for d in directions() {
        let c = nebula_color(&red, d);
        assert_eq!((c[1], c[2]), (0.0, 0.0));
    }
}

#[test]
fn reroll_changes_seed_and_palette_only_and_is_deterministic() {
    let w = WorldParams {
        star_density: 0.7,
        nebula_glow: 1.3,
        ..WorldParams::default()
    };
    let r = w.reroll();
    assert_eq!(r, w.reroll());
    assert_ne!(r.seed, w.seed);
    assert_ne!(r.palette, w.palette);
    assert_eq!((r.star_density, r.nebula_glow), (0.7, 1.3));
    assert_eq!(r.validate(), Ok(()));
    // Twenty chained rerolls stay valid and never repeat a seed.
    let mut seen = std::collections::BTreeSet::new();
    let mut cur = w;
    for _ in 0..20 {
        cur = cur.reroll();
        assert_eq!(cur.validate(), Ok(()));
        assert!(seen.insert(cur.seed));
    }
}

#[test]
fn without_nebula_the_classic_light_is_kept() {
    let light = lighting(&WorldParams {
        nebula_amount: 0.0,
        ..WorldParams::default()
    });
    assert_eq!(light.ambient_up, [0.075, 0.088, 0.120]);
    assert_eq!(light.ambient_down, [0.018, 0.021, 0.030]);
    assert_eq!(light.key_color, [1.0, 0.95, 0.88]);
    let len: f32 = light.key_dir.iter().map(|c| c * c).sum::<f32>().sqrt();
    assert!((len - 1.0).abs() < 1e-5);
    assert!(
        light.key_dir[1] > 0.7,
        "the classic key light shines from above"
    );
}

#[test]
fn the_nebula_lights_the_scene_in_its_colours() {
    let dark = lighting(&WorldParams {
        nebula_amount: 0.0,
        ..WorldParams::default()
    });
    let red = WorldParams {
        palette: [[1.0, 0.1, 0.1]; 3],
        nebula_amount: 1.0,
        ..WorldParams::default()
    };
    let lit = lighting(&red);
    let gain = |i: usize| {
        lit.ambient_up[i] + lit.ambient_down[i] - dark.ambient_up[i] - dark.ambient_down[i]
    };
    assert!(
        gain(0) > 0.02 && gain(0) > 4.0 * gain(2).max(0.0),
        "red nebula adds red ambient"
    );
    assert!(
        lit.key_color[0] > lit.key_color[2],
        "key light takes the nebula tint"
    );
}

#[test]
fn light_intensity_scales_the_light_and_lighting_is_deterministic() {
    let w = WorldParams::default();
    assert_eq!(lighting(&w), lighting(&w));
    let off = lighting(&WorldParams {
        light_intensity: 0.0,
        ..w
    });
    assert_eq!(off.ambient_up, [0.0; 3]);
    assert_eq!(off.key_color, [0.0; 3]);
    let double = lighting(&WorldParams {
        light_intensity: 2.0,
        ..w
    });
    let single = lighting(&w);
    for k in 0..3 {
        assert!((double.ambient_up[k] - 2.0 * single.ambient_up[k]).abs() < 1e-6);
    }
}

#[test]
fn nebula_light_direction_follows_the_seed() {
    let a = lighting(&WorldParams::default());
    let dirs: Vec<_> = (1..=8)
        .map(|s| {
            lighting(&WorldParams {
                seed: s,
                ..WorldParams::default()
            })
            .key_dir
        })
        .collect();
    assert!(dirs.iter().any(|d| *d != a.key_dir));
}
