//! The colours of the interface for each look: dark or light, normal or high contrast.
//!
//! Every text colour reaches WCAG AA (4.5 : 1) on the four surfaces of its look, AAA (7 : 1) in
//! high contrast; borders reach 3 : 1 in high contrast (see `appearance_tests`).

use egui::Color32;

use crate::theme::{
    ACCENT, ACCENT_HC, AXIS_X, AXIS_X_HC, AXIS_Y, AXIS_Y_HC, AXIS_Z, AXIS_Z_HC, BG_DEEP, BG_HOVER,
    BG_PANEL, BG_RAISED, BORDER, BORDER_HC, ERROR, ERROR_HC, GIZMO_ACTIVE, TEXT, TEXT_DIM,
    TEXT_DIM_HC, TEXT_HC, WARNING,
};

/// Every colour the panels draw with, for one look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Window / empty-view background (the layer furthest from the text).
    pub bg_deep: Color32,
    /// Panels and tab bodies.
    pub bg_panel: Color32,
    /// Raised surfaces (tab bars, top bar, inputs).
    pub bg_raised: Color32,
    /// Hovered widgets.
    pub bg_hover: Color32,
    /// Thin separators and outlines.
    pub border: Color32,
    /// Primary text.
    pub text: Color32,
    /// Secondary text.
    pub text_dim: Color32,
    /// Selection, active workspace, focus.
    pub accent: Color32,
    /// Error messages.
    pub error: Color32,
    /// Something to know, not a failure.
    pub warning: Color32,
    /// A link being drawn, a port being aimed at.
    pub highlight: Color32,
    /// X, Y and Z marks drawn on the surfaces (the underline of an offset row).
    pub axis: [Color32; 3],
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

const DARK: Palette = Palette {
    bg_deep: BG_DEEP,
    bg_panel: BG_PANEL,
    bg_raised: BG_RAISED,
    bg_hover: BG_HOVER,
    border: BORDER,
    text: TEXT,
    text_dim: TEXT_DIM,
    accent: ACCENT,
    error: ERROR,
    warning: WARNING,
    highlight: GIZMO_ACTIVE,
    axis: [AXIS_X, AXIS_Y, AXIS_Z],
};

const DARK_HC: Palette = Palette {
    border: BORDER_HC,
    text: TEXT_HC,
    text_dim: TEXT_DIM_HC,
    accent: ACCENT_HC,
    error: ERROR_HC,
    axis: [AXIS_X_HC, AXIS_Y_HC, AXIS_Z_HC],
    ..DARK
};

const LIGHT: Palette = Palette {
    bg_deep: rgb(0xdde1e8),
    bg_panel: rgb(0xf3f4f7),
    bg_raised: rgb(0xffffff),
    bg_hover: rgb(0xe8ebf1),
    border: rgb(0xc3c9d4),
    text: rgb(0x1b1f27),
    text_dim: rgb(0x566073),
    accent: rgb(0x1f4fc4),
    error: rgb(0xb3202a),
    warning: rgb(0x8a5200),
    highlight: rgb(0x8f6200),
    axis: [rgb(0xc0282d), rgb(0x1d7f3a), rgb(0x2a5fd0)],
};

const LIGHT_HC: Palette = Palette {
    border: rgb(0x5b6474),
    text: rgb(0x000000),
    text_dim: rgb(0x2b313c),
    accent: rgb(0x0a2a8f),
    error: rgb(0x8c1018),
    warning: rgb(0x5e3800),
    highlight: rgb(0x5e3800),
    axis: [rgb(0x8c1018), rgb(0x084a1b), rgb(0x0a2a8f)],
    ..LIGHT
};

impl Palette {
    /// The palette of a look.
    pub const fn of(light: bool, high_contrast: bool) -> Self {
        match (light, high_contrast) {
            (false, false) => DARK,
            (false, true) => DARK_HC,
            (true, false) => LIGHT,
            (true, true) => LIGHT_HC,
        }
    }

    #[cfg(test)]
    /// The four surfaces text is drawn on.
    pub const fn surfaces(&self) -> [Color32; 4] {
        [self.bg_deep, self.bg_panel, self.bg_raised, self.bg_hover]
    }
}
