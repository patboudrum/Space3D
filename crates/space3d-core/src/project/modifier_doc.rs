//! On-disk form of a modifier stack (format version 3).

use glam::DVec3;
use serde::{Deserialize, Serialize};

use space3d_mesh::{ArrayParams, Axis, MirrorParams, Modifier, ModifierKind};

use super::ProjectError;

fn enabled() -> bool {
    true
}

/// One modifier of a node, tagged by `type`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum ModifierDoc {
    Mirror {
        #[serde(default = "enabled")]
        enabled: bool,
        /// `"x"`, `"y"` or `"z"`.
        axis: String,
        merge: bool,
        merge_distance: f64,
    },
    Array {
        #[serde(default = "enabled")]
        enabled: bool,
        count: u32,
        relative: [f64; 3],
        constant: [f64; 3],
    },
}

impl ModifierDoc {
    pub(super) fn from_modifier(m: &Modifier) -> Self {
        match &m.kind {
            ModifierKind::Mirror(p) => Self::Mirror {
                enabled: m.enabled,
                axis: p.axis.id().to_owned(),
                merge: p.merge,
                merge_distance: p.merge_distance,
            },
            ModifierKind::Array(p) => Self::Array {
                enabled: m.enabled,
                count: p.count,
                relative: p.relative.to_array(),
                constant: p.constant.to_array(),
            },
        }
    }

    /// The modifier, with its parameters checked (a bad file is refused, not half-loaded).
    pub(super) fn to_modifier(&self, node: u64) -> Result<Modifier, ProjectError> {
        let invalid = |why: String| ProjectError::Invalid(format!("node {node}: {why}"));
        let modifier = match self {
            Self::Mirror {
                enabled,
                axis,
                merge,
                merge_distance,
            } => Modifier {
                enabled: *enabled,
                kind: ModifierKind::Mirror(MirrorParams {
                    axis: Axis::from_id(axis)
                        .ok_or_else(|| invalid(format!("unknown mirror axis `{axis}`")))?,
                    merge: *merge,
                    merge_distance: *merge_distance,
                }),
            },
            Self::Array {
                enabled,
                count,
                relative,
                constant,
            } => Modifier {
                enabled: *enabled,
                kind: ModifierKind::Array(ArrayParams {
                    count: *count,
                    relative: DVec3::from_array(*relative),
                    constant: DVec3::from_array(*constant),
                }),
            },
        };
        modifier
            .check()
            .map_err(|e| invalid(format!("invalid modifier: {e}")))?;
        Ok(modifier)
    }
}

/// `true` if every number of the stack is finite (checked before writing).
pub(super) fn all_finite(modifiers: &[Modifier]) -> bool {
    modifiers.iter().all(|m| m.check().is_ok())
}
