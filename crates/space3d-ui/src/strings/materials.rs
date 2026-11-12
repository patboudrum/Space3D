//! Texts of the Material section of the Properties panel.

use space3d_i18n::{t, t_args};

/// A Material-section text in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatText {
    Title,
    New,
    NewHint,
    Object,
    None,
    Inherit,
    Empty,
    Name,
    Color,
    Metallic,
    Roughness,
    Emission,
    Strength,
    Checker,
    CheckerHint,
    UvScale,
    Delete,
    DeleteHint,
}

/// The text for `text`.
pub fn material(text: MatText) -> String {
    t(match text {
        MatText::Title => "mat-title",
        MatText::New => "mat-new",
        MatText::NewHint => "mat-new-hint",
        MatText::Object => "mat-object",
        MatText::None => "mat-none",
        MatText::Inherit => "mat-inherit",
        MatText::Empty => "mat-empty",
        MatText::Name => "mat-name",
        MatText::Color => "mat-color",
        MatText::Metallic => "mat-metallic",
        MatText::Roughness => "mat-roughness",
        MatText::Emission => "mat-emission",
        MatText::Strength => "mat-strength",
        MatText::Checker => "mat-checker",
        MatText::CheckerHint => "mat-checker-hint",
        MatText::UvScale => "mat-uv-scale",
        MatText::Delete => "mat-delete",
        MatText::DeleteHint => "mat-delete-hint",
    })
}

/// Label of the slot of face `face` ("Face 3").
pub fn face_slot(face: u32) -> String {
    t_args("mat-face", &[("face", &face.to_string())])
}

/// How many places use the edited material.
pub fn uses(count: usize) -> String {
    t_args("mat-uses", &[("count", &count.to_string())])
}

/// Default name of the `number`-th new material.
pub fn new_name(number: usize) -> String {
    t_args("mat-default-name", &[("number", &number.to_string())])
}
