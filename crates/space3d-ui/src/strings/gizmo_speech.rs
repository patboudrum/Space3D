//! What a screen reader says about the transform gizmo of the 3D view (E9.6m).

use space3d_i18n::{Language, language, t, t_args};

/// A number as spoken in the current language: decimal comma in French, no "-0,00".
pub fn number(value: f64, decimals: usize) -> String {
    let mut text = format!("{value:.decimals$}");
    if text.starts_with('-') && text.bytes().all(|b| matches!(b, b'-' | b'0' | b'.')) {
        text.remove(0);
    }
    match language() {
        Language::Fr => text.replace('.', ","),
        Language::En => text,
    }
}

/// Name of the gizmo: "Gizmo Move, Cube" (or the faces selected in it).
pub fn gizmo_name(tool: &str, object: &str, faces: bool) -> String {
    let key = if faces {
        "gizmo-name-faces"
    } else {
        "gizmo-name"
    };
    t_args(key, &[("tool", tool), ("object", object)])
}

/// Name of one handle, with the value it holds when it is known.
pub fn gizmo_handle(axis: &str, kind: Option<(Kind, &str)>) -> String {
    match kind {
        Some((kind, value)) => t_args(
            "gizmo-handle-value",
            &[("axis", axis), ("kind", &kind_name(kind)), ("value", value)],
        ),
        None => t_args("gizmo-handle", &[("axis", axis)]),
    }
}

/// Name of the handle that scales the three axes together.
pub fn gizmo_handle_all(value: Option<&str>) -> String {
    match value {
        Some(value) => t_args("gizmo-handle-all-value", &[("value", value)]),
        None => t("gizmo-handle-all"),
    }
}

/// What a gizmo value is: where the object is, how it is turned, how big it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Position,
    Rotation,
    Scale,
}

fn kind_name(kind: Kind) -> String {
    t(match kind {
        Kind::Position => "gizmo-kind-position",
        Kind::Rotation => "gizmo-kind-rotation",
        Kind::Scale => "gizmo-kind-scale",
    })
}

/// The three values of a transform, as "x ; y ; z" under their name ("Position 0 ; 1 ; 2").
pub fn gizmo_values(kind: Kind, values: [&str; 3]) -> String {
    let key = match kind {
        Kind::Position => "gizmo-values-position",
        Kind::Rotation => "gizmo-values-rotation",
        Kind::Scale => "gizmo-values-scale",
    };
    t_args(key, &[("values", &values.join(" ; "))])
}

/// Which keys drive a handle and by how much (the description of the handle).
pub fn gizmo_keys(plus: &str, more: &str, minus: &str, less: &str) -> String {
    t_args(
        "gizmo-keys",
        &[
            ("plus", plus),
            ("more", more),
            ("minus", minus),
            ("less", less),
        ],
    )
}

/// The name of a key the gizmo uses: `"right"`, `"left"`, `"up"`, `"down"`, `"page-up"`,
/// `"page-down"`, `"home"` or `"end"`.
pub fn gizmo_key(key: &str) -> String {
    t(&format!("gizmo-key-{key}"))
}

/// What a step did, said once it is done: "Moved on X, +0.1".
pub fn gizmo_did(kind: Kind, axis: Option<&str>, amount: &str) -> String {
    let key = match (kind, axis.is_some()) {
        (Kind::Position, _) => "gizmo-did-move",
        (Kind::Rotation, _) => "gizmo-did-rotate",
        (Kind::Scale, true) => "gizmo-did-scale",
        (Kind::Scale, false) => "gizmo-did-scale-all",
    };
    t_args(
        key,
        &[("axis", axis.unwrap_or_default()), ("amount", amount)],
    )
}

/// A step's announcement: what it did, then (for an object) the values it leaves.
pub fn gizmo_said(did: &str, state: Option<&str>) -> String {
    match state {
        Some(state) => t_args("gizmo-said", &[("did", did), ("state", state)]),
        None => t_args("gizmo-said-bare", &[("did", did)]),
    }
}
