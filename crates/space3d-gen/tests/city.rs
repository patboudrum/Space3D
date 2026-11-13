//! City layout (P3.7): deterministic, bounded, downtown taller than the edge, 100k+ buildings.

use space3d_gen::{CityParams, GenError, MAX_PLACEMENTS, Placement, city_layout};

fn params() -> CityParams {
    CityParams::default()
}

#[test]
fn same_seed_same_city_bit_for_bit() {
    let a = city_layout(&params(), 7).unwrap();
    let b = city_layout(&params(), 7).unwrap();
    assert_eq!(a, b);
    assert_ne!(a, city_layout(&params(), 8).unwrap(), "seed matters");
}

#[test]
fn a_block_does_not_depend_on_the_size_of_the_city() {
    // Block (0, 0) of a 1-block city and the first block of a 3-block one share their stream:
    // the layout of a block is a function of (seed, block index) only.
    let small = CityParams {
        blocks: 1,
        vacancy: 0.0,
        ..params()
    };
    let one = city_layout(&small, 3).unwrap();
    assert_eq!(one.len(), 4);
    let first = city_layout(
        &CityParams {
            blocks: 3,
            vacancy: 0.0,
            ..params()
        },
        3,
    )
    .unwrap();
    // Same random draws => same turns and variants rank inputs (positions differ by the offset).
    assert_eq!(one[0].yaw, first[0].yaw);
}

#[test]
fn a_big_city_has_over_100k_buildings() {
    let big = CityParams {
        blocks: 170,
        ..params()
    };
    let city = city_layout(&big, 1).unwrap();
    assert!(city.len() > 100_000, "{} buildings", city.len());
    assert!(city.len() as u64 <= big.lot_count());
}

#[test]
fn buildings_stay_inside_their_lot_and_the_city() {
    let p = params();
    let half = p.extent() * 0.5;
    for b in city_layout(&p, 11).unwrap() {
        assert!(b.position.iter().all(|c| c.abs() <= half));
        let footprint = b.scale[0] * p.prototype_width;
        assert!(footprint <= p.lot_size + 1e-9, "footprint {footprint}");
        assert_eq!(b.scale[0], b.scale[2]);
        let h = b.height(p.prototype_height);
        assert!(h >= p.min_height - 1e-9 && h <= p.max_height + 1e-9, "{h}");
        assert!(b.variant < p.variants);
    }
}

#[test]
fn no_two_buildings_overlap() {
    // Every building is smaller than its lot, lots are on a regular grid: no two centres closer
    // than a lot side.
    let p = CityParams {
        blocks: 12,
        ..params()
    };
    let mut cells: Vec<(i64, i64)> = city_layout(&p, 5)
        .unwrap()
        .iter()
        .map(|b| {
            (
                (b.position[0] / 1e-3).round() as i64,
                (b.position[1] / 1e-3).round() as i64,
            )
        })
        .collect();
    let n = cells.len();
    cells.sort_unstable();
    cells.dedup();
    assert_eq!(cells.len(), n, "two buildings on the same spot");
}

#[test]
fn downtown_is_taller_than_the_edge_and_uses_higher_variants() {
    let p = CityParams {
        blocks: 60,
        vacancy: 0.0,
        ..params()
    };
    let city = city_layout(&p, 2).unwrap();
    let mean = |select: &dyn Fn(&Placement) -> bool, f: &dyn Fn(&Placement) -> f64| {
        let xs: Vec<f64> = city.iter().filter(|b| select(b)).map(f).collect();
        xs.iter().sum::<f64>() / xs.len() as f64
    };
    let r = |b: &Placement| b.position[0].hypot(b.position[1]);
    let radius = p.extent() * 0.5;
    let centre = |b: &Placement| r(b) < radius * 0.25;
    let edge = |b: &Placement| r(b) > radius * 0.8;
    let h = |b: &Placement| b.height(p.prototype_height);
    let v = |b: &Placement| f64::from(b.variant);
    assert!(mean(&centre, &h) > 2.0 * mean(&edge, &h));
    assert!(mean(&centre, &v) > mean(&edge, &v) + 1.0);
    // Every variant is used somewhere.
    for variant in 0..p.variants {
        assert!(
            city.iter().any(|b| b.variant == variant),
            "variant {variant}"
        );
    }
}

#[test]
fn vacancy_empties_lots() {
    let full = CityParams {
        vacancy: 0.0,
        ..params()
    };
    let half = CityParams {
        vacancy: 0.5,
        ..params()
    };
    assert_eq!(
        city_layout(&full, 1).unwrap().len() as u64,
        full.lot_count()
    );
    let n = city_layout(&half, 1).unwrap().len() as f64;
    let expected = half.lot_count() as f64 * 0.5;
    assert!((n - expected).abs() < expected * 0.1, "{n} vs {expected}");
}

#[test]
fn invalid_parameters_are_refused_not_panicked() {
    let bad = |p: CityParams| city_layout(&p, 1).unwrap_err();
    for p in [
        CityParams {
            blocks: 0,
            ..params()
        },
        CityParams {
            blocks: 513,
            ..params()
        },
        CityParams {
            lots: 0,
            ..params()
        },
        CityParams {
            variants: 0,
            ..params()
        },
        CityParams {
            lot_size: f64::NAN,
            ..params()
        },
        CityParams {
            street_width: -1.0,
            ..params()
        },
        CityParams {
            max_height: 1.0,
            ..params()
        },
        CityParams {
            vacancy: 0.9,
            ..params()
        },
    ] {
        assert!(matches!(bad(p), GenError::Recipe(_)));
    }
    let huge = CityParams {
        blocks: 512,
        lots: 4,
        ..params()
    };
    assert!(matches!(
        city_layout(&huge, 1),
        Err(GenError::TooManyParts {
            max: MAX_PLACEMENTS,
            ..
        })
    ));
}

#[test]
fn single_block_city_is_valid() {
    let p = CityParams {
        blocks: 1,
        lots: 1,
        vacancy: 0.0,
        ..params()
    };
    let city = city_layout(&p, 1).unwrap();
    assert_eq!(city.len(), 1);
    assert_eq!(city[0].position, [0.0, 0.0]);
}

#[test]
fn serde_round_trip() {
    let p = params();
    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<CityParams>(&json).unwrap(), p);
}
