//! A library of ready-made material looks (metals, paints, polymers, emissives, lit windows).
//!
//! Presets are plain data: picking one builds an ordinary [`Material`] that the scene then owns
//! and the user can edit freely, so a preset never changes under a project that used it. The
//! base colours of metals are measured reflectances (linear RGB, F0); paints and polymers are
//! typical albedos. Display names are not stored here: each preset has a stable `id` the UI maps
//! to a translated text (`mat-preset-<id>`).

use crate::emission_map::{EmissionMap, EmissionPattern};
use crate::hull::Hull;
use crate::material::Material;

/// Kind of a preset, used to group the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresetCategory {
    /// Bare metals.
    Metal,
    /// Painted and lacquered hulls.
    Paint,
    /// Plastics, rubber and ceramics.
    Polymer,
    /// Lights, neon, screens.
    Emissive,
    /// Painted hulls with procedural plating, panel lines, wear and dirt.
    Hull,
    /// Dark hulls with lit window grids and light strips (procedural emission map).
    Windows,
}

impl PresetCategory {
    /// Every category, in menu order.
    pub const ALL: [PresetCategory; 6] = [
        PresetCategory::Metal,
        PresetCategory::Paint,
        PresetCategory::Polymer,
        PresetCategory::Emissive,
        PresetCategory::Hull,
        PresetCategory::Windows,
    ];

    /// Stable id (used to build translation keys).
    pub fn id(self) -> &'static str {
        match self {
            PresetCategory::Metal => "metal",
            PresetCategory::Paint => "paint",
            PresetCategory::Polymer => "polymer",
            PresetCategory::Emissive => "emissive",
            PresetCategory::Hull => "hull",
            PresetCategory::Windows => "windows",
        }
    }
}

/// One ready-made look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialPreset {
    /// Stable identifier, unique in [`PRESETS`].
    pub id: &'static str,
    /// Menu group.
    pub category: PresetCategory,
    /// Linear base colour.
    pub base_color: [f32; 3],
    /// 0 = dielectric, 1 = metal.
    pub metallic: f32,
    /// Surface roughness.
    pub roughness: f32,
    /// Clear coat strength (0 = none).
    pub clearcoat: f32,
    /// Clear coat roughness.
    pub clearcoat_roughness: f32,
    /// Linear emitted colour (black = does not glow).
    pub emission: [f32; 3],
    /// Multiplier of `emission`.
    pub emission_strength: f32,
    /// Procedural hull layers ([`Hull::OFF`] for everything but the hull presets).
    pub hull: Hull,
    /// Lit areas of the emission ([`EmissionMap::SOLID`] for everything but the window presets).
    pub emission_map: EmissionMap,
}

impl MaterialPreset {
    /// A new material with this look, named `name`.
    pub fn material(&self, name: impl Into<String>) -> Material {
        let mut m = Material::new(name);
        m.base_color = self.base_color;
        m.metallic = self.metallic;
        m.roughness = self.roughness;
        m.clearcoat = self.clearcoat;
        m.clearcoat_roughness = self.clearcoat_roughness;
        m.emission = self.emission;
        m.emission_strength = self.emission_strength;
        m.hull = self.hull;
        m.emission_map = self.emission_map;
        m
    }
}

const fn metal(id: &'static str, base_color: [f32; 3], roughness: f32) -> MaterialPreset {
    MaterialPreset {
        id,
        category: PresetCategory::Metal,
        base_color,
        metallic: 1.0,
        roughness,
        clearcoat: 0.0,
        clearcoat_roughness: 0.1,
        emission: [0.0; 3],
        emission_strength: 1.0,
        hull: Hull::OFF,
        emission_map: EmissionMap::SOLID,
    }
}

/// A painted dielectric; `coat > 0` makes it a lacquer.
const fn paint(
    id: &'static str,
    base_color: [f32; 3],
    roughness: f32,
    coat: f32,
) -> MaterialPreset {
    MaterialPreset {
        id,
        category: PresetCategory::Paint,
        base_color,
        metallic: 0.0,
        roughness,
        clearcoat: coat,
        clearcoat_roughness: 0.04,
        emission: [0.0; 3],
        emission_strength: 1.0,
        hull: Hull::OFF,
        emission_map: EmissionMap::SOLID,
    }
}

const fn polymer(
    id: &'static str,
    base_color: [f32; 3],
    roughness: f32,
    coat: f32,
) -> MaterialPreset {
    MaterialPreset {
        category: PresetCategory::Polymer,
        ..paint(id, base_color, roughness, coat)
    }
}

/// A light source: a dark body that glows with `color` at `strength`.
const fn glow(id: &'static str, color: [f32; 3], strength: f32) -> MaterialPreset {
    MaterialPreset {
        id,
        category: PresetCategory::Emissive,
        base_color: [0.04, 0.04, 0.04],
        metallic: 0.0,
        roughness: 0.4,
        clearcoat: 0.0,
        clearcoat_roughness: 0.1,
        emission: color,
        emission_strength: strength,
        hull: Hull::OFF,
        emission_map: EmissionMap::SOLID,
    }
}

/// A dark painted hull whose emission is cut into `pattern` (`cell`, `fill`, `lit` fraction).
const fn lights(
    id: &'static str,
    (color, strength): ([f32; 3], f32),
    (pattern, cell_size, fill, lit): (EmissionPattern, f32, f32, f32),
) -> MaterialPreset {
    MaterialPreset {
        category: PresetCategory::Windows,
        base_color: [0.05, 0.055, 0.065],
        roughness: 0.4,
        emission: color,
        emission_strength: strength,
        emission_map: EmissionMap {
            pattern,
            cell_size,
            aspect: 1.6,
            fill,
            lit,
            variation: 0.4,
            seed: 3,
        },
        ..paint(id, [0.05, 0.055, 0.065], 0.4, 0.0)
    }
}

/// A painted hull: `paint` plus procedural layers `(plates, plate size, variation, wear, dirt)`.
const fn hull(
    id: &'static str,
    (base_color, roughness, coat): ([f32; 3], f32, f32),
    (plates, plate_size, variation, wear, dirt): (f32, f32, f32, f32, f32),
) -> MaterialPreset {
    MaterialPreset {
        category: PresetCategory::Hull,
        hull: Hull {
            plates,
            plate_size,
            line_width: 0.03,
            variation,
            wear,
            dirt,
            seed: 7,
        },
        ..paint(id, base_color, roughness, coat)
    }
}

/// Every preset, grouped by category in menu order.
pub const PRESETS: &[MaterialPreset] = &[
    metal("chrome", [0.55, 0.56, 0.55], 0.05),
    metal("polished-aluminium", [0.91, 0.92, 0.92], 0.15),
    metal("brushed-aluminium", [0.91, 0.92, 0.92], 0.4),
    metal("steel", [0.56, 0.57, 0.58], 0.3),
    metal("gunmetal", [0.2, 0.21, 0.23], 0.35),
    metal("titanium", [0.54, 0.5, 0.45], 0.35),
    metal("gold", [1.0, 0.71, 0.29], 0.2),
    metal("copper", [0.95, 0.64, 0.54], 0.25),
    metal("brass", [0.89, 0.68, 0.31], 0.3),
    paint("hull-white", [0.8, 0.8, 0.78], 0.45, 0.0),
    paint("hull-grey", [0.18, 0.2, 0.22], 0.55, 0.0),
    paint("safety-orange", [0.85, 0.25, 0.03], 0.5, 0.0),
    paint("matte-black", [0.02, 0.02, 0.02], 0.8, 0.0),
    paint("lacquer-red", [0.6, 0.02, 0.02], 0.3, 1.0),
    paint("lacquer-blue", [0.02, 0.08, 0.45], 0.3, 1.0),
    paint("lacquer-black", [0.01, 0.01, 0.012], 0.3, 1.0),
    polymer("white-plastic", [0.8, 0.8, 0.8], 0.4, 0.0),
    polymer("rubber", [0.03, 0.03, 0.03], 0.9, 0.0),
    polymer("white-ceramic", [0.85, 0.85, 0.82], 0.2, 0.5),
    glow("neon-cyan", [0.1, 0.9, 1.0], 6.0),
    glow("window-orange", [1.0, 0.55, 0.15], 4.0),
    glow("warm-white", [1.0, 0.9, 0.7], 8.0),
    glow("alert-red", [1.0, 0.05, 0.03], 5.0),
    glow("screen-green", [0.1, 1.0, 0.3], 3.0),
    hull(
        "hull-clean-white",
        ([0.8, 0.8, 0.78], 0.4, 0.3),
        (0.7, 2.0, 0.25, 0.0, 0.05),
    ),
    hull(
        "hull-military-grey",
        ([0.16, 0.18, 0.2], 0.55, 0.0),
        (1.0, 1.5, 0.35, 0.3, 0.25),
    ),
    hull(
        "hull-stealth-black",
        ([0.025, 0.027, 0.03], 0.35, 0.5),
        (0.6, 1.0, 0.2, 0.1, 0.05),
    ),
    hull(
        "hull-worn-freighter",
        ([0.38, 0.27, 0.14], 0.6, 0.0),
        (0.9, 2.5, 0.5, 0.6, 0.6),
    ),
    hull(
        "hull-battle-damaged",
        ([0.3, 0.32, 0.3], 0.6, 0.0),
        (1.0, 1.2, 0.4, 0.9, 0.8),
    ),
    hull(
        "hull-orange-industrial",
        ([0.8, 0.28, 0.04], 0.5, 0.0),
        (0.8, 3.0, 0.3, 0.4, 0.35),
    ),
    lights(
        "windows-orange",
        ([1.0, 0.5, 0.1], 4.0),
        (EmissionPattern::Windows, 0.5, 0.55, 0.75),
    ),
    lights(
        "windows-warm-dense",
        ([1.0, 0.8, 0.5], 3.0),
        (EmissionPattern::Windows, 0.3, 0.6, 0.9),
    ),
    lights(
        "windows-cool-sparse",
        ([0.5, 0.8, 1.0], 2.5),
        (EmissionPattern::Windows, 0.5, 0.5, 0.35),
    ),
    lights(
        "strip-orange",
        ([1.0, 0.5, 0.1], 5.0),
        (EmissionPattern::Bands, 0.4, 0.15, 1.0),
    ),
    lights(
        "strip-cyan",
        ([0.1, 0.9, 1.0], 6.0),
        (EmissionPattern::Bands, 0.4, 0.1, 1.0),
    ),
];

/// The preset called `id`.
pub fn preset(id: &str) -> Option<&'static MaterialPreset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// The presets of one category, in menu order.
pub fn presets_in(category: PresetCategory) -> impl Iterator<Item = &'static MaterialPreset> {
    PRESETS.iter().filter(move |p| p.category == category)
}
