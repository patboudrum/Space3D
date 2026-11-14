//! Post-processing parameters.

use space3d_spacekit::{MAX_BLOOM_INTENSITY, MAX_TAA_FEEDBACK, PostError, PostParams, taa_jitter};

#[test]
fn the_default_is_valid_and_off() {
    let p = PostParams::default();
    assert!(!p.bloom && !p.taa);
    assert_eq!(p.validate(), Ok(()));
}

#[test]
fn every_out_of_range_field_is_refused_by_name() {
    let bad = |f: fn(&mut PostParams)| {
        let mut p = PostParams::default();
        f(&mut p);
        p.validate()
    };
    let name = |n| Err(PostError::OutOfRange(n));
    assert_eq!(bad(|p| p.bloom_threshold = -0.1), name("bloom_threshold"));
    assert_eq!(bad(|p| p.bloom_threshold = 1.5), name("bloom_threshold"));
    assert_eq!(
        bad(|p| p.bloom_threshold = f32::NAN),
        name("bloom_threshold")
    );
    assert_eq!(
        bad(|p| p.bloom_intensity = MAX_BLOOM_INTENSITY + 1.0),
        name("bloom_intensity")
    );
    assert_eq!(bad(|p| p.bloom_radius = 2.0), name("bloom_radius"));
    assert_eq!(
        bad(|p| p.bloom_radius = f32::INFINITY),
        name("bloom_radius")
    );
    assert_eq!(bad(|p| p.taa_feedback = 1.0), name("taa_feedback"));
    assert_eq!(bad(|p| p.taa_feedback = -0.5), name("taa_feedback"));
    let edge = PostParams {
        bloom_threshold: 1.0,
        bloom_intensity: MAX_BLOOM_INTENSITY,
        bloom_radius: 1.0,
        taa_feedback: MAX_TAA_FEEDBACK,
        ..PostParams::default()
    };
    assert_eq!(edge.validate(), Ok(()));
}

#[test]
fn the_bloom_spread_grows_with_the_radius_and_stays_below_one() {
    let at = |r| {
        PostParams {
            bloom_radius: r,
            ..PostParams::default()
        }
        .bloom_spread()
    };
    assert!(at(0.0) < at(0.5) && at(0.5) < at(1.0));
    assert!(at(0.0) > 0.0 && at(1.0) < 1.0);
}

#[test]
fn the_jitter_cycles_through_eight_distinct_positions_inside_the_pixel() {
    let positions: Vec<[f32; 2]> = (0..8).map(taa_jitter).collect();
    for p in &positions {
        assert!(p.iter().all(|v| (-0.5..0.5).contains(v)), "{p:?}");
    }
    for (i, a) in positions.iter().enumerate() {
        for b in &positions[i + 1..] {
            assert_ne!(a, b);
        }
    }
    assert_eq!(taa_jitter(3), taa_jitter(11), "the cycle repeats");
    // The sequence is centred: no drift of the picture.
    let mean = positions
        .iter()
        .fold([0.0f32; 2], |s, p| [s[0] + p[0] / 8.0, s[1] + p[1] / 8.0]);
    assert!(mean.iter().all(|m| m.abs() < 0.1), "{mean:?}");
}
