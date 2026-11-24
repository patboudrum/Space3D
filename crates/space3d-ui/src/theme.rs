//! Space3D visual style: dark, low-contrast surfaces with a single blue accent.

pub use crate::appearance::scaled;
use crate::appearance::{self, Appearance};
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

/// Secondary text colour for the current look (normal or high contrast).
pub fn text_dim() -> Color32 {
    if appearance::high_contrast() {
        TEXT_DIM_HC
    } else {
        TEXT_DIM
    }
}

/// Accent colour for the current look (normal or high contrast); use it for text and lines.
pub fn accent() -> Color32 {
    accent_for(appearance::high_contrast())
}

/// [`accent`] for an explicit look (the setting itself is process-wide, so tests use this).
pub(crate) fn accent_for(high_contrast: bool) -> Color32 {
    if high_contrast { ACCENT_HC } else { ACCENT }
}

/// Error colour for the current look (normal or high contrast).
pub fn error() -> Color32 {
    error_for(appearance::high_contrast())
}

/// Colour of axis `axis` (0 = X, 1 = Y, 2 = Z) for the current look.
pub fn axis_color(axis: usize) -> Color32 {
    axis_color_for(axis, appearance::high_contrast())
}

/// [`axis_color`] for an explicit look.
pub(crate) fn axis_color_for(axis: usize, high_contrast: bool) -> Color32 {
    match (axis, high_contrast) {
        (0, false) => AXIS_X,
        (0, true) => AXIS_X_HC,
        (1, false) => AXIS_Y,
        (1, true) => AXIS_Y_HC,
        (_, false) => AXIS_Z,
        (_, true) => AXIS_Z_HC,
    }
}

/// [`error`] for an explicit look.
pub(crate) fn error_for(high_contrast: bool) -> Color32 {
    if high_contrast { ERROR_HC } else { ERROR }
}

/// Primary text colour for the current look.
pub fn text() -> Color32 {
    if appearance::high_contrast() {
        TEXT_HC
    } else {
        TEXT
    }
}

/// Applies the Space3D visual style, at the default text size, to an egui context.
pub fn apply_theme(ctx: &egui::Context) {
    apply_appearance(ctx, Appearance::default());
}

/// Applies the Space3D visual style with the user's readability settings.
pub fn apply_appearance(ctx: &egui::Context, appearance: Appearance) {
    let appearance = appearance.clamped();
    appearance::install(appearance);
    let hc = appearance.high_contrast;
    let (text, border) = if hc {
        (TEXT_HC, BORDER_HC)
    } else {
        (TEXT, BORDER)
    };
    let mut v = Visuals::dark();
    v.override_text_color = Some(text);
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_PANEL;
    v.extreme_bg_color = BG_DEEP;
    v.faint_bg_color = BG_RAISED;
    v.window_stroke = Stroke::new(1.0, border);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(
        if hc { 2.0 } else { 1.0 },
        if hc { TEXT_HC } else { ACCENT },
    );
    v.hyperlink_color = if hc { ACCENT_HC } else { ACCENT };

    let radius = CornerRadius::same(5);
    let widgets = &mut v.widgets;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, text);
    for (w, fill) in [
        (&mut widgets.inactive, BG_RAISED),
        (&mut widgets.hovered, BG_HOVER),
        (&mut widgets.active, ACCENT.gamma_multiply(0.5)),
        (&mut widgets.open, BG_HOVER),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.corner_radius = radius;
        w.fg_stroke = Stroke::new(1.0, text);
    }
    widgets.inactive.bg_stroke = Stroke::new(1.0, border);
    if hc {
        widgets.hovered.bg_stroke = Stroke::new(2.0, TEXT_HC);
        widgets.active.bg_stroke = Stroke::new(2.0, TEXT_HC);
    } else {
        widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT.gamma_multiply(0.6));
        widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    }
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
    let mut s = egui_dock::Style::from_egui(egui_style);
    s.main_surface_border_stroke = Stroke::NONE;
    s.separator.width = 2.0;
    s.separator.color_idle = BG_DEEP;
    s.separator.color_hovered = ACCENT.gamma_multiply(0.7);
    s.separator.color_dragged = accent();
    s.tab_bar.bg_fill = BG_RAISED;
    s.tab_bar.hline_color = BORDER;
    s.tab_bar.height = 30.0;
    s.tab_bar.corner_radius = CornerRadius::ZERO;
    s.tab.tab_body.bg_fill = BG_PANEL;
    s.tab.tab_body.stroke = Stroke::NONE;
    s.tab.tab_body.inner_margin = Margin::same(10);
    s.tab.tab_body.corner_radius = CornerRadius::ZERO;
    s.tab.hline_below_active_tab_name = false;
    for (t, bg, text) in [
        (&mut s.tab.inactive, BG_RAISED, text_dim()),
        (&mut s.tab.hovered, BG_HOVER, text()),
        (&mut s.tab.active, BG_PANEL, text()),
        (&mut s.tab.focused, BG_PANEL, accent()),
    ] {
        t.bg_fill = bg;
        t.text_color = text;
        t.outline_color = Color32::TRANSPARENT;
        t.corner_radius = CornerRadius::ZERO;
    }
    s.tab.active.outline_color = BORDER;
    s.tab.focused.outline_color = BORDER;
    s
}
