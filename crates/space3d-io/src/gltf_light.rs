//! glTF lights (`KHR_lights_punctual`) to and from the scene's lights.
//!
//! The extension knows directional and point lights (and spots); the scene has sun, point and
//! rectangular area lights. Intensities are carried over unchanged (the extension's lux and
//! candela are not converted) and clamped to the range the scene accepts. What the extension
//! cannot say (a sun's apparent size, a point's radius, an area light's rectangle) travels in the
//! light's `extras` under `space3d`, so a Space3D file round-trips exactly while a file from
//! another tool still gives usable lights.

use gltf::khr_lights_punctual::{Kind, Light};
use serde_json::{Value, json};
use space3d_core::{LightKind, LightParams};

/// Name of the extension, as listed in `extensionsUsed`.
pub(crate) const EXTENSION: &str = "KHR_lights_punctual";

/// A light read from a file, and whether it differs from what the file asked for.
pub(crate) struct ReadLight {
    pub params: LightParams,
    /// The file's light had to be changed to fit: a spot became a point light, or a colour or
    /// intensity was out of range.
    pub adjusted: bool,
}

/// Converts a glTF light.
pub(crate) fn from_gltf(light: &Light) -> ReadLight {
    let mut adjusted = false;
    let extras = extras_of(light);
    let mut kind = match light.kind() {
        Kind::Directional => LightKind::Sun,
        Kind::Point => LightKind::Point,
        Kind::Spot { .. } => {
            adjusted = true;
            LightKind::Point
        }
    };
    // A point light may stand for an area light written by Space3D.
    if kind == LightKind::Point
        && !adjusted
        && extras.get("kind").and_then(Value::as_str) == Some(LightKind::Area.id())
    {
        kind = LightKind::Area;
    }
    let mut params = LightParams::new(kind);
    let color = light.color();
    params.color = color.map(|c| {
        let fitted = if c.is_finite() {
            c.clamp(0.0, 1.0)
        } else {
            1.0
        };
        adjusted |= fitted != c;
        fitted
    });
    let intensity = light.intensity();
    let max = kind.max_intensity();
    params.intensity = if intensity.is_finite() {
        intensity.clamp(0.0, max)
    } else {
        params.intensity
    };
    adjusted |= params.intensity != intensity;
    for (field, slot) in [("size", &mut params.size), ("height", &mut params.height)] {
        if let Some(value) = extras.get(field).and_then(Value::as_f64) {
            *slot = value as f32;
        }
    }
    // An extras value out of range (a hand-edited file) falls back to the kind's usual look.
    if params.validate().is_err() {
        let usual = LightParams::new(kind);
        params.size = usual.size;
        params.height = usual.height;
    }
    ReadLight { params, adjusted }
}

/// What Space3D wrote under `extras.space3d`, or an empty object.
fn extras_of(light: &Light) -> Value {
    let Some(raw) = light.extras() else {
        return Value::Null;
    };
    serde_json::from_str::<Value>(raw.get())
        .ok()
        .and_then(|v| v.get("space3d").cloned())
        .unwrap_or(Value::Null)
}

/// The glTF light for `light`, named `name`. An area light is written as a point light (the
/// extension has no rectangle); its kind and size go to `extras`.
pub(crate) fn to_json(name: &str, light: &LightParams) -> Value {
    let kind = match light.kind {
        LightKind::Sun => "directional",
        LightKind::Point | LightKind::Area => "point",
    };
    json!({
        "name": name,
        "type": kind,
        "color": light.color,
        "intensity": light.intensity,
        "extras": {"space3d": {
            "kind": light.kind.id(),
            "size": light.size,
            "height": light.height,
        }},
    })
}
