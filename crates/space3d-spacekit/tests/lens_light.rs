//! Lights and the lens: ranges, defaults and the optics.

use space3d_spacekit::{
    F_STOP_RANGE, FOCAL_RANGE, LensParams, LightKind, LightParams, MAX_COC_PIXELS,
};

#[test]
fn every_default_light_is_valid_and_ids_round_trip() {
    for kind in LightKind::ALL {
        LightParams::new(kind).validate().unwrap();
        assert_eq!(LightKind::from_id(kind.id()), Some(kind));
    }
    assert_eq!(LightKind::from_id("laser"), None);
}

#[test]
fn light_ranges_are_checked_by_name() {
    let name = |edit: fn(&mut LightParams)| {
        let mut l = LightParams::new(LightKind::Point);
        edit(&mut l);
        l.validate().unwrap_err().to_string()
    };
    assert!(name(|l| l.intensity = f32::NAN).contains("intensity"));
    assert!(name(|l| l.intensity = -1.0).contains("intensity"));
    assert!(name(|l| l.intensity = 1e6).contains("intensity"));
    assert!(name(|l| l.color = [1.0, 2.0, 0.0]).contains("color"));
    assert!(name(|l| l.size = -0.1).contains("size"));
    // Per kind: a sun may be 30x brighter than a point's ceiling allows it, and an area has a
    // minimum side.
    let mut sun = LightParams::new(LightKind::Sun);
    sun.intensity = 31.0;
    assert!(sun.validate().is_err());
    let mut area = LightParams::new(LightKind::Area);
    area.height = 0.0;
    assert!(area.validate().unwrap_err().to_string().contains("height"));
}

#[test]
fn radiance_is_colour_times_intensity() {
    let mut l = LightParams::new(LightKind::Point);
    l.color = [1.0, 0.5, 0.0];
    l.intensity = 10.0;
    assert_eq!(l.radiance(), [10.0, 5.0, 0.0]);
}

#[test]
fn the_default_lens_is_about_the_old_45_degrees_and_valid() {
    let lens = LensParams::default();
    lens.validate().unwrap();
    assert!((lens.fov_y().to_degrees() - 45.0).abs() < 0.5);
    assert!(!lens.dof);
}

#[test]
fn longer_lenses_see_less() {
    let fov = |focal_mm| {
        LensParams {
            focal_mm,
            ..LensParams::default()
        }
        .fov_y()
    };
    assert!(
        fov(FOCAL_RANGE.0) > fov(35.0) && fov(35.0) > fov(135.0) && fov(135.0) > fov(FOCAL_RANGE.1)
    );
    // 24 mm sensor height at 12 mm focal length: exactly 90 degrees.
    assert!((fov(12.0).to_degrees() - 90.0).abs() < 1e-9);
}

#[test]
fn lens_ranges_are_checked() {
    let bad = |edit: fn(&mut LensParams)| {
        let mut l = LensParams::default();
        edit(&mut l);
        l.validate().unwrap_err().to_string()
    };
    assert!(bad(|l| l.focal_mm = 5.0).contains("focal_mm"));
    assert!(bad(|l| l.focal_mm = f32::NAN).contains("focal_mm"));
    assert!(bad(|l| l.f_stop = 0.1).contains("f_stop"));
    assert!(bad(|l| l.f_stop = F_STOP_RANGE.1 + 1.0).contains("f_stop"));
    assert!(bad(|l| l.focus_distance = 0.0).contains("focus_distance"));
    assert!(bad(|l| l.focus_distance = f64::INFINITY).contains("focus_distance"));
}

#[test]
fn auto_focus_follows_the_orbit_distance() {
    let lens = LensParams::default();
    assert_eq!(lens.focus_at(12.0), 12.0);
    let manual = LensParams {
        auto_focus: false,
        focus_distance: 3.0,
        ..lens
    };
    assert_eq!(manual.focus_at(12.0), 3.0);
}

#[test]
fn the_blur_follows_the_thin_lens_formula() {
    let lens = LensParams {
        focal_mm: 100.0,
        f_stop: 2.0,
        dof: true,
        ..LensParams::default()
    };
    let (focus, height) = (10.0, 1000.0);
    // Hand calculation: f = 0.1 m, gap = 9.9 m, diameter = 0.01 / (2 * 9.9) = 0.50505 mm on the
    // sensor, 1000 px per 24 mm: 21.04 px across at infinity, so a radius of 10.52 px.
    let far = lens.coc_radius_far_px(focus, height);
    assert!((far - 10.52).abs() < 0.01, "{far}");
    // In focus: no blur. Twice as far: half of the way to the limit. Infinity: the limit.
    assert_eq!(lens.coc_radius_px(focus, focus, height), 0.0);
    assert!((lens.coc_radius_px(20.0, focus, height) - far * 0.5).abs() < 1e-3);
    assert!((lens.coc_radius_px(1e12, focus, height) - far).abs() < 1e-2);
    // In front of the focus it blurs too, and a bigger aperture number blurs less.
    assert!(lens.coc_radius_px(5.0, focus, height) > 0.0);
    let narrow = LensParams {
        f_stop: 8.0,
        ..lens
    };
    assert!(narrow.coc_radius_px(20.0, focus, height) < lens.coc_radius_px(20.0, focus, height));
}

#[test]
fn the_blur_is_off_without_depth_of_field_and_bounded() {
    let off = LensParams::default();
    assert_eq!(off.coc_radius_px(50.0, 5.0, 1080.0), 0.0);
    let wild = LensParams {
        focal_mm: 400.0,
        f_stop: 0.7,
        dof: true,
        ..LensParams::default()
    };
    let r = wild.coc_radius_px(0.5, 1.0, 4000.0);
    assert!(r.is_finite() && r <= MAX_COC_PIXELS);
    // Focus closer than the focal length is clamped instead of dividing by zero or going negative.
    assert!(wild.coc_radius_far_px(0.001, 1000.0).is_finite());
    assert!(wild.coc_radius_far_px(0.001, 1000.0) > 0.0);
    assert_eq!(wild.coc_radius_px(-1.0, 1.0, 1000.0), 0.0);
}
