//! Shadow parameters and the cascade split scheme.

use space3d_spacekit::{
    AUTO_DISTANCE_FACTOR, MAX_CASCADES, SHADOW_RESOLUTIONS, ShadowError, ShadowParams,
    cascade_splits,
};

#[test]
fn the_default_is_valid_and_off() {
    let p = ShadowParams::default();
    assert!(!p.enabled);
    assert_eq!(p.validate(), Ok(()));
}

#[test]
fn every_out_of_range_field_is_refused_by_name() {
    let bad = |f: fn(&mut ShadowParams)| {
        let mut p = ShadowParams::default();
        f(&mut p);
        p.validate()
    };
    assert_eq!(
        bad(|p| p.resolution = 1000),
        Err(ShadowError::OutOfRange("resolution"))
    );
    assert_eq!(
        bad(|p| p.cascades = 0),
        Err(ShadowError::OutOfRange("cascades"))
    );
    assert_eq!(
        bad(|p| p.cascades = 5),
        Err(ShadowError::OutOfRange("cascades"))
    );
    assert_eq!(
        bad(|p| p.distance = -1.0),
        Err(ShadowError::OutOfRange("distance"))
    );
    assert_eq!(
        bad(|p| p.distance = 0.01),
        Err(ShadowError::OutOfRange("distance"))
    );
    assert_eq!(
        bad(|p| p.strength = 1.5),
        Err(ShadowError::OutOfRange("strength"))
    );
    assert_eq!(
        bad(|p| p.softness = f32::NAN),
        Err(ShadowError::OutOfRange("softness"))
    );
    assert_eq!(bad(|p| p.bias = 9.0), Err(ShadowError::OutOfRange("bias")));
    for resolution in SHADOW_RESOLUTIONS {
        let p = ShadowParams {
            resolution,
            ..ShadowParams::default()
        };
        assert_eq!(p.validate(), Ok(()));
    }
}

#[test]
fn the_reach_follows_the_zoom_unless_set() {
    let auto = ShadowParams::default();
    assert_eq!(auto.reach(10.0), 10.0 * AUTO_DISTANCE_FACTOR);
    let fixed = ShadowParams {
        distance: 250.0,
        ..auto
    };
    assert_eq!(fixed.reach(10.0), 250.0);
}

#[test]
fn splits_grow_and_end_exactly_at_the_far_plane() {
    for count in 1..=MAX_CASCADES as u32 {
        let s = cascade_splits(0.1, 400.0, count);
        let used = &s[..count as usize];
        assert!(used.windows(2).all(|w| w[0] < w[1]), "{count}: {s:?}");
        assert_eq!(used[count as usize - 1], 400.0);
        assert!(used[0] > 0.1);
        // Unused entries repeat the far plane.
        assert!(s[count as usize..].iter().all(|&v| v == 400.0));
    }
}

#[test]
fn near_slices_are_finer_than_far_ones() {
    let s = cascade_splits(0.1, 800.0, 4);
    let widths = [s[0] - 0.1, s[1] - s[0], s[2] - s[1], s[3] - s[2]];
    assert!(widths.windows(2).all(|w| w[0] < w[1]), "{widths:?}");
}

#[test]
fn degenerate_ranges_still_give_increasing_finite_splits() {
    for (near, far) in [(1.0, 1.0), (5.0, 1.0), (0.0, 10.0), (1e-9, 1e12)] {
        let s = cascade_splits(near, far, 4);
        assert!(
            s.iter().all(|v| v.is_finite() && *v > 0.0),
            "{near} {far}: {s:?}"
        );
        assert!(s.windows(2).all(|w| w[0] <= w[1]), "{near} {far}: {s:?}");
    }
}
