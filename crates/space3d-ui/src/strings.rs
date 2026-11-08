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
        Panel::Outliner => "Arbre de la scène : arrive en P1.4.",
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
