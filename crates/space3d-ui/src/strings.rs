//! User-facing texts of the shell, looked up in the Fluent files of `space3d-i18n`.
//!
//! Every function returns the text in the language currently selected on this thread, so a
//! language switch shows up on the next frame. Keys live in `assets/i18n/{fr,en}.ftl`.

use space3d_i18n::{t, t_args};

use crate::workspace::{Panel, Workspace};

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

/// Tooltip of the workspace switch shortcut.
pub fn workspace_shortcut_hint(index: usize) -> String {
    format!("Ctrl+{}", index + 1)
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

macro_rules! texts {
    ($($(#[$doc:meta])* $name:ident => $key:literal;)*) => {
        $($(#[$doc])* pub fn $name() -> String { t($key) })*
    };
}

texts! {
    /// Tooltip / menu entry: restore the default panel layout of the current workspace.
    reset_layout => "reset-layout";
    /// Gesture cheat-sheet overlaid on the 3D viewport.
    viewport_hint => "viewport-hint";
    /// Outliner toolbar: add a cube node.
    add_cube => "add-cube";
    /// Outliner toolbar: add an empty group node.
    add_group => "add-group";
    /// Delete the selected node.
    delete => "delete";
    /// Rename a node (context menu).
    rename => "rename";
    /// Move a node to the top level of the hierarchy (context menu).
    move_to_root => "move-to-root";
    /// Context menu: add a cube below this node.
    add_cube_child => "add-cube-child";
    /// Context menu: add a group below this node.
    add_group_child => "add-group-child";
    /// Shown in the outliner when the scene has no node.
    empty_scene => "empty-scene";
    /// Default name of a new cube node.
    new_cube_name => "new-cube-name";
    /// Default name of a new group node.
    new_group_name => "new-group-name";
    /// Top bar: undo button.
    undo => "undo";
    /// Top bar: redo button.
    redo => "redo";
    /// Top bar menu: file operations.
    menu_file => "menu-file";
    /// File menu: start a new project.
    file_new => "file-new";
    /// File menu: open a project.
    file_open => "file-open";
    /// File menu: save the project.
    file_save => "file-save";
    /// File menu: save the project under another name.
    file_save_as => "file-save-as";
    /// Title of the "open project" dialog.
    open_title => "open-title";
    /// Title of the "save project as" dialog.
    save_as_title => "save-as-title";
    /// Label above the path field.
    path_label => "path-label";
    /// Heading of the list of projects found in the projects folder.
    projects_found => "projects-found";
    /// Dialog button: confirm opening.
    button_open => "button-open";
    /// Dialog button: confirm saving.
    button_save => "button-save";
    /// Dialog button: confirm saving over an existing file.
    button_replace => "button-replace";
    /// Dialog button: cancel.
    button_cancel => "button-cancel";
    /// Dialog button: discard unsaved changes.
    button_discard => "button-discard";
    /// Dialog button: close a window.
    button_close => "button-close";
    /// Warning in the save dialog when the target exists.
    file_exists => "file-exists";
    /// Title of the unsaved-changes dialog.
    unsaved_title => "unsaved-title";
    /// Body of the unsaved-changes dialog.
    unsaved_body => "unsaved-body";
    /// Name shown for a project that has no file yet.
    untitled => "untitled";
    /// File name (without extension) proposed when saving a project for the first time.
    default_file_stem => "default-file-stem";
    /// Top bar: open the settings window.
    settings_button => "settings-button";
    /// Title of the settings window.
    settings_title => "settings-title";
    /// Settings: language selector label.
    settings_language => "settings-language";
    /// Settings: "follow the operating system" language choice.
    language_auto => "language-auto";
    /// Settings: autosave toggle label.
    settings_autosave => "settings-autosave";
    /// Settings: autosave interval label.
    settings_autosave_minutes => "settings-autosave-minutes";
    /// Title of the crash-recovery dialog.
    recovery_title => "recovery-title";
    /// Body of the crash-recovery dialog.
    recovery_body => "recovery-body";
    /// Recovery dialog: restore the autosaved project.
    recovery_restore => "recovery-restore";
    /// Recovery dialog: forget the autosaved project.
    recovery_ignore => "recovery-ignore";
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

/// Status bar message when an edit fails.
pub fn edit_failed(err: &dyn std::fmt::Display) -> String {
    t_args("edit-failed", &[("error", &err.to_string())])
}

/// Window title: project name (marked when it has unsaved changes) and application name.
pub fn window_title(name: &str, dirty: bool) -> String {
    t_args(
        "window-title",
        &[("name", name), ("mark", if dirty { "*" } else { "" })],
    )
}

/// Status bar message when opening a project fails.
pub fn open_failed(err: &dyn std::fmt::Display) -> String {
    t_args("open-failed", &[("error", &err.to_string())])
}

/// Status bar message when saving a project fails.
pub fn save_failed(err: &dyn std::fmt::Display) -> String {
    t_args("save-failed", &[("error", &err.to_string())])
}
