//! User-facing texts of the shell.
//!
//! TEMPORARY: P1.6 moves every string to Fluent keys (`space3d-i18n`, FR + EN). They are
//! centralised here so the migration is a mechanical replacement. Default language: French.

use crate::workspace::{Panel, Workspace};

/// Label of a workspace tab in the top bar.
pub fn workspace_label(ws: Workspace) -> &'static str {
    match ws {
        Workspace::Model => "Modélisation",
        Workspace::Scene => "Scène",
        Workspace::Render => "Rendu",
        Workspace::Composite => "Composition",
    }
}

/// Title of a dockable panel.
pub fn panel_title(panel: Panel) -> &'static str {
    match panel {
        Panel::Viewport => "Vue 3D",
        Panel::Outliner => "Hiérarchie",
        Panel::Properties => "Propriétés",
        Panel::Library => "Bibliothèque",
        Panel::RenderSettings => "Réglages de rendu",
        Panel::RenderPreview => "Aperçu du rendu",
        Panel::NodeGraph => "Graphe de nœuds",
        Panel::Log => "Journal",
    }
}

/// One-line description shown in a placeholder panel until the real content lands.
pub fn panel_hint(panel: Panel) -> &'static str {
    match panel {
        Panel::Viewport => "Vue 3D",
        Panel::Outliner => "Hiérarchie de la scène.",
        Panel::Properties => "Propriétés de la sélection : arrivent avec le modeleur (Step 2).",
        Panel::Library => "Presets et bibliothèques : arrivent en Step 3.",
        Panel::RenderSettings => "Réglages du rendu temps réel et path tracing : Step 6-7.",
        Panel::RenderPreview => "Image rendue : arrive en Step 7.",
        Panel::NodeGraph => "Compositeur par nœuds : arrive en Step 8.",
        Panel::Log => "Journal de l'application : arrive en P1.6.",
    }
}

/// Tooltip / menu entry: restore the default panel layout of the current workspace.
pub const RESET_LAYOUT: &str = "Réinitialiser la disposition";
/// Tooltip of the workspace switch shortcut.
pub fn workspace_shortcut_hint(index: usize) -> String {
    format!("Ctrl+{}", index + 1)
}

/// Gesture cheat-sheet overlaid on the 3D viewport.
pub const VIEWPORT_HINT: &str = "Orbite : clic milieu / Alt+clic · Déplacement : Maj+clic milieu · Zoom : molette · Origine : Début";

/// Outliner toolbar: add a cube node.
pub const ADD_CUBE: &str = "+ Cube";
/// Outliner toolbar: add an empty group node.
pub const ADD_GROUP: &str = "+ Groupe";
/// Delete the selected node.
pub const DELETE: &str = "Supprimer";
/// Rename a node (context menu).
pub const RENAME: &str = "Renommer";
/// Move a node to the top level of the hierarchy (context menu).
pub const MOVE_TO_ROOT: &str = "Placer à la racine";
/// Context menu: add a cube below this node.
pub const ADD_CUBE_CHILD: &str = "Ajouter un cube enfant";
/// Context menu: add a group below this node.
pub const ADD_GROUP_CHILD: &str = "Ajouter un groupe enfant";
/// Shown in the outliner when the scene has no node.
pub const EMPTY_SCENE: &str = "Scène vide : ajoutez un nœud avec les boutons ci-dessus.";
/// Default name of a new cube node.
pub const NEW_CUBE_NAME: &str = "Cube";
/// Default name of a new group node.
pub const NEW_GROUP_NAME: &str = "Groupe";
/// Top bar: undo button.
pub const UNDO: &str = "Annuler";
/// Top bar: redo button.
pub const REDO: &str = "Rétablir";

/// Translated name of an undo-able edit, from `Command::label_key`.
pub fn command_label(key: &str) -> &'static str {
    match key {
        "scene.add_node" => "Ajout d'un nœud",
        "scene.remove_node" => "Suppression d'un nœud",
        "scene.rename_node" => "Renommage d'un nœud",
        "scene.set_transform" => "Modification de transformation",
        "scene.reparent_node" => "Déplacement dans la hiérarchie",
        _ => "Modification de la scène",
    }
}

/// Tooltip of the undo / redo buttons: action, edit concerned and shortcut.
pub fn history_hint(action: &str, key: Option<&str>, shortcut: &str) -> String {
    match key {
        Some(key) => format!("{action} : {} ({shortcut})", command_label(key)),
        None => format!("{action} : rien à faire"),
    }
}

/// Status bar message when an edit fails.
pub fn edit_failed(err: &dyn std::fmt::Display) -> String {
    format!("Échec de la modification : {err}")
}

/// Top bar menu: file operations.
pub const MENU_FILE: &str = "Fichier";
/// File menu: start a new project.
pub const FILE_NEW: &str = "Nouveau";
/// File menu: open a project.
pub const FILE_OPEN: &str = "Ouvrir…";
/// File menu: save the project.
pub const FILE_SAVE: &str = "Enregistrer";
/// File menu: save the project under another name.
pub const FILE_SAVE_AS: &str = "Enregistrer sous…";
/// Title of the "open project" dialog.
pub const OPEN_TITLE: &str = "Ouvrir un projet";
/// Title of the "save project as" dialog.
pub const SAVE_AS_TITLE: &str = "Enregistrer le projet sous";
/// Label above the path field.
pub const PATH_LABEL: &str = "Chemin du fichier :";
/// Heading of the list of projects found in the projects folder.
pub const PROJECTS_FOUND: &str = "Projets du dossier :";
/// Dialog button: confirm opening.
pub const BUTTON_OPEN: &str = "Ouvrir";
/// Dialog button: confirm saving.
pub const BUTTON_SAVE: &str = "Enregistrer";
/// Dialog button: confirm saving over an existing file.
pub const BUTTON_REPLACE: &str = "Remplacer";
/// Dialog button: cancel.
pub const BUTTON_CANCEL: &str = "Annuler";
/// Dialog button: discard unsaved changes.
pub const BUTTON_DISCARD: &str = "Abandonner les modifications";
/// Warning in the save dialog when the target exists.
pub const FILE_EXISTS: &str = "Ce fichier existe déjà : il sera remplacé.";
/// Title of the unsaved-changes dialog.
pub const UNSAVED_TITLE: &str = "Modifications non enregistrées";
/// Body of the unsaved-changes dialog.
pub const UNSAVED_BODY: &str =
    "Le projet contient des modifications non enregistrées. Les abandonner ?";
/// Name shown for a project that has no file yet.
pub const UNTITLED: &str = "Sans titre";

/// Window title: project name (marked when it has unsaved changes) and application name.
pub fn window_title(name: &str, dirty: bool) -> String {
    let mark = if dirty { "*" } else { "" };
    format!("{name}{mark} — Space3D")
}

/// Status bar message when opening a project fails.
pub fn open_failed(err: &dyn std::fmt::Display) -> String {
    format!("Échec de l'ouverture : {err}")
}

/// Status bar message when saving a project fails.
pub fn save_failed(err: &dyn std::fmt::Display) -> String {
    format!("Échec de l'enregistrement : {err}")
}

/// File name (without extension) proposed when saving a project for the first time.
pub const DEFAULT_FILE_STEM: &str = "sans-titre";
