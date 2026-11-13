//! Parameter schemas and values: what a generator exposes, and how it is validated.
//!
//! A generator describes its parameters with a static [`ParamDef`] list. The UI builds its
//! widgets from that list (labels come from i18n keys derived from the ids, see
//! [`ParamDef::label_key`]), files store plain [`ParamValue`]s, and [`Params::normalized`] is the
//! single gate that turns whatever was stored or typed into values a generator can trust.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::rng::GenRng;

/// The type and limits of one parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamKind {
    /// A real number in `min..=max`.
    Float {
        /// Smallest accepted value.
        min: f64,
        /// Largest accepted value.
        max: f64,
        /// Value of a fresh generator.
        default: f64,
    },
    /// An integer in `min..=max`.
    Int {
        /// Smallest accepted value.
        min: i64,
        /// Largest accepted value.
        max: i64,
        /// Value of a fresh generator.
        default: i64,
    },
    /// On / off.
    Bool {
        /// Value of a fresh generator.
        default: bool,
    },
    /// One of a fixed list of named options.
    Choice {
        /// Option ids, in display order (never translated: they are what files store).
        options: &'static [&'static str],
        /// Option of a fresh generator (must be in `options`).
        default: &'static str,
    },
}

/// One parameter of a generator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamDef {
    /// Stable id (`snake_case`); stored in project files, so never rename it lightly.
    pub id: &'static str,
    /// Type and limits.
    pub kind: ParamKind,
}

/// The value of a parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamValue {
    /// A real number.
    Float(f64),
    /// An integer.
    Int(i64),
    /// A flag.
    Bool(bool),
    /// The id of one option.
    Choice(String),
}

/// Why a parameter set was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ParamError {
    /// The generator has no such parameter.
    #[error("unknown parameter `{0}`")]
    Unknown(String),
    /// The value has the wrong type for the parameter.
    #[error("parameter `{0}` has the wrong type")]
    WrongType(String),
    /// A number is NaN, infinite or outside the allowed range.
    #[error("parameter `{0}` is out of range")]
    OutOfRange(String),
    /// A choice that is not one of the options.
    #[error("parameter `{id}` has no option `{value}`")]
    UnknownOption {
        /// The parameter.
        id: String,
        /// The refused option.
        value: String,
    },
}

impl ParamDef {
    /// The i18n key of this parameter's label for generator `generator`.
    pub fn label_key(&self, generator: &str) -> String {
        format!("gen-{generator}-{}", self.id.replace('_', "-"))
    }

    /// The i18n key of the label of option `option` of a choice parameter.
    pub fn option_key(&self, generator: &str, option: &str) -> String {
        format!("{}-{}", self.label_key(generator), option.replace('_', "-"))
    }

    /// The value of a fresh generator.
    pub fn default_value(&self) -> ParamValue {
        match self.kind {
            ParamKind::Float { default, .. } => ParamValue::Float(default),
            ParamKind::Int { default, .. } => ParamValue::Int(default),
            ParamKind::Bool { default } => ParamValue::Bool(default),
            ParamKind::Choice { default, .. } => ParamValue::Choice(default.to_owned()),
        }
    }

    /// Checks `value` against the type and limits.
    pub fn check(&self, value: &ParamValue) -> Result<(), ParamError> {
        let id = || self.id.to_owned();
        match (self.kind, value) {
            (ParamKind::Float { min, max, .. }, ParamValue::Float(v)) => {
                // `contains` is false for NaN, so NaN and infinities are refused too.
                if (min..=max).contains(v) {
                    Ok(())
                } else {
                    Err(ParamError::OutOfRange(id()))
                }
            }
            (ParamKind::Int { min, max, .. }, ParamValue::Int(v)) => {
                if (min..=max).contains(v) {
                    Ok(())
                } else {
                    Err(ParamError::OutOfRange(id()))
                }
            }
            (ParamKind::Bool { .. }, ParamValue::Bool(_)) => Ok(()),
            (ParamKind::Choice { options, .. }, ParamValue::Choice(v)) => {
                if options.contains(&v.as_str()) {
                    Ok(())
                } else {
                    Err(ParamError::UnknownOption {
                        id: id(),
                        value: v.clone(),
                    })
                }
            }
            _ => Err(ParamError::WrongType(id())),
        }
    }

    /// A uniformly random valid value (used by re-roll).
    pub fn random(&self, rng: &mut GenRng) -> ParamValue {
        match self.kind {
            ParamKind::Float { min, max, .. } => ParamValue::Float(rng.range(min, max).min(max)),
            ParamKind::Int { min, max, .. } => ParamValue::Int(rng.int_range(min, max)),
            ParamKind::Bool { .. } => ParamValue::Bool(rng.chance(0.5)),
            ParamKind::Choice { options, .. } => {
                ParamValue::Choice(options[rng.index(options.len())].to_owned())
            }
        }
    }
}

/// The values of a generator's parameters, by id (a sorted map: stable order everywhere).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Params(BTreeMap<String, ParamValue>);

impl Params {
    /// Every parameter of `schema` at its default.
    pub fn defaults(schema: &[ParamDef]) -> Self {
        Self(
            schema
                .iter()
                .map(|d| (d.id.to_owned(), d.default_value()))
                .collect(),
        )
    }

    /// Validates against `schema`: unknown ids, wrong types and out-of-range values are
    /// refused; missing parameters take their default. The result holds **every** parameter.
    pub fn normalized(&self, schema: &[ParamDef]) -> Result<Self, ParamError> {
        if let Some(id) = self.0.keys().find(|k| !schema.iter().any(|d| d.id == *k)) {
            return Err(ParamError::Unknown(id.clone()));
        }
        let mut out = BTreeMap::new();
        for def in schema {
            let value = match self.0.get(def.id) {
                Some(value) => {
                    def.check(value)?;
                    value.clone()
                }
                None => def.default_value(),
            };
            out.insert(def.id.to_owned(), value);
        }
        Ok(Self(out))
    }

    /// The value of parameter `id`.
    pub fn get(&self, id: &str) -> Option<&ParamValue> {
        self.0.get(id)
    }

    /// Sets parameter `id` (not validated: see [`Params::normalized`]).
    pub fn set(&mut self, id: &str, value: ParamValue) {
        self.0.insert(id.to_owned(), value);
    }

    /// All values, sorted by id.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ParamValue)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// A float parameter (`0.0` if absent or of another type, which a normalised set never is).
    pub fn float(&self, id: &str) -> f64 {
        match self.0.get(id) {
            Some(ParamValue::Float(v)) => *v,
            _ => 0.0,
        }
    }

    /// An integer parameter (`0` if absent or of another type).
    pub fn int(&self, id: &str) -> i64 {
        match self.0.get(id) {
            Some(ParamValue::Int(v)) => *v,
            _ => 0,
        }
    }

    /// A flag (`false` if absent or of another type).
    pub fn bool(&self, id: &str) -> bool {
        matches!(self.0.get(id), Some(ParamValue::Bool(true)))
    }

    /// The chosen option id of a choice parameter (`""` if absent or of another type).
    pub fn choice(&self, id: &str) -> &str {
        match self.0.get(id) {
            Some(ParamValue::Choice(v)) => v,
            _ => "",
        }
    }
}
