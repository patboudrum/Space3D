//! Rings, their shadows and the moon surface (CPU references of the shaders).

use space3d_spacekit::{
    PlanetKind, PlanetParams, planet_shadow_on_ring, planet_surface, ring_color_at, ring_density,
    ring_shadow_on_planet,
};

fn ringed(seed: u64) -> PlanetParams {
    PlanetParams {
        ring: 1.0,
        ring_inner: 1.4,
        ring_outer: 2.6,
        ..PlanetParams::new(PlanetKind::Gas, seed)
    }
}

fn sweep(planet: &PlanetParams) -> Vec<f32> {
    (0..600)
        .map(|i| ring_density(planet, 1.0 + 2.0 * i as f32 / 600.0))
        .collect()
}

#[test]
fn the_ring_exists_only_between_its_edges_and_is_bounded() {
    let planet = ringed(3);
    for (i, d) in sweep(&planet).into_iter().enumerate() {
        let r = 1.0 + 2.0 * i as f32 / 600.0;
        assert!((0.0..=1.0).contains(&d), "density {d} at {r}");
        if !(1.4..=2.6).contains(&r) {
            assert_eq!(d, 0.0, "nothing off the ring, at {r}");
        }
    }
    let dense = sweep(&planet).into_iter().filter(|&d| d > 0.5).count();
    assert!(dense > 100, "{dense} dense samples: a visible ring");
    // The edges fade out instead of cutting.
    assert!(ring_density(&planet, 1.401) < 0.15);
    assert!(ring_density(&planet, 2.599) < 0.15);
}

#[test]
fn no_ring_setting_no_ring_and_opacity_scales_it() {
    let planet = ringed(3);
    let none = PlanetParams {
        ring: 0.0,
        ..planet
    };
    assert!(sweep(&none).iter().all(|&d| d == 0.0));
    let faint = PlanetParams {
        ring: 0.3,
        ..planet
    };
    let total = |p: &PlanetParams| sweep(p).iter().sum::<f32>();
    assert!(total(&faint) > 0.0 && total(&faint) < total(&planet) * 0.5);
}

#[test]
fn a_gap_splits_the_ring_and_the_seed_moves_it() {
    let planet = ringed(3);
    // A division: a narrow run of nearly empty samples inside the ring.
    let empty_inside = (0..1200)
        .map(|i| 1.5 + 1.0 * i as f32 / 1200.0)
        .filter(|&r| ring_density(&planet, r) < 0.05)
        .count();
    assert!(empty_inside > 5, "{empty_inside} gap samples");
    let other = ringed(4);
    let differ = (0..300)
        .map(|i| 1.4 + 1.2 * i as f32 / 300.0)
        .filter(|&r| (ring_density(&planet, r) - ring_density(&other, r)).abs() > 0.1)
        .count();
    assert!(differ > 30, "another seed, another ring: {differ}");
    assert_eq!(sweep(&planet), sweep(&ringed(3)), "deterministic");
}

#[test]
fn the_ring_colour_follows_the_setting() {
    let planet = PlanetParams {
        ring_color: [0.9, 0.1, 0.1],
        ..ringed(3)
    };
    for r in [1.5, 2.0, 2.5] {
        let c = ring_color_at(&planet, r);
        assert!(c[0] > c[1] * 3.0 && c[0] > c[2] * 3.0, "{c:?}");
    }
}

#[test]
fn the_planet_shadows_the_ring_only_behind_it() {
    // Light from +x. A ring point at -x of the planet is in its shadow, +x and the sides are not.
    let light = [1.0, 0.0, 0.0];
    assert_eq!(planet_shadow_on_ring([-1.8, 0.0, 0.0], light), 0.0);
    assert_eq!(planet_shadow_on_ring([1.8, 0.0, 0.0], light), 1.0);
    assert_eq!(planet_shadow_on_ring([0.0, 0.0, 1.8], light), 1.0);
    assert_eq!(
        planet_shadow_on_ring([-1.8, 0.0, 1.5], light),
        1.0,
        "off the cone"
    );
    let edge = planet_shadow_on_ring([-1.8, 0.0, 1.0], light);
    assert!(edge > 0.0 && edge < 1.0, "soft edge: {edge}");
}

#[test]
fn the_ring_shadows_the_planet_on_the_side_away_from_its_light() {
    let planet = ringed(3);
    // Light 30 degrees above the ring plane: the shadow falls on the southern hemisphere.
    let light = [0.866, 0.5, 0.0];
    let mut hit = 0;
    for i in 0..200 {
        let lat = -0.9 + 0.9 * i as f32 / 200.0;
        let dir = [lat.cos() * 0.8, lat.sin(), lat.cos() * 0.6];
        let s = ring_shadow_on_planet(&planet, dir, light);
        assert!((0.0..=1.0).contains(&s));
        if dir[1] > 0.0 {
            assert_eq!(s, 0.0, "the ring is behind the light for the north");
        }
        hit += usize::from(s > 0.3);
    }
    assert!(hit > 10, "{hit} shadowed samples");
    let none = PlanetParams {
        ring: 0.0,
        ..planet
    };
    assert_eq!(ring_shadow_on_planet(&none, [0.8, -0.5, 0.33], light), 0.0);
    // The unlit side gets no extra shadow.
    assert_eq!(
        ring_shadow_on_planet(&planet, [-0.8, -0.5, 0.33], light),
        0.0
    );
}

#[test]
fn ring_settings_are_validated() {
    let ok = ringed(1);
    assert!(ok.validate().is_ok());
    for bad in [
        PlanetParams { ring: 1.5, ..ok },
        PlanetParams {
            ring_inner: 0.5,
            ..ok
        },
        PlanetParams {
            ring_outer: 9.0,
            ..ok
        },
        PlanetParams {
            ring_outer: 1.45,
            ..ok
        },
        PlanetParams {
            ring_color: [2.0, 0.0, 0.0],
            ..ok
        },
        PlanetParams {
            ring: f32::NAN,
            ..ok
        },
    ] {
        assert!(bad.validate().is_err(), "{bad:?}");
    }
}

fn moon(seed: u64) -> PlanetParams {
    PlanetParams::new(PlanetKind::Moon, seed)
}

fn directions() -> impl Iterator<Item = [f32; 3]> {
    (0..40).flat_map(|i| {
        (0..40).map(move |j| {
            let (lat, lon) = (
                -1.4 + 2.8 * i as f32 / 39.0,
                std::f32::consts::TAU * j as f32 / 40.0,
            );
            [lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin()]
        })
    })
}

#[test]
fn a_moon_is_cratered_bounded_and_deterministic() {
    let planet = moon(8);
    assert!(planet.validate().is_ok());
    assert_eq!(planet.kind.shader_code(), 4);
    assert!(!PlanetKind::Moon.has_clouds() && PlanetKind::Moon.has_ground());
    assert_eq!(planet.atmosphere, 0.0, "airless");
    let heights: Vec<f32> = directions()
        .map(|d| {
            let s = planet_surface(&planet, d);
            assert!(s.albedo.iter().all(|c| (0.0..=1.0).contains(c)), "{s:?}");
            assert!((0.0..=1.0).contains(&s.height) && s.city == 0.0);
            assert_eq!(planet_surface(&planet, d), s, "deterministic");
            s.height
        })
        .collect();
    let mean = heights.iter().sum::<f32>() / heights.len() as f32;
    let spread =
        (heights.iter().map(|h| (h - mean).powi(2)).sum::<f32>() / heights.len() as f32).sqrt();
    assert!(spread > 0.05, "craters make relief: {spread}");
}

#[test]
fn moons_differ_by_seed_and_the_plains_grow_with_the_setting() {
    let differ = directions()
        .filter(|&d| planet_surface(&moon(1), d).albedo != planet_surface(&moon(2), d).albedo)
        .count();
    assert!(differ > 800, "{differ}");
    let darkness = |coverage: f32| {
        let planet = PlanetParams {
            coverage,
            ..moon(8)
        };
        directions()
            .map(|d| planet_surface(&planet, d).albedo.iter().sum::<f32>())
            .sum::<f32>()
    };
    assert!(darkness(0.0) > darkness(0.5) && darkness(0.5) > darkness(1.0));
    // A moon rerolls into a valid moon.
    let mut planet = moon(5);
    for _ in 0..20 {
        planet = planet.reroll();
        assert!(planet.validate().is_ok() && planet.kind == PlanetKind::Moon);
    }
}
