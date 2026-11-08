//! Workspaces (Model → Scene → Render → Composite), panels and their default layouts.

use egui_dock::{DockState, NodeIndex};
use serde::{Deserialize, Serialize};

/// A task-oriented arrangement of panels; each keeps its own dock layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Workspace {
    /// Mesh / procedural modeling.
    Model,
    /// Scene assembly and lighting.
    Scene,
    /// Real-time and path-traced rendering.
    Render,
    /// Node-based compositing of render passes.
    Composite,
}

impl Workspace {
    /// All workspaces in pipeline order.
    pub const ALL: [Workspace; 4] = [
        Workspace::Model,
        Workspace::Scene,
        Workspace::Render,
        Workspace::Composite,
    ];
}

/// A dockable panel; the dock layout stores these as tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Panel {
    /// 3D viewport.
    Viewport,
    /// Scene hierarchy.
    Outliner,
    /// Properties of the selection.
    Properties,
    /// Presets and generator library.
    Library,
    /// Render settings.
    RenderSettings,
    /// Rendered image preview.
    RenderPreview,
    /// Compositor node graph.
    NodeGraph,
    /// Application log.
    Log,
}

/// The default dock layout of a workspace.
pub fn default_layout(ws: Workspace) -> DockState<Panel> {
    match ws {
        Workspace::Model => {
            let mut dock = DockState::new(vec![Panel::Viewport]);
            let tree = dock.main_surface_mut();
            let [main, _right] = tree.split_right(NodeIndex::root(), 0.78, vec![Panel::Properties]);
            tree.split_left(main, 0.2, vec![Panel::Outliner]);
            dock
        }
        Workspace::Scene => {
            let mut dock = DockState::new(vec![Panel::Viewport]);
            let tree = dock.main_surface_mut();
            let [main, right] = tree.split_right(NodeIndex::root(), 0.78, vec![Panel::Outliner]);
            tree.split_below(right, 0.5, vec![Panel::Properties]);
            tree.split_left(main, 0.2, vec![Panel::Library]);
            dock
        }
        Workspace::Render => {
            let mut dock = DockState::new(vec![Panel::RenderPreview, Panel::Viewport]);
            let tree = dock.main_surface_mut();
            let [main, _right] =
                tree.split_right(NodeIndex::root(), 0.76, vec![Panel::RenderSettings]);
            tree.split_below(main, 0.8, vec![Panel::Log]);
            dock
        }
        Workspace::Composite => {
            let mut dock = DockState::new(vec![Panel::RenderPreview]);
            let tree = dock.main_surface_mut();
            let [main, _right] = tree.split_right(NodeIndex::root(), 0.78, vec![Panel::Properties]);
            tree.split_below(main, 0.55, vec![Panel::NodeGraph]);
            dock
        }
    }
}
