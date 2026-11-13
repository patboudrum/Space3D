//! Texts of lights, of the camera lens and of their sections of the Properties panel.

use space3d_core::LightKind;
use space3d_i18n::{t, t_args};

/// A text of the Light section in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightText {
    Title,
    Hint,
    Kind,
    Color,
    Intensity,
    IntensityHint,
    SunSize,
    SunSizeHint,
    PointSize,
    PointSizeHint,
    Width,
    Height,
    AreaHint,
}

/// The text for `text`.
pub fn light(text: LightText) -> String {
    t(match text {
        LightText::Title => "light-title",
        LightText::Hint => "light-hint",
        LightText::Kind => "light-kind",
        LightText::Color => "light-color",
        LightText::Intensity => "light-intensity",
        LightText::IntensityHint => "light-intensity-hint",
        LightText::SunSize => "light-size-sun",
        LightText::SunSizeHint => "light-size-sun-hint",
        LightText::PointSize => "light-size-point",
        LightText::PointSizeHint => "light-size-point-hint",
        LightText::Width => "light-width",
        LightText::Height => "light-height",
        LightText::AreaHint => "light-area-hint",
    })
}

/// Menu entry and default node name of a light.
pub fn light_kind_name(kind: LightKind) -> String {
    t(&format!("light-kind-{}", kind.id()))
}

/// A text of the Camera (lens) section in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LensText {
    Title,
    Hint,
    Focal,
    FocalHint,
    Dof,
    DofHint,
    FStop,
    FStopHint,
    AutoFocus,
    AutoFocusHint,
    Focus,
    FocusHint,
    Reset,
}

/// The text for `text`.
pub fn lens(text: LensText) -> String {
    t(match text {
        LensText::Title => "lens-title",
        LensText::Hint => "lens-hint",
        LensText::Focal => "lens-focal",
        LensText::FocalHint => "lens-focal-hint",
        LensText::Dof => "lens-dof",
        LensText::DofHint => "lens-dof-hint",
        LensText::FStop => "lens-fstop",
        LensText::FStopHint => "lens-fstop-hint",
        LensText::AutoFocus => "lens-auto-focus",
        LensText::AutoFocusHint => "lens-auto-focus-hint",
        LensText::Focus => "lens-focus",
        LensText::FocusHint => "lens-focus-hint",
        LensText::Reset => "lens-reset",
    })
}

/// The read-out of the vertical field of view, in degrees.
pub fn lens_fov(degrees: f64) -> String {
    t_args("lens-fov", &[("degrees", &format!("{degrees:.0}"))])
}
