//! Ambient occlusion parameters.

use space3d_spacekit::{AUTO_AO_RADIUS_FACTOR, AoError, AoParams, MAX_AO_INTENSITY};

#[test]
fn the_default_is_valid_and_off() {
    let p = AoParams::default();
    assert!(!p.enabled);
    assert_eq!(p.validate(), Ok(()));
}

#[test]
fn every_out_of_range_field_is_refused_by_name() {
    let bad = |f: fn(&mut AoParams)| {
        let mut p = AoParams::default();
        f(&mut p);
        p.validate()
    };
    assert_eq!(bad(|p| p.radius = -1.0), Err(AoError::OutOfRange("radius")));
    assert_eq!(bad(|p| p.radius = 1e-6), Err(AoError::OutOfRange("radius")));
    assert_eq!(
        bad(|p| p.radius = f32::INFINITY),
        Err(AoError::OutOfRange("radius"))
    );
    assert_eq!(
        bad(|p| p.intensity = MAX_AO_INTENSITY + 1.0),
        Err(AoError::OutOfRange("intensity"))
    );
    assert_eq!(
        bad(|p| p.intensity = f32::NAN),
        Err(AoError::OutOfRange("intensity"))
    );
    assert_eq!(bad(|p| p.quality = 0), Err(AoError::OutOfRange("quality")));
    assert_eq!(bad(|p| p.quality = 4), Err(AoError::OutOfRange("quality")));
}

#[test]
fn the_radius_follows_the_zoom_unless_set() {
    let auto = AoParams::default();
    assert_eq!(auto.reach(20.0), 20.0 * AUTO_AO_RADIUS_FACTOR);
    let fixed = AoParams {
        radius: 2.5,
        ..auto
    };
    assert_eq!(fixed.reach(20.0), 2.5);
}
