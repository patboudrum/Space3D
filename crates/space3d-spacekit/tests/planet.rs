//! The planet parameters and the CPU reference of the surface.

use space3d_spacekit::{PlanetError, PlanetKind, PlanetParams, planet_surface};

/// Directions spread over the sphere (a Fibonacci spiral).
fn directions(n: usize) -> Vec<[f32; 3]> {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let r = (1.0 - y * y).sqrt();
            [
                r * (golden * i as f32).cos(),
                y,
                r * (golden * i as f32).sin(),
            ]
        })
        .collect()
}

fn mean_colour(planet: &PlanetParams) -> [f32; 3] {
    let dirs = directions(400);
    let mut sum = [0.0; 3];
    for d in &dirs {
        let a = planet_surface(planet, *d).albedo;
        (0..3).for_each(|k| sum[k] += a[k] / dirs.len() as f32);
    }
    sum
}

#[test]
fn kinds_have_stable_ids_and_valid_defaults() {
    for kind in PlanetKind::ALL {
        assert_eq!(PlanetKind::from_id(kind.id()), Some(kind));
        assert!(kind.shader_code() >= 1, "0 means 'not a planet'");
        PlanetParams::new(kind, 1).validate().unwrap();
    }
    assert_eq!(PlanetKind::from_id("star"), None);
}

#[test]
fn every_bound_is_named_and_checked() {
    let base = PlanetParams::new(PlanetKind::Terrestrial, 1);
    let bad = [
        ("scale", PlanetParams { scale: 0.1, ..base }),
        (
            "scale",
            PlanetParams {
                scale: f32::NAN,
                ..base
            },
        ),
        (
            "relief",
            PlanetParams {
                relief: 1.5,
                ..base
            },
        ),
        (
            "coverage",
            PlanetParams {
                coverage: -0.1,
                ..base
            },
        ),
        (
            "caps",
            PlanetParams {
                caps: f32::INFINITY,
                ..base
            },
        ),
        (
            "palette",
            PlanetParams {
                palette: [[2.0, 0.0, 0.0]; 3],
                ..base
            },
        ),
    ];
    for (name, planet) in bad {
        assert_eq!(planet.validate(), Err(PlanetError::OutOfRange(name)));
    }
}

#[test]
fn the_surface_is_deterministic_and_in_range_for_every_kind() {
    for kind in PlanetKind::ALL {
        for seed in [0, 1, 7, u64::MAX] {
            let planet = PlanetParams::new(kind, seed);
            for d in directions(200) {
                let a = planet_surface(&planet, d);
                assert_eq!(a, planet_surface(&planet, d), "same inputs, same surface");
                assert!(
                    a.albedo.iter().all(|c| (0.0..=1.0).contains(c)),
                    "{kind:?} {a:?}"
                );
                assert!((0.0..=1.0).contains(&a.roughness));
                assert!((0.0..=1.0).contains(&a.height), "{kind:?} {a:?}");
            }
        }
    }
}

#[test]
fn another_seed_gives_another_planet() {
    for kind in PlanetKind::ALL {
        let (a, b) = (PlanetParams::new(kind, 1), PlanetParams::new(kind, 2));
        let differing = directions(200)
            .into_iter()
            .filter(|&d| planet_surface(&a, d) != planet_surface(&b, d))
            .count();
        assert!(
            differing > 150,
            "{kind:?}: {differing} of 200 points differ"
        );
    }
}

#[test]
fn oceans_follow_coverage_and_are_smooth_and_glossy() {
    let base = PlanetParams {
        caps: 0.0,
        ..PlanetParams::new(PlanetKind::Terrestrial, 3)
    };
    let sea = |coverage| {
        let planet = PlanetParams { coverage, ..base };
        let dirs = directions(600);
        let wet = dirs
            .iter()
            .filter(|&&d| planet_surface(&planet, d).height == 0.0)
            .count();
        wet as f32 / dirs.len() as f32
    };
    let (dry, wet) = (sea(0.0), sea(1.0));
    assert!(dry < 0.45 && wet > 0.7 && wet > dry + 0.3, "{dry} {wet}");
    let planet = PlanetParams {
        coverage: 1.0,
        ..base
    };
    let ocean = directions(600)
        .into_iter()
        .map(|d| planet_surface(&planet, d))
        .find(|s| s.height == 0.0)
        .expect("a sea exists");
    assert!(ocean.roughness < 0.2, "the sea is glossy");
}

#[test]
fn polar_caps_are_white_and_grow_with_the_setting() {
    let base = PlanetParams::new(PlanetKind::Terrestrial, 3);
    let white = |caps| {
        let planet = PlanetParams { caps, ..base };
        directions(600)
            .into_iter()
            .filter(|&d| {
                let a = planet_surface(&planet, d).albedo;
                a.iter().all(|&c| c > 0.8)
            })
            .count()
    };
    assert_eq!(white(0.0), 0, "no caps, no snow at the poles");
    assert!(white(1.0) > white(0.3) && white(0.3) > 10);
    let polar = planet_surface(&PlanetParams { caps: 1.0, ..base }, [0.0, 1.0, 0.0]);
    assert!(polar.albedo.iter().all(|&c| c > 0.8), "{polar:?}");
}

#[test]
fn a_gas_giant_is_banded_by_latitude() {
    let planet = PlanetParams {
        relief: 0.0,
        coverage: 0.0,
        ..PlanetParams::new(PlanetKind::Gas, 4)
    };
    // Without turbulence the colour only depends on latitude (and a small tone variation); the
    // light band is far greener than the dark one: walking from pole to pole crosses several bands.
    let samples: Vec<f32> = (0..200)
        .map(|i| {
            let y = -1.0 + 2.0 * (i as f32 + 0.5) / 200.0;
            let a = planet_surface(&planet, [(1.0 - y * y).sqrt(), y, 0.0]).albedo;
            a[1]
        })
        .collect();
    let crossings = samples
        .windows(2)
        .filter(|w| (w[0] - 0.4) * (w[1] - 0.4) < 0.0)
        .count();
    assert!(crossings >= 3, "{crossings} band edges from pole to pole");
    assert!(
        planet_surface(&planet, [1.0, 0.0, 0.0]).height == 0.0,
        "no relief on gas"
    );
}

#[test]
fn ice_has_cracks_only_when_asked() {
    let base = PlanetParams::new(PlanetKind::Ice, 9);
    let cracked = |coverage| {
        let planet = PlanetParams { coverage, ..base };
        directions(1500)
            .into_iter()
            .filter(|&d| {
                planet_surface(&planet, d).albedo[2] < 0.75
                    && planet_surface(&planet, d).albedo[0] < 0.45
            })
            .count()
    };
    assert_eq!(cracked(0.0), 0);
    assert!(cracked(1.0) > 5, "{} cracked samples", cracked(1.0));
}

#[test]
fn reroll_is_deterministic_keeps_the_settings_and_changes_seed_and_colours() {
    for kind in PlanetKind::ALL {
        let planet = PlanetParams {
            scale: 3.5,
            coverage: 0.7,
            ..PlanetParams::new(kind, 42)
        };
        let next = planet.reroll();
        assert_eq!(next, planet.reroll(), "deterministic");
        next.validate().unwrap();
        assert_ne!(next.seed, planet.seed);
        assert_ne!(next.palette, planet.palette);
        assert_eq!((next.kind, next.scale, next.coverage), (kind, 3.5, 0.7));
        // Twenty successive re-rolls stay valid and distinct.
        let mut seen = vec![planet.seed];
        let mut current = planet;
        for _ in 0..20 {
            current = current.reroll();
            current.validate().unwrap();
            assert!(!seen.contains(&current.seed));
            seen.push(current.seed);
        }
    }
}

#[test]
fn the_palette_drives_the_colour() {
    let red = PlanetParams {
        palette: [[0.9, 0.05, 0.05]; 3],
        ..PlanetParams::new(PlanetKind::Gas, 1)
    };
    let [r, g, b] = mean_colour(&red);
    assert!(r > 3.0 * g && r > 3.0 * b, "{r} {g} {b}");
}
