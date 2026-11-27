//! User-facing texts of the shell, looked up in the Fluent files of `space3d-i18n`.
//!
//! Every function returns the text in the language currently selected on this thread, so a
//! language switch shows up on the next frame. Keys live in `assets/i18n/{fr,en}.ftl`.

use space3d_core::{BooleanOp, ModifierKind, NodeKind, PrimitiveKind};
use space3d_i18n::{t, t_args};

use crate::workspace::{Panel, Workspace};

mod access;
mod ao;
mod boolean;
mod buttons;
mod composite;
mod composite_export;
mod convention;
mod easy;
mod errors;
mod exchange;
mod file_errors;
mod fog;
mod generators;
mod gizmo_speech;
mod greebles;
mod image;
mod image_errors;
mod keys;
mod light;
mod materials;
mod model_problems;
mod picker;
mod planet;
mod post;
mod problems;
mod properties;
mod render;
mod render_errors;
mod scene_errors;
mod shadows;
mod shell_texts;
mod star;
mod templates;
mod tour;
mod volume;
mod welcome;
mod world;
pub use access::{AccessText, access, text_size_value};
pub use ao::{AoText, ao};
pub use boolean::{
    apply_cancelled, apply_title, cancelled as boolean_cancelled, importing_cancelled,
    importing_progress, importing_title, opening_cancelled, opening_progress, opening_title,
    preview_ready as boolean_preview_ready, preview_stale as boolean_preview_stale,
    progress as boolean_progress, stack_progress as boolean_stack_progress,
    stack_skipped as boolean_stack_skipped, title as boolean_title,
};
pub use buttons::{ButtonHint, button_hint};
pub use composite::{
    CompositeText, blend_mode, composite, composite_look, composite_look_hint, composite_node,
    composite_source, glare_mode, gradient_shape,
};
pub use composite_export::{ExportText, composite_export, image_format};
pub use convention::{
    model_convention_hint, model_unit_label, model_unit_name, model_unit_prefix, model_unit_suffix,
    model_up_label, model_up_y, model_up_z,
};
pub use easy::{EasyText, easy, easy_ambience, easy_names, easy_ship};
pub use errors::mesh_error;
pub use exchange::{export_done, import_done};
pub use file_errors::{export_failed, image_load_failed, import_failed, open_failed, save_failed};
pub use fog::{FogText, fog};
pub use generators::{
    GenText, generator_name, generator_text, option_label, param_label, preset_label,
    surface_names, unknown_generator,
};
pub use gizmo_speech::{
    Kind as GizmoValue, gizmo_did, gizmo_handle, gizmo_handle_all, gizmo_key, gizmo_keys,
    gizmo_name, gizmo_said, gizmo_values, number,
};
pub use greebles::{GreebleText, greeble_style, greeble_text};
pub use image::button as image_button;
pub use image::{
    cancelled as image_cancelled, done as image_done, failed as image_failed, hint as image_hint,
    menu as image_menu, pass as image_pass, pass_hint as image_pass_hint,
    passes_label as image_passes_label, progress as image_progress, size_label as image_size_label,
    size_option as image_size_option, title as image_title,
};
pub use image_errors::{graph_unreadable, image_failure};
pub use keys::{KeysText, bind_error, command_name, keys, shortcut_text};
pub use light::{LensText, LightText, lens, lens_fov, light, light_kind_name};
pub use materials::{
    MatText, emission_pattern, face_slot, face_slots, image_size, material, new_name,
    preset_category, preset_name, uses,
};
pub use picker::{
    add_image_title, button_browse, button_load_image, pick_filter_images, pick_filter_models,
    pick_filter_projects, picker_open, picker_unavailable,
};
pub use planet::{
    PlanetText, planet, planet_coverage, planet_kind_name, planet_palette_hint, planet_relief,
};
pub use post::{PostText, post};
pub use properties::{PropText, properties};
pub use render::{
    RenderText, denoise_mode, oidn_device, render, render_atrous_name, render_device,
    render_failed, render_limit, render_progress, render_shown, render_view,
};
pub use render_errors::render_failure;
pub use scene_errors::edit_failed as scene_edit_failed;
pub use shadows::{ShadowText, shadows};
pub use shell_texts::*;
pub use star::{StarText, star, star_kind_name};
pub use templates::{
    TemplateText, template_delete_body, template_hint, template_name, template_saved, template_text,
};
pub use tour::{TourText, tour, tour_progress, tour_step};
pub use volume::{VolumeText, volume, volume_shape_name};
pub use welcome::{WelcomeText, welcome};
pub use world::{WorldText, world};

/// Label of a workspace tab in the top bar.
pub fn workspace_label(ws: Workspace) -> String {
    t(match ws {
        Workspace::Model => "workspace-model",
        Workspace::Scene => "workspace-scene",
        Workspace::Render => "workspace-render",
        Workspace::Composite => "workspace-composite",
    })
}

/// Title of a dockable panel.
pub fn panel_title(panel: Panel) -> String {
    t(match panel {
        Panel::Viewport => "panel-viewport",
        Panel::Outliner => "panel-outliner",
        Panel::Properties => "panel-properties",
        Panel::Library => "panel-library",
        Panel::RenderSettings => "panel-render-settings",
        Panel::RenderPreview => "panel-render-preview",
        Panel::NodeGraph => "panel-node-graph",
        Panel::CompositePreview => "panel-composite-preview",
        Panel::Log => "panel-log",
    })
}

/// One-line description shown in a placeholder panel until the real content lands.
pub fn panel_hint(panel: Panel) -> String {
    t(match panel {
        Panel::Viewport => "hint-viewport",
        Panel::Outliner => "hint-outliner",
        Panel::Properties => "hint-properties",
        Panel::Library => "hint-library",
        Panel::RenderSettings => "hint-render-settings",
        Panel::RenderPreview => "hint-render-preview",
        Panel::NodeGraph => "hint-node-graph",
        Panel::CompositePreview => "hint-composite-preview",
        Panel::Log => "hint-log-none",
    })
}

/// Content of the log panel: where the log file is.
pub fn log_hint(path: Option<&std::path::Path>) -> String {
    match path {
        Some(path) => t_args("hint-log", &[("path", &path.display().to_string())]),
        None => t("hint-log-none"),
    }
}

/// Message of the log panel when the file exists but cannot be read.
pub fn log_unreadable(reason: &str) -> String {
    t_args("log-unreadable", &[("reason", reason)])
}

/// Name of an added node (also its menu entry): a primitive, or a group when `None`.
pub fn node_kind_name(kind: NodeKind) -> String {
    t(match kind {
        NodeKind::Mesh(PrimitiveKind::Plane) => "prim-plane",
        NodeKind::Mesh(PrimitiveKind::Cube) => "prim-cube",
        NodeKind::Mesh(PrimitiveKind::Cylinder) => "prim-cylinder",
        NodeKind::Mesh(PrimitiveKind::Cone) => "prim-cone",
        NodeKind::Mesh(PrimitiveKind::Sphere) => "prim-sphere",
        NodeKind::Mesh(PrimitiveKind::Torus) => "prim-torus",
        _ => "prim-group",
    })
}

/// Overlay shown while an operator started from the keyboard waits for its value.
pub fn op_modal(op: &str, value: &str) -> String {
    t_args("op-modal", &[("op", op), ("value", value)])
}

/// Bevel segment count appended to the overlay of the operator in progress.
pub fn op_modal_segments(segments: u32) -> String {
    t_args("op-modal-segments", &[("n", &segments.to_string())])
}

/// Keys that work while an operator waits for its value (`bevel`: also the wheel).
pub fn op_modal_help(bevel: bool) -> String {
    t(if bevel {
        "op-modal-help-bevel"
    } else {
        "op-modal-help"
    })
}

/// Properties panel: the object a mirror plane follows, and which of its axes.
pub fn mirror_link(name: &str, axis: &str) -> String {
    t_args("modifier-link", &[("name", name), ("axis", axis)])
}

/// Screen-reader name of one number of an X / Y / Z row: "Relative, X axis".
pub fn axis_field(row: &str, axis: &str) -> String {
    t_args("axis-field", &[("row", row), ("axis", axis)])
}

/// What the 3D view has selected and which tool is active (read by screen readers, and shown
/// under the keyboard focus ring).
pub fn viewport_state(selection: Option<&str>, tool: &str) -> String {
    match selection {
        Some(name) => t_args("viewport-state", &[("selection", name), ("tool", tool)]),
        None => t_args("viewport-state-none", &[("tool", tool)]),
    }
}

/// Viewport overlay naming the selected face.
pub fn face_info(name: &str, face: u32) -> String {
    t_args(
        "viewport-face-info",
        &[("name", name), ("face", &face.to_string())],
    )
}

/// Viewport overlay naming the node whose several faces are selected.
pub fn faces_info(name: &str, count: usize) -> String {
    t_args(
        "viewport-faces-info",
        &[("name", name), ("count", &count.to_string())],
    )
}

/// Viewport overlay naming the node whose edges are selected.
pub fn edges_info(name: &str, count: usize) -> String {
    t_args(
        "viewport-edges-info",
        &[("name", name), ("count", &count.to_string())],
    )
}

/// Viewport overlay naming the node whose vertices are selected.
pub fn vertices_info(name: &str, count: usize) -> String {
    t_args(
        "viewport-vertices-info",
        &[("name", name), ("count", &count.to_string())],
    )
}

/// Translations of the docking library's own menus.
pub fn dock_translations() -> egui_dock::Translations {
    let mut translations = egui_dock::Translations::english();
    let menu = &mut translations.tab_context_menu;
    menu.close_button = t("dock-close-tab");
    menu.eject_button = t("dock-eject-tab");
    menu.hide_tab_bar_button = t("dock-hide-tab-bar");
    menu.show_tab_bar_button = t("dock-show-tab-bar");
    translations
}

/// Translated name of an undo-able edit, from `Command::label_key` (`scene.add_node` …).
pub fn command_label(key: &str) -> String {
    let id = format!("cmd-{}", key.replace(['.', '_'], "-"));
    let text = t(&id);
    if text == id { t("cmd-other") } else { text }
}

/// Tooltip of the undo / redo buttons: action, edit concerned and shortcut.
pub fn history_hint(action: &str, key: Option<&str>, shortcut: &str) -> String {
    match key {
        Some(key) => t_args(
            "history-hint",
            &[
                ("action", action),
                ("edit", &command_label(key)),
                ("shortcut", shortcut),
            ],
        ),
        None => t_args("history-nothing", &[("action", action)]),
    }
}

/// Window title: project name (marked when it has unsaved changes) and application name.
pub fn window_title(name: &str, dirty: bool) -> String {
    t_args(
        "window-title",
        &[("name", name), ("mark", if dirty { "*" } else { "" })],
    )
}

/// Name of a kind of modifier.
pub fn modifier_name(kind: &ModifierKind) -> String {
    t(match kind {
        ModifierKind::Mirror(_) => "modifier-mirror",
        ModifierKind::Array(_) => "modifier-array",
        ModifierKind::Boolean(_) => "modifier-boolean",
    })
}

/// Tooltip of a kind of modifier.
pub fn modifier_hint(kind: &ModifierKind) -> String {
    t(match kind {
        ModifierKind::Mirror(_) => "modifier-mirror-hint",
        ModifierKind::Array(_) => "modifier-array-hint",
        ModifierKind::Boolean(_) => "modifier-boolean-hint",
    })
}

/// Name of a boolean operation.
pub fn boolean_op(op: BooleanOp) -> String {
    t(match op {
        BooleanOp::Union => "boolean-union",
        BooleanOp::Difference => "boolean-difference",
        BooleanOp::Intersection => "boolean-intersection",
    })
}

/// Tooltip of a boolean operation.
pub fn boolean_op_hint(op: BooleanOp) -> String {
    t(match op {
        BooleanOp::Union => "boolean-union-hint",
        BooleanOp::Difference => "boolean-difference-hint",
        BooleanOp::Intersection => "boolean-intersection-hint",
    })
}
