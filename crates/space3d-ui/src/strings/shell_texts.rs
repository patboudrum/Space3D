//! Plain texts of the shell (menus, tooltips, dialogs) that need no argument: one function each.

use space3d_i18n::t;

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
    /// Accessible name of the 3D view.
    viewport_name => "viewport-name";
    /// Reminder of the keyboard of the 3D view, shown while it has the keyboard focus.
    viewport_keys_hint => "viewport-keys-hint";
    /// "Add" menu title (top bar and outliner).
    menu_add => "menu-add";
    /// Sub-menu of the "Add" menu listing the generators.
    menu_generators => "menu-generators";
    /// Sub-menu of the "Add" menu listing the planet kinds.
    menu_planets => "menu-planets";
    /// Sub-menu of the "Add" menu listing the ready-made stars.
    menu_stars => "menu-stars";
    /// Sub-menu of the "Add" menu listing the lights.
    menu_lights => "menu-lights";
    /// Sub-menu of the "Add" menu listing the volumes of haze.
    menu_volumes => "menu-volumes";
    /// Context menu entry: sub-menu to add a child node.
    add_child_menu => "add-child-menu";
    /// Viewport toolbar: object selection mode.
    mode_object => "mode-object";
    /// Viewport toolbar: face selection mode.
    mode_face => "mode-face";
    /// Viewport toolbar: edge selection mode.
    mode_edge => "mode-edge";
    /// Viewport toolbar: vertex selection mode.
    mode_vertex => "mode-vertex";
    /// Viewport toolbar: label of the modeling symmetry axes.
    symmetry_label => "symmetry-label";
    /// Viewport toolbar: tooltip of a modeling symmetry axis button.
    symmetry_hint => "symmetry-hint";
    /// Prefix of the bevel segments field.
    op_segments_prefix => "op-segments-prefix";
    /// Tooltip of the bevel segments field.
    op_segments_hint => "op-segments-hint";
    /// Prefix of the bevel profile field.
    op_profile_prefix => "op-profile-prefix";
    /// Tooltip of the bevel profile field.
    op_profile_hint => "op-profile-hint";
    /// Tooltip of the bevel button while edges are selected.
    op_bevel_edges_hint => "op-bevel-edges-hint";
    /// Tooltip of the bevel button while vertices are selected.
    op_bevel_vertices_hint => "op-bevel-vertices-hint";
    /// Viewport toolbar: move gizmo.
    tool_move => "tool-move";
    /// Viewport toolbar: rotate gizmo.
    tool_rotate => "tool-rotate";
    /// Viewport toolbar: scale gizmo.
    tool_scale => "tool-scale";
    /// Face tool: extrude the selected face.
    op_extrude => "op-extrude";
    /// Face tool: inset the selected face.
    op_inset => "op-inset";
    /// Face tool: bevel the edges of the selected face.
    op_bevel => "op-bevel";
    /// Face tools: faces that touch move together.
    op_mode_region => "op-mode-region";
    /// Face tools: each face on its own.
    op_mode_individual => "op-mode-individual";
    /// Tooltip of the region / individual switch.
    op_mode_hint => "op-mode-hint";
    /// Tooltip of the extrude button.
    op_extrude_hint => "op-extrude-hint";
    /// Tooltip of the inset button.
    op_inset_hint => "op-inset-hint";
    /// Tooltip of the bevel button.
    op_bevel_hint => "op-bevel-hint";
    /// Delete the selected node.
    delete => "delete";
    /// Rename a node (context menu).
    rename => "rename";
    /// Move a node to the top level of the hierarchy (context menu).
    move_to_root => "move-to-root";
    /// Shown in the outliner when the scene has no node.
    empty_scene => "empty-scene";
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
    /// File menu: import a glTF / OBJ model into the scene.
    file_import => "file-import";
    /// File menu: export the scene's meshes to a glTF / OBJ file.
    file_export => "file-export";
    /// Title of the "import model" dialog.
    import_title => "import-title";
    /// Title of the "export model" dialog.
    export_title => "export-title";
    /// Dialog button: confirm importing.
    button_import => "button-import";
    /// Dialog button: confirm exporting.
    button_export => "button-export";
    /// Hint in the import / export dialogs: supported formats.
    model_formats => "model-formats";
    /// Export dialog checkbox: write only the selected object.
    export_selection_only => "export-selection-only";
    /// Tooltip of that checkbox.
    export_selection_hint => "export-selection-hint";
    /// Export dialog checkbox: write the 3D view's point of view as a glTF camera.
    export_view_camera => "export-view-camera";
    /// Tooltip of that checkbox.
    export_view_hint => "export-view-hint";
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
