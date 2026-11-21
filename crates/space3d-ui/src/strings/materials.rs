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
    Mixed,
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
    Specular,
    SpecularHint,
    Clearcoat,
    ClearcoatHint,
    CoatRoughness,
    Presets,
    PresetsHint,
    Hull,
    HullHint,
    Plates,
    PlatesHint,
    PlateSize,
    PlateSizeHint,
    LineWidth,
    Variation,
    VariationHint,
    Wear,
    WearHint,
    Dirt,
    DirtHint,
    Seed,
    EmissionMap,
    EmissionMapHint,
    EmissionPattern,
    CellSize,
    CellSizeHint,
    Aspect,
    AspectHint,
    Fill,
    FillHint,
    Lit,
    LitHint,
    EmapVariationHint,
    BaseMap,
    BaseMapHint,
    NoImage,
    AddImage,
    AddImageHint,
    RemoveImage,
    RemoveImageHint,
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
        MatText::Mixed => "mat-mixed",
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
        MatText::Specular => "mat-specular",
        MatText::SpecularHint => "mat-specular-hint",
        MatText::Clearcoat => "mat-clearcoat",
        MatText::ClearcoatHint => "mat-clearcoat-hint",
        MatText::CoatRoughness => "mat-coat-roughness",
        MatText::Presets => "mat-presets",
        MatText::PresetsHint => "mat-presets-hint",
        MatText::Hull => "mat-hull",
        MatText::HullHint => "mat-hull-hint",
        MatText::Plates => "mat-hull-plates",
        MatText::PlatesHint => "mat-hull-plates-hint",
        MatText::PlateSize => "mat-hull-plate-size",
        MatText::PlateSizeHint => "mat-hull-plate-size-hint",
        MatText::LineWidth => "mat-hull-line-width",
        MatText::Variation => "mat-hull-variation",
        MatText::VariationHint => "mat-hull-variation-hint",
        MatText::Wear => "mat-hull-wear",
        MatText::WearHint => "mat-hull-wear-hint",
        MatText::Dirt => "mat-hull-dirt",
        MatText::DirtHint => "mat-hull-dirt-hint",
        MatText::Seed => "mat-hull-seed",
        MatText::EmissionMap => "mat-emap",
        MatText::EmissionMapHint => "mat-emap-hint",
        MatText::EmissionPattern => "mat-emap-pattern",
        MatText::CellSize => "mat-emap-cell-size",
        MatText::CellSizeHint => "mat-emap-cell-size-hint",
        MatText::Aspect => "mat-emap-aspect",
        MatText::AspectHint => "mat-emap-aspect-hint",
        MatText::Fill => "mat-emap-fill",
        MatText::FillHint => "mat-emap-fill-hint",
        MatText::Lit => "mat-emap-lit",
        MatText::LitHint => "mat-emap-lit-hint",
        MatText::EmapVariationHint => "mat-emap-variation-hint",
        MatText::BaseMap => "mat-base-map",
        MatText::BaseMapHint => "mat-base-map-hint",
        MatText::NoImage => "mat-no-image",
        MatText::AddImage => "mat-add-image",
        MatText::AddImageHint => "mat-add-image-hint",
        MatText::RemoveImage => "mat-remove-image",
        MatText::RemoveImageHint => "mat-remove-image-hint",
    })
}

/// Label of the slot of face `face` ("Face 3").
pub fn face_slot(face: u32) -> String {
    t_args("mat-face", &[("face", &face.to_string())])
}

/// Label of the slot shared by `count` selected faces ("3 faces").
pub fn face_slots(count: usize) -> String {
    t_args("mat-faces", &[("count", &count.to_string())])
}

/// How many places use the edited material.
pub fn uses(count: usize) -> String {
    t_args("mat-uses", &[("count", &count.to_string())])
}

/// Default name of the `number`-th new material.
pub fn new_name(number: usize) -> String {
    t_args("mat-default-name", &[("number", &number.to_string())])
}

/// Name of a preset category ("Metals").
pub fn preset_category(category: space3d_core::PresetCategory) -> String {
    t(&format!("mat-cat-{}", category.id()))
}

/// Name of the preset `id` ("Brushed aluminium").
pub fn preset_name(id: &str) -> String {
    t(&format!("mat-preset-{id}"))
}

/// Name of an emission pattern ("Windows").
pub fn emission_pattern(pattern: space3d_core::EmissionPattern) -> String {
    t(&format!("mat-emap-pattern-{}", pattern.id()))
}

/// Size line under the image picked for a material ("512 × 256 px").
pub fn image_size(width: u32, height: u32) -> String {
    t_args(
        "mat-image-size",
        &[
            ("width", &width.to_string()),
            ("height", &height.to_string()),
        ],
    )
}
