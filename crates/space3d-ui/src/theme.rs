//! Space3D visual style: dark, low-contrast surfaces with a single blue accent.

pub use crate::appearance::scaled;
use crate::appearance::{self, Appearance};
use crate::palette::Palette;
use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals};

/// Window / viewport background (darkest layer).
pub const BG_DEEP: Color32 = Color32::from_rgb(0x0f, 0x11, 0x16);
/// Panels and tab bodies.
pub const BG_PANEL: Color32 = Color32::from_rgb(0x17, 0x1a, 0x21);
/// Raised surfaces (tab bars, top bar, inputs).
pub const BG_RAISED: Color32 = Color32::from_rgb(0x1f, 0x23, 0x2c);
/// Hovered widgets.
pub const BG_HOVER: Color32 = Color32::from_rgb(0x2a, 0x2f, 0x3a);
/// Thin separators and outlines.
pub const BORDER: Color32 = Color32::from_rgb(0x2b, 0x30, 0x3b);
/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xd9, 0xdd, 0xe6);
/// Secondary / disabled text (lighter in the high-contrast look; see [`text_dim`]).
pub(crate) const TEXT_DIM: Color32 = Color32::from_rgb(0x95, 0x9c, 0xab);
/// Primary text in the high-contrast look.
pub const TEXT_HC: Color32 = Color32::WHITE;
/// Secondary text in the high-contrast look.
pub const TEXT_DIM_HC: Color32 = Color32::from_rgb(0xc9, 0xcf, 0xdb);
/// Widget and window borders in the high-contrast look (3:1 against every surface).
pub const BORDER_HC: Color32 = Color32::from_rgb(0x9a, 0xa3, 0xb5);
/// Accent colour (selection, active workspace, focus).
pub const ACCENT: Color32 = Color32::from_rgb(0x6b, 0x97, 0xff);
/// Accent colour in the high-contrast look (7:1 against every surface, AAA).
pub const ACCENT_HC: Color32 = Color32::from_rgb(0x9f, 0xbc, 0xff);
/// Gizmo handle of the X axis.
pub const AXIS_X: Color32 = Color32::from_rgb(0xe5, 0x48, 0x4d);
/// Gizmo handle of the Y axis.
pub const AXIS_Y: Color32 = Color32::from_rgb(0x4c, 0xc3, 0x6a);
/// Gizmo handle of the Z axis.
pub const AXIS_Z: Color32 = Color32::from_rgb(0x4f, 0x8c, 0xff);
/// Gizmo handle of the X axis in the high-contrast look (AAA on every surface).
pub const AXIS_X_HC: Color32 = Color32::from_rgb(0xff, 0xa8, 0xaa);
/// Gizmo handle of the Y axis in the high-contrast look (AAA on every surface).
pub const AXIS_Y_HC: Color32 = Color32::from_rgb(0x7b, 0xe6, 0xc8);
/// Gizmo handle of the Z axis in the high-contrast look (AAA on every surface).
pub const AXIS_Z_HC: Color32 = Color32::from_rgb(0xb0, 0xc1, 0xff);
/// Gizmo handle under the pointer or being dragged.
pub const GIZMO_ACTIVE: Color32 = Color32::from_rgb(0xff, 0xd8, 0x4d);
/// Dark halo drawn under the gizmo in the high-contrast look, so a handle reads on a light
/// background too (a planet, a bright sky).
pub const GIZMO_HALO: Color32 = Color32::BLACK;
/// Error messages.
pub const ERROR: Color32 = Color32::from_rgb(0xff, 0x6b, 0x6b);
/// Error messages in the high-contrast look (7:1 against every surface, AAA).
pub const ERROR_HC: Color32 = Color32::from_rgb(0xff, 0xa8, 0xa8);
/// Something to know, not a failure (already above 7:1 on every surface, so the same in the
/// high-contrast look).
pub const WARNING: Color32 = Color32::from_rgb(0xf2, 0xb1, 0x4a);

/// The colours of the current look (dark or light, normal or high contrast).
pub fn palette() -> Palette {
    Palette::of(appearance::light(), appearance::high_contrast())
}

/// The colours for what is drawn over the 3D scene (gizmo, markers, outlines): the scene is
/// dark whatever the look of the interface, so it keeps the dark palette of the contrast setting.
pub fn scene() -> Palette {
    Palette::of(false, appearance::high_contrast())
}

/// Window / empty-view background for the current look.
pub fn bg_deep() -> Color32 {
    palette().bg_deep
}

/// Raised surfaces for the current look.
pub fn bg_raised() -> Color32 {
    palette().bg_raised
}

/// Hovered widgets for the current look.
pub fn bg_hover() -> Color32 {
    palette().bg_hover
}

/// Thin separators and outlines for the current look.
pub fn border() -> Color32 {
    palette().border
}

/// Warning colour for the current look.
pub fn warning() -> Color32 {
    palette().warning
}

/// A link being drawn or a port being aimed at, for the current look.
pub fn highlight() -> Color32 {
    palette().highlight
}

/// Secondary text colour for the current look.
pub fn text_dim() -> Color32 {
    palette().text_dim
}

/// Accent colour for the current look; use it for text and lines.
pub fn accent() -> Color32 {
    palette().accent
}

/// [`accent`] of the dark look, normal or high contrast (the setting itself is process-wide,
/// so tests use this).
#[cfg(test)]
pub(crate) fn accent_for(high_contrast: bool) -> Color32 {
    Palette::of(false, high_contrast).accent
}

/// Error colour for the current look.
pub fn error() -> Color32 {
    palette().error
}

/// Colour of axis `axis` (0 = X, 1 = Y, 2 = Z) for marks drawn on the interface surfaces in the
/// current look (the gizmo is drawn over the scene and uses [`axis_color_for`]).
pub fn axis_color(axis: usize) -> Color32 {
    palette().axis[axis.min(2)]
}

/// Colour of gizmo axis `axis` for an explicit contrast setting (the gizmo sits on the dark
/// scene, whatever the look of the interface).
pub(crate) fn axis_color_for(axis: usize, high_contrast: bool) -> Color32 {
    Palette::of(false, high_contrast).axis[axis.min(2)]
}

/// [`error`] of the dark look, normal or high contrast.
#[cfg(test)]
pub(crate) fn error_for(high_contrast: bool) -> Color32 {
    Palette::of(false, high_contrast).error
}

/// Primary text colour for the current look.
pub fn text() -> Color32 {
    palette().text
}

/// Applies the Space3D visual style, at the default text size, to an egui context.
pub fn apply_theme(ctx: &egui::Context) {
    apply_appearance(ctx, Appearance::default());
}

/// The egui visuals of a look.
fn visuals_of(appearance: Appearance) -> Visuals {
    let hc = appearance.high_contrast;
    let p = Palette::of(appearance.light, hc);
    let (text, border, accent) = (p.text, p.border, p.accent);
    let mut v = if appearance.light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    v.override_text_color = Some(text);
    v.panel_fill = p.bg_panel;
    v.window_fill = p.bg_panel;
    v.extreme_bg_color = p.bg_deep;
    v.faint_bg_color = p.bg_raised;
    v.window_stroke = Stroke::new(1.0, border);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.selection.bg_fill = accent.gamma_multiply(if appearance.light { 0.22 } else { 0.35 });
    v.selection.stroke = Stroke::new(if hc { 2.0 } else { 1.0 }, if hc { text } else { accent });
    v.hyperlink_color = accent;

    let radius = CornerRadius::same(5);
    let widgets = &mut v.widgets;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, text);
    let pressed = accent.gamma_multiply(if appearance.light { 0.3 } else { 0.5 });
    for (w, fill) in [
        (&mut widgets.inactive, p.bg_raised),
        (&mut widgets.hovered, p.bg_hover),
        (&mut widgets.active, pressed),
        (&mut widgets.open, p.bg_hover),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.corner_radius = radius;
        w.fg_stroke = Stroke::new(1.0, text);
    }
    widgets.inactive.bg_stroke = Stroke::new(1.0, border);
    if hc {
        widgets.hovered.bg_stroke = Stroke::new(2.0, text);
        widgets.active.bg_stroke = Stroke::new(2.0, text);
    } else {
        widgets.hovered.bg_stroke = Stroke::new(1.0, accent.gamma_multiply(0.6));
        widgets.active.bg_stroke = Stroke::new(1.0, accent);
    }
    v
}

/// Makes the widgets of `ui` (a toolbar floating over the 3D scene) dark whatever the look of
/// the interface: the scene behind them is dark, so dark text on it would not read.
pub fn over_scene(ui: &mut egui::Ui) {
    over_scene_for(ui, appearance::light(), appearance::high_contrast());
}

/// [`over_scene`] for an explicit look (the setting itself is process-wide, so tests use this).
pub(crate) fn over_scene_for(ui: &mut egui::Ui, light: bool, high_contrast: bool) {
    if light {
        let look = Appearance {
            high_contrast,
            ..Appearance::default()
        };
        ui.style_mut().visuals = visuals_of(look);
    }
}

/// Applies the Space3D visual style with the user's readability settings.
pub fn apply_appearance(ctx: &egui::Context, appearance: Appearance) {
    let appearance = appearance.clamped();
    appearance::install(appearance);
    // Follow the setting, not the OS theme egui would otherwise switch to on its own.
    ctx.set_theme(if appearance.light {
        egui::ThemePreference::Light
    } else {
        egui::ThemePreference::Dark
    });
    let v = visuals_of(appearance);
    ctx.set_visuals(v);

    let scale = appearance.text_scale;
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.window_margin = Margin::same(10);
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(20.0 * scale, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(14.0 * scale, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0 * scale, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.0 * scale, FontFamily::Proportional),
        );
        style.spacing.interact_size.y = 18.0 * scale.max(1.0);
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(13.0 * scale, FontFamily::Monospace),
        );
    });
}

/// Docking style matching the Space3D theme.
pub fn dock_style(egui_style: &egui::Style) -> egui_dock::Style {
    let p = palette();
    let mut s = egui_dock::Style::from_egui(egui_style);
    s.main_surface_border_stroke = Stroke::NONE;
    s.separator.width = 2.0;
    s.separator.color_idle = p.bg_deep;
    s.separator.color_hovered = p.accent.gamma_multiply(0.7);
    s.separator.color_dragged = p.accent;
    s.tab_bar.bg_fill = p.bg_raised;
    s.tab_bar.hline_color = p.border;
    s.tab_bar.height = 30.0;
    s.tab_bar.corner_radius = CornerRadius::ZERO;
    s.tab.tab_body.bg_fill = p.bg_panel;
    s.tab.tab_body.stroke = Stroke::NONE;
    s.tab.tab_body.inner_margin = Margin::same(10);
    s.tab.tab_body.corner_radius = CornerRadius::ZERO;
    s.tab.hline_below_active_tab_name = false;
    for (t, bg, text) in [
        (&mut s.tab.inactive, p.bg_raised, p.text_dim),
        (&mut s.tab.hovered, p.bg_hover, p.text),
        (&mut s.tab.active, p.bg_panel, p.text),
        (&mut s.tab.focused, p.bg_panel, p.accent),
    ] {
        t.bg_fill = bg;
        t.text_color = text;
        t.outline_color = Color32::TRANSPARENT;
        t.corner_radius = CornerRadius::ZERO;
    }
    s.tab.active.outline_color = p.border;
    s.tab.focused.outline_color = p.border;
    s
}
