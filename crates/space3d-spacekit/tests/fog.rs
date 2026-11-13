//! Fog: ranges, defaults and the closed-form optical depth the renderer mirrors.

use space3d_spacekit::{FogParams, VISIBILITY_RANGE};

fn on() -> FogParams {
    FogParams {
        enabled: true,
        ..FogParams::default()
    }
}

#[test]
fn the_default_fog_is_valid_and_off() {
    let fog = FogParams::default();
    fog.validate().unwrap();
    assert!(!fog.enabled);
    assert_eq!(fog.rays, 0.0, "light shafts are opt-in");
    assert_eq!(fog.optical_depth(1.0, 0.0, 1e6), 0.0);
    assert_eq!(fog.transmittance(1.0, 0.3, 1e6), 1.0);
}

#[test]
fn ranges_are_checked_by_name() {
    let name = |edit: fn(&mut FogParams)| {
        let mut f = on();
        edit(&mut f);
        f.validate().unwrap_err().to_string()
    };
    assert!(name(|f| f.visibility = 0.0).contains("visibility"));
    assert!(name(|f| f.visibility = f32::NAN).contains("visibility"));
    assert!(name(|f| f.visibility = VISIBILITY_RANGE.1 * 2.0).contains("visibility"));
    assert!(name(|f| f.height = -1.0).contains("height"));
    assert!(name(|f| f.base = f32::INFINITY).contains("base"));
    assert!(name(|f| f.glow = 3.0).contains("glow"));
    assert!(name(|f| f.sky = 1.5).contains("sky"));
    assert!(name(|f| f.rays = -0.1).contains("rays"));
    assert!(name(|f| f.rays = f32::NAN).contains("rays"));
    assert!(name(|f| f.color = [0.5, -0.1, 0.5]).contains("color"));
}

#[test]
fn visibility_is_where_ninety_eight_percent_is_gone() {
    // A horizontal ray at the base altitude, one visibility long, in a fog that does not thin
    // out (a huge scale height).
    let fog = FogParams {
        visibility: 200.0,
        height: 1e8,
        ..on()
    };
    let t = fog.transmittance(0.0, 0.0, 200.0);
    assert!((t - 0.02).abs() < 1e-4, "{t}");
    // Twice as far, twice the depth: 0.02^2.
    let t2 = fog.transmittance(0.0, 0.0, 400.0);
    assert!((t2 - 0.0004).abs() < 1e-5, "{t2}");
}

#[test]
fn the_closed_form_matches_a_numeric_integral() {
    let fog = FogParams {
        visibility: 120.0,
        height: 15.0,
        base: 2.0,
        ..on()
    };
    for (eye, dir_y, distance) in [
        (0.0, 0.0, 300.0),
        (5.0, 0.2, 400.0),
        (30.0, -0.3, 90.0),
        (-4.0, 0.05, 1000.0),
        (1.0, 1.0, 50.0),
    ] {
        let steps = 200_000;
        let ds = distance / f64::from(steps);
        let numeric: f64 = (0..steps)
            .map(|i| {
                let y = eye + dir_y * (f64::from(i) + 0.5) * ds;
                fog.density_at(y) * ds
            })
            .sum();
        let exact = fog.optical_depth(eye, dir_y, distance);
        assert!(
            (exact - numeric).abs() < 1e-3 * numeric.max(1e-3),
            "{eye} {dir_y} {distance}: {exact} vs {numeric}"
        );
    }
}

#[test]
fn the_fog_pools_near_the_ground() {
    let fog = on();
    let low = fog.optical_depth(0.0, 0.0, 300.0);
    let high = fog.optical_depth(200.0, 0.0, 300.0);
    assert!(low > 100.0 * high, "{low} vs {high}");
    // Looking up from the ground leaves the fog: the depth stops growing with distance.
    let near = fog.optical_depth(0.0, 0.5, 1e4);
    let far = fog.optical_depth(0.0, 0.5, 1e9);
    assert!((far - near).abs() < 1e-6 * far);
    // Looking down never leaves it.
    assert!(fog.optical_depth(10.0, -0.5, 1e4) > 1e6);
}

#[test]
fn extreme_cameras_never_give_nan() {
    let fog = on();
    for eye in [-1e12, -1e5, 0.0, 1e5, 1e12] {
        for dir_y in [-1.0, -1e-9, 0.0, 1e-9, 1.0] {
            for distance in [1e-6, 1.0, 1e9, 1e20] {
                let d = fog.optical_depth(eye, dir_y, distance);
                assert!(!d.is_nan(), "{eye} {dir_y} {distance}");
                let t = fog.transmittance(eye, dir_y, distance);
                assert!((0.0..=1.0).contains(&t));
            }
        }
    }
}
