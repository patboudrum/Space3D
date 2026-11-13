//! The planet parameters and the CPU reference of the surface.

use space3d_spacekit::{
    PlanetError, PlanetKind, PlanetParams, atmosphere_shell, cloud_density, planet_surface,
};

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

fn coverage_of(planet: &PlanetParams) -> f32 {
    let dirs = directions(600);
    dirs.iter().map(|d| cloud_density(planet, *d)).sum::<f32>() / dirs.len() as f32
}

#[test]
fn clouds_are_bounded_deterministic_and_follow_the_setting() {
    let base = PlanetParams::new(PlanetKind::Terrestrial, 3);
    let with = |clouds| PlanetParams { clouds, ..base };
    for d in directions(200) {
        let c = cloud_density(&with(0.7), d);
        assert!((0.0..=1.0).contains(&c));
        assert_eq!(c.to_bits(), cloud_density(&with(0.7), d).to_bits());
        assert_eq!(cloud_density(&with(0.0), d), 0.0, "no clouds at 0");
    }
    let (few, some, many) = (
        coverage_of(&with(0.2)),
        coverage_of(&with(0.5)),
        coverage_of(&with(0.9)),
    );
    assert!(
        few < some && some < many,
        "coverage grows: {few} {some} {many}"
    );
    assert!(few > 0.02 && many > 0.5 && many < 0.98, "{few} {many}");
    let other_seed = PlanetParams {
        seed: 4,
        ..with(0.5)
    };
    let differs = directions(100)
        .iter()
        .any(|d| (cloud_density(&with(0.5), *d) - cloud_density(&other_seed, *d)).abs() > 0.2);
    assert!(differs, "another seed, other clouds");
}

#[test]
fn gas_giants_have_no_clouds_but_ice_planets_do() {
    let gas = PlanetParams {
        clouds: 1.0,
        ..PlanetParams::new(PlanetKind::Gas, 3)
    };
    assert_eq!(coverage_of(&gas), 0.0);
    let ice = PlanetParams {
        clouds: 0.8,
        ..PlanetParams::new(PlanetKind::Ice, 3)
    };
    assert!(coverage_of(&ice) > 0.2);
}

#[test]
fn cities_are_on_land_and_follow_the_setting() {
    let earth = PlanetParams {
        city_lights: 1.0,
        ..PlanetParams::new(PlanetKind::Terrestrial, 8)
    };
    let dirs = directions(3000);
    let cities: Vec<_> = dirs
        .iter()
        .map(|d| (d, planet_surface(&earth, *d)))
        .filter(|(_, s)| s.city > 0.05)
        .collect();
    assert!(cities.len() > 20, "some cities: {}", cities.len());
    assert!(cities.len() < dirs.len() / 2, "not everywhere");
    for (d, s) in &cities {
        assert!(s.city <= 1.0);
        assert!(
            s.roughness > 0.28,
            "cities are on land, not at sea: {d:?} {s:?}"
        );
        assert!(d[1].abs() < 0.95, "not on the polar ice");
    }
    let total = |planet: &PlanetParams| -> f32 {
        dirs.iter().map(|d| planet_surface(planet, *d).city).sum()
    };
    let dim = PlanetParams {
        city_lights: 0.4,
        ..earth
    };
    assert!(total(&dim) < total(&earth) * 0.5);
    let none = PlanetParams {
        city_lights: 0.0,
        ..earth
    };
    assert_eq!(total(&none), 0.0);
    for kind in [PlanetKind::Gas, PlanetKind::Ice] {
        let other = PlanetParams {
            city_lights: 1.0,
            ..PlanetParams::new(kind, 8)
        };
        assert_eq!(total(&other), 0.0, "{kind:?} has no cities");
    }
}

#[test]
fn the_atmosphere_shell_grows_with_the_setting_and_is_checked() {
    assert_eq!(atmosphere_shell(0.0), 1.0, "no atmosphere, no shell");
    let (thin, thick) = (atmosphere_shell(0.1), atmosphere_shell(1.0));
    assert!(1.0 < thin && thin < thick && thick < 1.3);
    let base = PlanetParams::new(PlanetKind::Terrestrial, 1);
    for (name, bad) in [
        (
            "atmosphere",
            PlanetParams {
                atmosphere: 1.2,
                ..base
            },
        ),
        (
            "clouds",
            PlanetParams {
                clouds: -0.1,
                ..base
            },
        ),
        (
            "city_lights",
            PlanetParams {
                city_lights: f32::NAN,
                ..base
            },
        ),
        (
            "atmosphere_color",
            PlanetParams {
                atmosphere_color: [0.1, 2.0, 0.1],
                ..base
            },
        ),
    ] {
        assert_eq!(bad.validate(), Err(PlanetError::OutOfRange(name)));
    }
    for kind in PlanetKind::ALL {
        let p = PlanetParams::new(kind, 1);
        // A moon is airless; every other kind has some air.
        assert_eq!(p.atmosphere > 0.0, kind != PlanetKind::Moon, "{kind:?}");
        assert_eq!(p.reroll().atmosphere, p.atmosphere, "re-roll keeps it");
    }
}
