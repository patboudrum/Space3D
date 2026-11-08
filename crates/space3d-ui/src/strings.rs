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
