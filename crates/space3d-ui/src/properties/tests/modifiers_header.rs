//! The header of the Modifiers section: its title and its two buttons never run into each other,
//! whatever the language and the text size.

use super::*;
use egui::TextStyle;

/// The rectangles of the title, "+ Add a modifier" and "Apply" after the layout has settled, in a
/// panel `width` points wide whose texts are `scale` times the design size.
fn header_rects(h: &mut Harness, width: f32, scale: f32) -> Vec<(&'static str, Rect)> {
    h.egui.all_styles_mut(|style| {
        for (text_style, base) in [
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Small, 11.0),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text_style) {
                font.size = base * scale;
            }
        }
    });
    for _ in 0..3 {
        let mut requests = Vec::new();
        let (panel, scene) = (&mut h.panel, &h.scene);
        let node = Some(h.node);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                pos2(0.0, 0.0),
                Vec2::new(width, 1400.0),
            )),
            ..Default::default()
        };
        let mut output = h.egui.run_ui(input, |ui| {
            panel.show(ui, scene, (node, &[]), &mut requests)
        });
        output.textures_delta.clear();
    }
    ["modifiers-title", "add", "apply"]
        .into_iter()
        .map(|name| (name, h.rect(name)))
        .collect()
}

#[test]
fn the_title_and_the_two_buttons_of_the_header_do_not_overlap() {
    // The dock panel is about 320 points wide and grows with the text size (ADR-0199).
    for language in [Language::En, Language::Fr] {
        for scale in [1.0_f32, 1.5, 2.0] {
            let mut h = Harness::cube(vec![array(2)]);
            space3d_i18n::set_language(language);
            let rects = header_rects(&mut h, 320.0 * scale, scale);
            for (i, (a, ra)) in rects.iter().enumerate() {
                for (b, rb) in &rects[i + 1..] {
                    assert!(
                        !ra.intersects(*rb),
                        "{language:?} x{scale}: `{a}` {ra:?} overlaps `{b}` {rb:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_header_widgets_stay_inside_the_panel_even_when_it_is_narrow() {
    for language in [Language::En, Language::Fr] {
        let mut h = Harness::cube(vec![array(2)]);
        space3d_i18n::set_language(language);
        let width = 240.0;
        for (name, rect) in header_rects(&mut h, width, 1.0) {
            assert!(
                rect.left() >= 0.0 && rect.right() <= width,
                "{language:?}: `{name}` {rect:?} leaves the {width} points panel"
            );
        }
    }
}
