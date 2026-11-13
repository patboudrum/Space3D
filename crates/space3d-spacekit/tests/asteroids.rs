//! Asteroid fields (P4.5): deterministic layouts inside their shape, and lumpy rocks whose levels
//! of detail share a silhouette.

use space3d_spacekit::{
    FieldError, FieldParams, FieldShape, MAX_ROCKS, asteroid_layout, rock_geometry, rock_radius,
};

fn bits(rocks: &[space3d_spacekit::RockPlacement]) -> Vec<[u64; 3]> {
    rocks.iter().map(|r| r.position.map(f64::to_bits)).collect()
}

fn cloud() -> FieldParams {
    FieldParams {
        shape: FieldShape::Cloud,
        count: 4_000,
        ..FieldParams::default()
    }
}

#[test]
fn a_layout_is_deterministic_and_the_seed_changes_it() {
    let params = FieldParams::default();
    let a = asteroid_layout(&params, 7).unwrap();
    let b = asteroid_layout(&params, 7).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.len(), params.count as usize);
    assert_ne!(bits(&a), bits(&asteroid_layout(&params, 8).unwrap()));
}

#[test]
fn a_rock_does_not_depend_on_how_many_others_there_are() {
    let few = asteroid_layout(
        &FieldParams {
            count: 10,
            ..FieldParams::default()
        },
        3,
    )
    .unwrap();
    let many = asteroid_layout(
        &FieldParams {
            count: 500,
            ..FieldParams::default()
        },
        3,
    )
    .unwrap();
    assert_eq!(
        few[..],
        many[..10],
        "adding rocks keeps the first ones in place"
    );
}

#[test]
fn a_belt_lies_between_its_radii_and_close_to_its_plane() {
    let params = FieldParams {
        count: 20_000,
        radius: 500.0,
        inner: 0.5,
        thickness: 0.2,
        ..FieldParams::default()
    };
    let rocks = asteroid_layout(&params, 1).unwrap();
    let half = (500.0 - 250.0) * 0.2 * 0.5;
    for r in &rocks {
        let flat = (r.position[0].powi(2) + r.position[2].powi(2)).sqrt();
        assert!(
            (250.0 - 1e-6..=500.0 + 1e-6).contains(&flat),
            "radius {flat}"
        );
        assert!(
            r.position[1].abs() <= half + 1e-9,
            "height {}",
            r.position[1]
        );
    }
    // Both halves of the ring are used, all the way round.
    let east = rocks.iter().filter(|r| r.position[0] > 0.0).count();
    assert!((8_000..12_000).contains(&east), "{east}");
}

#[test]
fn a_cloud_stays_in_its_ball_and_flattens() {
    let round = asteroid_layout(&cloud(), 2).unwrap();
    let flat = asteroid_layout(
        &FieldParams {
            thickness: 1.0,
            ..cloud()
        },
        2,
    )
    .unwrap();
    let height = |rocks: &[space3d_spacekit::RockPlacement]| {
        rocks.iter().map(|r| r.position[1].abs()).sum::<f64>() / rocks.len() as f64
    };
    for r in &round {
        let d = r.position.iter().map(|c| c * c).sum::<f64>().sqrt();
        assert!(d <= 400.0 + 1e-6, "{d}");
    }
    assert!(height(&flat) < 0.3 * height(&round));
}

#[test]
fn sizes_variants_and_orientations_are_valid() {
    let params = FieldParams {
        count: 5_000,
        min_size: 1.0,
        max_size: 8.0,
        elongation: 0.0,
        variants: 4,
        ..FieldParams::default()
    };
    let rocks = asteroid_layout(&params, 5).unwrap();
    let mut seen = [0usize; 4];
    for r in &rocks {
        seen[r.variant as usize] += 1;
        let q = r.rotation.map(f64::from);
        let norm = q.iter().map(|c| c * c).sum::<f64>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5, "unit quaternion: {norm}");
        // Round rocks (no elongation) are never smaller or bigger than asked.
        assert!(
            r.scale[0] >= 1.0 - 1e-6 && r.scale[0] <= 8.0 + 1e-5,
            "{:?}",
            r.scale
        );
    }
    assert!(
        seen.iter().all(|&n| n > 800),
        "every model is used: {seen:?}"
    );
    // Many small rocks and few big ones.
    let small = rocks.iter().filter(|r| r.scale[0] < 2.0).count();
    let big = rocks.iter().filter(|r| r.scale[0] > 5.0).count();
    assert!(small > 3 * big, "{small} small, {big} big");
}

#[test]
fn elongation_stretches_the_rocks() {
    let mean_stretch = |elongation| {
        let rocks = asteroid_layout(
            &FieldParams {
                elongation,
                min_size: 1.0,
                max_size: 1.001,
                ..FieldParams::default()
            },
            9,
        )
        .unwrap();
        rocks
            .iter()
            .map(|r| r.scale[0].max(r.scale[2]) / r.scale[0].min(r.scale[2]))
            .sum::<f32>()
            / rocks.len() as f32
    };
    assert!(mean_stretch(1.0) > mean_stretch(0.0) + 0.2);
}

#[test]
fn clumping_makes_the_density_uneven() {
    // Count the rocks of a coarse grid: uneven density = larger spread between cells.
    let spread = |clumping| {
        let rocks = asteroid_layout(
            &FieldParams {
                clumping,
                ..cloud()
            },
            4,
        )
        .unwrap();
        let mut cells = [0f64; 6 * 6 * 6];
        for r in &rocks {
            let cell = r
                .position
                .map(|c| (((c / 400.0 + 1.0) * 3.0) as usize).min(5));
            cells[cell[0] + 6 * cell[1] + 36 * cell[2]] += 1.0;
        }
        let mean = cells.iter().sum::<f64>() / cells.len() as f64;
        cells.iter().map(|c| (c - mean).powi(2)).sum::<f64>() / cells.len() as f64
    };
    // Cells off the ball are empty in both cases, so compare the two spreads to each other.
    assert!(
        spread(1.0) > 1.15 * spread(0.0),
        "{} vs {}",
        spread(1.0),
        spread(0.0)
    );
}

#[test]
fn bad_parameters_are_refused() {
    let bad = [
        FieldParams {
            count: 0,
            ..FieldParams::default()
        },
        FieldParams {
            count: MAX_ROCKS + 1,
            ..FieldParams::default()
        },
        FieldParams {
            variants: 0,
            ..FieldParams::default()
        },
        FieldParams {
            radius: f64::NAN,
            ..FieldParams::default()
        },
        FieldParams {
            inner: 1.0,
            ..FieldParams::default()
        },
        FieldParams {
            min_size: 5.0,
            max_size: 1.0,
            ..FieldParams::default()
        },
    ];
    for params in bad {
        assert!(
            matches!(asteroid_layout(&params, 0), Err(FieldError::OutOfRange(_))),
            "{params:?}"
        );
    }
    assert!(FieldParams::default().validate().is_ok());
}

#[test]
fn shape_ids_round_trip() {
    for shape in FieldShape::ALL {
        assert_eq!(FieldShape::from_id(shape.id()), Some(shape));
    }
    assert_eq!(FieldShape::from_id("ring"), None);
}

#[test]
fn rocks_are_closed_deterministic_and_lumpy() {
    for (detail, triangles) in [(0, 20), (1, 80), (2, 320), (3, 1_280), (4, 5_120)] {
        let rock = rock_geometry(1, 0.6, detail);
        assert_eq!(rock.triangles.len(), triangles);
        // Euler: V - E + F = 2 with E = 3F / 2 on a closed triangle mesh.
        assert_eq!(
            rock.positions.len() as i64 - triangles as i64 / 2,
            2,
            "closed sphere at detail {detail}"
        );
        assert!(rock.positions.iter().flatten().all(|c| c.is_finite()));
    }
    assert_eq!(rock_geometry(1, 0.6, 3), rock_geometry(1, 0.6, 3));
    assert_ne!(rock_geometry(1, 0.6, 3), rock_geometry(2, 0.6, 3));
    assert_eq!(
        rock_geometry(1, 0.6, 9).triangles.len(),
        5_120,
        "detail is clamped"
    );
    let radii: Vec<f64> = rock_geometry(1, 1.0, 3)
        .positions
        .iter()
        .map(|p| p.iter().map(|c| c * c).sum::<f64>().sqrt())
        .collect();
    let (lo, hi) = radii
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), &r| (l.min(r), h.max(r)));
    assert!(hi - lo > 0.3, "lumpy: {lo}..{hi}");
    assert!(lo > 0.3 && hi < 1.9, "bounded: {lo}..{hi}");
    for p in &rock_geometry(1, 0.0, 2).positions {
        let r = p.iter().map(|c| c * c).sum::<f64>().sqrt();
        assert!((r - 1.0).abs() < 1e-6, "no roughness = a sphere: {r}");
    }
}

#[test]
fn coarser_levels_are_made_of_vertices_of_the_finer_ones() {
    let fine = rock_geometry(11, 0.8, 3);
    let coarse = rock_geometry(11, 0.8, 1);
    for c in &coarse.positions {
        assert!(
            fine.positions.iter().any(|f| f == c),
            "vertex {c:?} missing from the fine level"
        );
    }
    assert_eq!(
        rock_radius(11, 0.8, [0.0, 1.0, 0.0]),
        rock_radius(11, 0.8, [0.0, 1.0, 0.0])
    );
}
