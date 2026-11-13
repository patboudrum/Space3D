//! The star parameters, the colour of their light and the CPU reference of the lens flare.

use space3d_spacekit::{
    MAX_GHOSTS, MAX_STREAKS, StarError, StarKind, StarParams, TEMPERATURE_RANGE, flare_ghosts,
    star_color,
};

#[test]
fn presets_are_valid_and_distinct() {
    let mut colours = Vec::new();
    for kind in StarKind::ALL {
        let star = StarParams::new(kind, 3);
        star.validate().unwrap();
        assert!(!kind.id().is_empty());
        colours.push(star.color());
    }
    assert_ne!(colours[0], colours[1]);
    assert_ne!(colours[0], colours[2]);
}

#[test]
fn colour_goes_from_red_to_blue_with_the_temperature() {
    let cool = star_color(2500.0);
    let sun = star_color(5800.0);
    let hot = star_color(25000.0);
    assert!(cool[0] > cool[2] * 4.0, "cool = red: {cool:?}");
    assert!(sun[0] >= sun[1] && sun[1] >= sun[2], "warm white: {sun:?}");
    assert!(sun[2] > 0.5, "the sun is not orange: {sun:?}");
    assert!(hot[2] > hot[0] * 1.5, "hot = blue: {hot:?}");
    // Blue grows and red shrinks, monotonically.
    let mut previous = star_color(TEMPERATURE_RANGE.0);
    for k in (1600..=40000).step_by(400) {
        let c = star_color(k as f32);
        assert!(
            c[2] >= previous[2] - 1e-6 && c[0] <= previous[0] + 1e-6,
            "{k} K"
        );
        assert!(c.iter().all(|v| (0.0..=1.0).contains(v)));
        previous = c;
    }
}

#[test]
fn colour_clamps_outside_the_range() {
    assert_eq!(star_color(1.0), star_color(TEMPERATURE_RANGE.0));
    assert_eq!(star_color(1e9), star_color(TEMPERATURE_RANGE.1));
}

#[test]
fn out_of_range_values_are_refused_by_name() {
    let base = StarParams::new(StarKind::Sun, 1);
    let bad = |f: fn(&mut StarParams)| {
        let mut s = base;
        f(&mut s);
        s.validate()
    };
    let out = |name| Err(StarError::OutOfRange(name));
    assert_eq!(bad(|s| s.temperature = 100.0), out("temperature"));
    assert_eq!(bad(|s| s.temperature = f32::NAN), out("temperature"));
    assert_eq!(bad(|s| s.intensity = 0.0), out("intensity"));
    assert_eq!(bad(|s| s.granulation = 1.5), out("granulation"));
    assert_eq!(bad(|s| s.corona = -0.1), out("corona"));
    assert_eq!(bad(|s| s.flare = f32::INFINITY), out("flare"));
    assert_eq!(bad(|s| s.ghosts = MAX_GHOSTS + 1), out("ghosts"));
    assert_eq!(bad(|s| s.streaks = MAX_STREAKS + 1), out("streaks"));
    assert_eq!(bad(|s| s.streak_length = 2.0), out("streak_length"));
    assert_eq!(bad(|s| s.halo = 2.0), out("halo"));
    assert_eq!(bad(|s| s.dispersion = 2.0), out("dispersion"));
    // The limits themselves are fine.
    let mut edge = base;
    edge.ghosts = MAX_GHOSTS;
    edge.streaks = MAX_STREAKS;
    edge.temperature = TEMPERATURE_RANGE.1;
    edge.validate().unwrap();
}

#[test]
fn ghosts_follow_the_count_and_the_seed() {
    let star = StarParams::new(StarKind::Sun, 11);
    assert_eq!(flare_ghosts(&star).len(), 5);
    assert_eq!(flare_ghosts(&star), flare_ghosts(&star), "deterministic");
    let none = StarParams { ghosts: 0, ..star };
    assert!(flare_ghosts(&none).is_empty());
    let more = StarParams { ghosts: 8, ..star };
    assert_eq!(
        flare_ghosts(&more)[..5],
        flare_ghosts(&star)[..],
        "raising the count keeps the first ghosts"
    );
    let other = StarParams { seed: 12, ..star };
    assert_ne!(flare_ghosts(&other), flare_ghosts(&star));
    for g in flare_ghosts(&more) {
        assert!(g.scale.abs() >= 0.15 && g.scale.abs() <= 1.5, "{g:?}");
        assert!((0.03..=0.15).contains(&g.size) && (0.0..1.0).contains(&g.hue));
    }
}

#[test]
fn reroll_and_seed_offset_are_deterministic() {
    let star = StarParams::new(StarKind::BlueGiant, 5);
    assert_eq!(star.reroll(), star.reroll());
    assert_ne!(star.reroll().seed, star.seed);
    assert_eq!(star.reroll().temperature, star.temperature);
    star.reroll().validate().unwrap();
    assert!(star.seed_offset().iter().all(|v| (0.0..64.0).contains(v)));
    assert!((0.0..1.0).contains(&star.flare_phase()));
}
