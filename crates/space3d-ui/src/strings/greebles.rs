//! Texts of the Greebles section of the Properties panel.

use space3d_core::GreebleStyle;
use space3d_i18n::t;

/// A Greebles-section text in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GreebleText {
    Title,
    Hint,
    Face,
    FaceHint,
    Whole,
    WholeHint,
    Style,
    Density,
    DensityHint,
    MinSize,
    MaxSize,
    SizeHint,
    Seed,
    Apply,
}

/// The text for `text`.
pub fn greeble_text(text: GreebleText) -> String {
    t(match text {
        GreebleText::Title => "greeble-title",
        GreebleText::Hint => "greeble-hint",
        GreebleText::Face => "greeble-face",
        GreebleText::FaceHint => "greeble-face-hint",
        GreebleText::Whole => "greeble-whole",
        GreebleText::WholeHint => "greeble-whole-hint",
        GreebleText::Style => "greeble-style",
        GreebleText::Density => "greeble-density",
        GreebleText::DensityHint => "greeble-density-hint",
        GreebleText::MinSize => "greeble-min-size",
        GreebleText::MaxSize => "greeble-max-size",
        GreebleText::SizeHint => "greeble-size-hint",
        GreebleText::Seed => "greeble-seed",
        GreebleText::Apply => "greeble-apply",
    })
}

/// Name of a style in the menu.
pub fn greeble_style(style: GreebleStyle) -> String {
    t(&format!("greeble-style-{}", style.id()))
}
