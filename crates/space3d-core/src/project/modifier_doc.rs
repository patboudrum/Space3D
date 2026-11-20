//! On-disk form of a modifier stack (format version 3; array rotation added in version 22, array merge in 23, mirror offset in 24, mirror normal in 25, mirror link in 26, mirror clip in 27, boolean in 28).

use glam::DVec3;
use serde::{Deserialize, Serialize};

use space3d_mesh::{
    ArrayParams, Axis, BooleanOp, BooleanParams, ClipSide, MirrorParams, Modifier, ModifierKind,
    PlaneLink,
};

use super::ProjectError;

fn enabled() -> bool {
    true
}

fn z_axis() -> String {
    "z".to_owned()
}

fn is_z(axis: &String) -> bool {
    axis == "z"
}

fn default_merge_distance() -> f64 {
    ArrayParams::default().merge_distance
}

fn is_default_distance(n: &f64) -> bool {
    *n == default_merge_distance()
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(n: &f64) -> bool {
    *n == 0.0
}

fn off() -> String {
    "off".to_owned()
}

fn is_off(side: &String) -> bool {
    side == "off"
}

fn is_origin(v: &[f64; 3]) -> bool {
    *v == [0.0; 3]
}

/// The object a mirror plane follows (format version 26).
#[derive(Serialize, Deserialize)]
pub(super) struct LinkDoc {
    /// Raw id of the followed node.
    object: u64,
    /// `"x"`, `"y"` or `"z"`: the axis of that node the plane is perpendicular to.
    axis: String,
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
        /// Position of the plane along the axis (format version 24).
        #[serde(default, skip_serializing_if = "is_zero")]
        offset: f64,
        /// Free plane normal instead of the axis (format version 25).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        normal: Option<[f64; 3]>,
        /// Live link to another object (format version 26).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<LinkDoc>,
        /// Cut at the plane before mirroring: `"positive"` or `"negative"` keeps that side (format
        /// version 27).
        #[serde(default = "off", skip_serializing_if = "is_off")]
        clip: String,
        merge: bool,
        merge_distance: f64,
    },
    Array {
        #[serde(default = "enabled")]
        enabled: bool,
        count: u32,
        relative: [f64; 3],
        constant: [f64; 3],
        /// Axis of the per-copy turn, `"x"`, `"y"` or `"z"` (format version 22).
        #[serde(default = "z_axis", skip_serializing_if = "is_z")]
        rotation_axis: String,
        /// Turn per copy, in degrees (format version 22).
        #[serde(default, skip_serializing_if = "is_zero")]
        angle: f64,
        /// A point of the rotation axis (format version 22).
        #[serde(default, skip_serializing_if = "is_origin")]
        pivot: [f64; 3],
        /// Weld the copies where they touch (format version 23).
        #[serde(default, skip_serializing_if = "is_false")]
        merge: bool,
        /// Welding distance of an array (format version 23).
        #[serde(
            default = "default_merge_distance",
            skip_serializing_if = "is_default_distance"
        )]
        merge_distance: f64,
    },
    /// A boolean with another object (format version 28).
    Boolean {
        #[serde(default = "enabled")]
        enabled: bool,
        /// `"union"`, `"difference"` or `"intersection"`.
        op: String,
        /// Raw id of the tool node (a node absent from the file loads, and is reported when the
        /// stack is evaluated).
        tool: u64,
    },
}

fn op_id(op: BooleanOp) -> &'static str {
    match op {
        BooleanOp::Union => "union",
        BooleanOp::Difference => "difference",
        BooleanOp::Intersection => "intersection",
    }
}

impl ModifierDoc {
    pub(super) fn from_modifier(m: &Modifier) -> Self {
        match &m.kind {
            ModifierKind::Mirror(p) => Self::Mirror {
                enabled: m.enabled,
                axis: p.axis.id().to_owned(),
                offset: p.offset,
                normal: p.normal.map(|n| n.to_array()),
                link: p.link.map(|l| LinkDoc {
                    object: l.object,
                    axis: l.axis.id().to_owned(),
                }),
                clip: p.clip.id().to_owned(),
                merge: p.merge,
                merge_distance: p.merge_distance,
            },
            ModifierKind::Array(p) => Self::Array {
                enabled: m.enabled,
                count: p.count,
                relative: p.relative.to_array(),
                constant: p.constant.to_array(),
                rotation_axis: p.rotation_axis.id().to_owned(),
                angle: p.angle,
                pivot: p.pivot.to_array(),
                merge: p.merge,
                merge_distance: p.merge_distance,
            },
            ModifierKind::Boolean(p) => Self::Boolean {
                enabled: m.enabled,
                op: op_id(p.op).to_owned(),
                tool: p.tool,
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
                offset,
                normal,
                link,
                clip,
                merge,
                merge_distance,
            } => Modifier {
                enabled: *enabled,
                kind: ModifierKind::Mirror(MirrorParams {
                    axis: Axis::from_id(axis)
                        .ok_or_else(|| invalid(format!("unknown mirror axis `{axis}`")))?,
                    offset: *offset,
                    normal: normal.map(DVec3::from_array),
                    link: link
                        .as_ref()
                        .map(|l| {
                            Axis::from_id(&l.axis)
                                .map(|axis| PlaneLink {
                                    object: l.object,
                                    axis,
                                })
                                .ok_or_else(|| invalid(format!("unknown link axis `{}`", l.axis)))
                        })
                        .transpose()?,
                    clip: ClipSide::from_id(clip)
                        .ok_or_else(|| invalid(format!("unknown mirror clip `{clip}`")))?,
                    merge: *merge,
                    merge_distance: *merge_distance,
                }),
            },
            Self::Array {
                enabled,
                count,
                relative,
                constant,
                rotation_axis,
                angle,
                pivot,
                merge,
                merge_distance,
            } => Modifier {
                enabled: *enabled,
                kind: ModifierKind::Array(ArrayParams {
                    count: *count,
                    relative: DVec3::from_array(*relative),
                    constant: DVec3::from_array(*constant),
                    rotation_axis: Axis::from_id(rotation_axis).ok_or_else(|| {
                        invalid(format!("unknown rotation axis `{rotation_axis}`"))
                    })?,
                    angle: *angle,
                    pivot: DVec3::from_array(*pivot),
                    merge: *merge,
                    merge_distance: *merge_distance,
                }),
            },
            Self::Boolean { enabled, op, tool } => Modifier {
                enabled: *enabled,
                kind: ModifierKind::Boolean(BooleanParams {
                    op: BooleanOp::ALL
                        .into_iter()
                        .find(|&o| op_id(o) == op)
                        .ok_or_else(|| invalid(format!("unknown boolean operation `{op}`")))?,
                    tool: *tool,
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
