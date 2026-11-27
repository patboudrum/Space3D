//! Style presets: named sets of parameter values a generator can be switched to in one click.
//!
//! A preset is plain data (`Preset`): a generator id and the values to set. Applying one to a
//! [`Recipe`] changes parameters only — the seed stays, and parameters the user locked keep
//! their value, as for a re-roll. A preset lists **every** parameter of its generator, so the
//! result does not depend on what the recipe held before (apart from the locks).

use crate::generator::GenError;
use crate::params::ParamValue;
use crate::recipe::Recipe;

/// One value of a preset, in a form that can live in a `static`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Value {
    Float(f64),
    Int(i64),
    Bool(bool),
    Choice(&'static str),
}

impl Value {
    fn to_param(self) -> ParamValue {
        match self {
            Value::Float(v) => ParamValue::Float(v),
            Value::Int(v) => ParamValue::Int(v),
            Value::Bool(v) => ParamValue::Bool(v),
            Value::Choice(v) => ParamValue::Choice(v.to_owned()),
        }
    }
}

/// A named look for a generator.
#[derive(Debug, Clone, Copy)]
pub struct Preset {
    /// Stable id (`snake_case`); the stem of its i18n key, see [`Preset::label_key`].
    pub id: &'static str,
    /// The generator it belongs to.
    pub generator: &'static str,
    pub(crate) values: &'static [(&'static str, Value)],
}

impl Preset {
    /// The i18n key of this preset's name (`gen-preset-<generator>-<id>`).
    pub fn label_key(&self) -> String {
        format!("gen-preset-{}-{}", self.generator, self.id)
    }

    /// The parameters this preset sets, as `(parameter id, value)`.
    pub fn values(&self) -> impl Iterator<Item = (&'static str, ParamValue)> {
        self.values.iter().map(|&(id, v)| (id, v.to_param()))
    }
}

use Value::{Bool, Choice, Float, Int};

/// Wedge hull, straight wings, many panels, several antennas, few windows.
const MILITARY: Preset = Preset {
    id: "military",
    generator: "ship",
    values: &[
        ("hull", Choice("wedge")),
        ("length", Float(18.0)),
        ("beam", Float(0.28)),
        ("depth", Float(0.4)),
        ("sections", Int(8)),
        ("chamfer", Float(0.55)),
        ("bluntness", Float(0.1)),
        ("irregularity", Float(0.15)),
        ("wings", Choice("straight")),
        ("wing_span", Float(0.4)),
        ("engines", Int(3)),
        ("engine_size", Float(0.6)),
        ("bridge", Bool(true)),
        ("panels", Float(1.0)),
        ("windows", Float(0.15)),
        ("antennas", Int(3)),
        ("lights", Bool(true)),
        ("modules", Int(0)),
        ("greebles", Float(0.0)),
        ("legs", Int(0)),
        ("pods", Int(0)),
    ],
};

/// Long, tall box hull, no wings, big engines.
const CARGO: Preset = Preset {
    id: "cargo",
    generator: "ship",
    values: &[
        ("hull", Choice("brick")),
        ("length", Float(28.0)),
        ("beam", Float(0.22)),
        ("depth", Float(0.7)),
        ("sections", Int(6)),
        ("chamfer", Float(0.15)),
        ("bluntness", Float(0.7)),
        ("irregularity", Float(0.1)),
        ("wings", Choice("none")),
        ("wing_span", Float(0.1)),
        ("engines", Int(4)),
        ("engine_size", Float(0.85)),
        ("bridge", Bool(true)),
        ("panels", Float(0.8)),
        ("windows", Float(0.3)),
        ("antennas", Int(2)),
        ("lights", Bool(true)),
        ("modules", Int(0)),
        ("greebles", Float(0.0)),
        ("legs", Int(0)),
        ("pods", Int(0)),
    ],
};

/// Smooth cigar, swept fins, rows of windows, nothing sticking out.
const SLEEK: Preset = Preset {
    id: "sleek",
    generator: "ship",
    values: &[
        ("hull", Choice("cigar")),
        ("length", Float(14.0)),
        ("beam", Float(0.2)),
        ("depth", Float(0.3)),
        ("sections", Int(10)),
        ("chamfer", Float(0.2)),
        ("bluntness", Float(0.05)),
        ("irregularity", Float(0.0)),
        ("wings", Choice("swept")),
        ("wing_span", Float(0.45)),
        ("engines", Int(2)),
        ("engine_size", Float(0.5)),
        ("bridge", Bool(false)),
        ("panels", Float(0.1)),
        ("windows", Float(0.85)),
        ("antennas", Int(1)),
        ("lights", Bool(true)),
        ("modules", Int(0)),
        ("greebles", Float(0.0)),
        ("legs", Int(0)),
        ("pods", Int(0)),
    ],
};

/// Hammer head, heavily chamfered and irregular, bare of man-made details.
const ALIEN: Preset = Preset {
    id: "alien",
    generator: "ship",
    values: &[
        ("hull", Choice("hammer")),
        ("length", Float(16.0)),
        ("beam", Float(0.35)),
        ("depth", Float(0.35)),
        ("sections", Int(12)),
        ("chamfer", Float(0.75)),
        ("bluntness", Float(0.5)),
        ("irregularity", Float(0.9)),
        ("wings", Choice("none")),
        ("wing_span", Float(0.5)),
        ("engines", Int(1)),
        ("engine_size", Float(1.0)),
        ("bridge", Bool(false)),
        ("panels", Float(0.0)),
        ("windows", Float(0.0)),
        ("antennas", Int(0)),
        ("lights", Bool(false)),
        ("modules", Int(0)),
        ("greebles", Float(0.0)),
        ("legs", Int(0)),
        ("pods", Int(0)),
    ],
};

static ALL: [Preset; 4] = [MILITARY, CARGO, SLEEK, ALIEN];

/// Every preset, in display order.
pub fn presets() -> &'static [Preset] {
    &ALL
}

/// The presets of generator `generator` (empty if it has none).
pub fn presets_for(generator: &str) -> impl Iterator<Item = &'static Preset> {
    let generator = generator.to_owned();
    ALL.iter().filter(move |p| p.generator == generator)
}

impl Recipe {
    /// This recipe switched to preset `id` of its generator: the seed is kept, locked
    /// parameters keep their value, every other parameter takes the preset's.
    pub fn with_preset(&self, id: &str) -> Result<Self, GenError> {
        let mut next = self.validated()?;
        let preset = presets_for(&next.generator)
            .find(|p| p.id == id)
            .ok_or_else(|| {
                GenError::Recipe(format!("`{}` has no preset `{id}`", next.generator))
            })?;
        for (param, value) in preset.values() {
            if !next.locked.contains(param) {
                next.params.set(param, value);
            }
        }
        next.validated()
    }
}
