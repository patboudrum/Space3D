use egui::{Color32, FontFamily, TextStyle};

use super::*;
use crate::theme::{self, *};

const SURFACES: [Color32; 4] = [BG_DEEP, BG_PANEL, BG_RAISED, BG_HOVER];

fn worst(color: Color32) -> f32 {
    SURFACES
        .iter()
        .map(|&bg| contrast_ratio(color, bg))
        .fold(f32::MAX, f32::min)
}

#[test]
fn the_contrast_maths_match_the_wcag_reference_values() {
    let black = Color32::BLACK;
    assert!((contrast_ratio(Color32::WHITE, black) - 21.0).abs() < 0.01);
    assert!((contrast_ratio(black, Color32::WHITE) - 21.0).abs() < 0.01);
    assert!((contrast_ratio(Color32::GRAY, Color32::GRAY) - 1.0).abs() < 1e-6);
    // #767676 on white is the well-known 4.54:1 (the lightest grey that passes AA).
    let grey = Color32::from_rgb(0x76, 0x76, 0x76);
    assert!((contrast_ratio(grey, Color32::WHITE) - 4.54).abs() < 0.02);
}

#[test]
fn every_text_colour_reads_on_every_surface_at_wcag_aa() {
    for (name, color) in [
        ("text", TEXT),
        ("dim", TEXT_DIM),
        ("accent", ACCENT),
        ("error", ERROR),
        ("warning", WARNING),
    ] {
        assert!(worst(color) >= 4.5, "{name}: {:.2}", worst(color));
    }
}

#[test]
fn the_high_contrast_look_reaches_aaa_for_text_and_3_to_1_for_borders() {
    assert!(worst(TEXT_HC) >= 7.0, "{:.2}", worst(TEXT_HC));
    assert!(worst(TEXT_DIM_HC) >= 7.0, "{:.2}", worst(TEXT_DIM_HC));
    assert!(worst(BORDER_HC) >= 3.0, "{:.2}", worst(BORDER_HC));
    // The status colours reach AAA too, each on all four surfaces.
    for (name, color) in [
        ("accent", ACCENT_HC),
        ("error", ERROR_HC),
        ("warning", WARNING),
    ] {
        assert!(worst(color) >= 7.0, "{name}: {:.2}", worst(color));
    }
    // ... and stay recognisable as the same hue family (not just white).
    assert!(ACCENT_HC.b() > ACCENT_HC.r() && ERROR_HC.r() > ERROR_HC.b());
    assert!(WARNING.r() > WARNING.b());
}

#[test]
fn text_sizes_follow_the_scale_in_every_style() {
    let ctx = egui::Context::default();
    for scale in [0.8, 1.0, 1.5, 2.0] {
        theme::apply_appearance(
            &ctx,
            Appearance {
                text_scale: scale,
                high_contrast: false,
            },
        );
        let style = ctx.global_style();
        for (text_style, base) in [
            (TextStyle::Heading, 20.0),
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Small, 11.0),
            (TextStyle::Monospace, 13.0),
        ] {
            let font = &style.text_styles[&text_style];
            assert!((font.size - base * scale).abs() < 1e-3, "{text_style:?}");
            assert!(matches!(
                (&text_style, &font.family),
                (TextStyle::Monospace, FontFamily::Monospace)
                    | (
                        TextStyle::Heading | TextStyle::Body | TextStyle::Button | TextStyle::Small,
                        FontFamily::Proportional
                    )
            ));
        }
    }
    theme::apply_theme(&ctx);
}

#[test]
fn high_contrast_changes_the_visuals_and_going_back_restores_them() {
    let ctx = egui::Context::default();
    theme::apply_appearance(
        &ctx,
        Appearance {
            high_contrast: true,
            ..Appearance::default()
        },
    );
    let hc = ctx.global_style().visuals.clone();
    assert_eq!(hc.override_text_color, Some(TEXT_HC));
    assert_eq!(hc.widgets.inactive.bg_stroke.color, BORDER_HC);
    assert!(hc.selection.stroke.width >= 2.0, "a visible focus ring");
    assert_eq!(hc.hyperlink_color, ACCENT_HC);
    // What the panels draw follows the look: the AAA colours in high contrast, back after.
    // (The setting is process-wide and other tests reset it, so the look is passed explicitly.)
    assert_eq!(
        (theme::accent_for(true), theme::error_for(true)),
        (ACCENT_HC, ERROR_HC)
    );
    theme::apply_theme(&ctx);
    let normal = ctx.global_style().visuals.clone();
    assert_eq!(normal.override_text_color, Some(TEXT));
    assert_eq!(normal.widgets.inactive.bg_stroke.color, BORDER);
    assert_eq!(
        (theme::accent_for(false), theme::error_for(false)),
        (ACCENT, ERROR)
    );
    assert_eq!(normal.hyperlink_color, ACCENT);
}

#[test]
fn a_bad_scale_is_brought_back_in_range() {
    let of = |text_scale| {
        Appearance {
            text_scale,
            high_contrast: true,
        }
        .clamped()
    };
    assert_eq!(of(0.1).text_scale, 0.8);
    assert_eq!(of(9.0).text_scale, 2.0);
    assert_eq!(of(f32::NAN).text_scale, 1.0);
    assert_eq!(of(f32::INFINITY).text_scale, 1.0);
    assert_eq!(of(1.25).text_scale, 1.25);
    assert!(of(1.0).high_contrast, "only the scale is touched");
}

#[test]
fn high_contrast_axis_colours_are_aaa_on_every_surface_and_apart() {
    for axis in 0..3 {
        let hc = theme::axis_color_for(axis, true);
        assert!(worst(hc) >= 7.0, "axis {axis}: {}", worst(hc));
        // Against the dark halo under the gizmo (a light background).
        assert!(
            contrast_ratio(hc, GIZMO_HALO) >= 7.0,
            "axis {axis} on the halo"
        );
        // The normal colours stay as they were.
        assert_ne!(hc, theme::axis_color_for(axis, false));
    }
    // The lit handle (yellow) and the three axes tell each other apart by colour distance.
    let colours = [
        theme::axis_color_for(0, true),
        theme::axis_color_for(1, true),
        theme::axis_color_for(2, true),
        GIZMO_ACTIVE,
    ];
    for (i, a) in colours.iter().enumerate() {
        assert!(worst(*a) >= 7.0, "colour {i}");
        for b in &colours[i + 1..] {
            let d: i32 = [
                a.r() as i32 - b.r() as i32,
                a.g() as i32 - b.g() as i32,
                a.b() as i32 - b.b() as i32,
            ]
            .iter()
            .map(|v| v * v)
            .sum();
            assert!(d > 60 * 60, "{a:?} and {b:?} are too close");
        }
    }
}
