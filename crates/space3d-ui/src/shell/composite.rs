//! The compositing graph in the shell: the application evaluates it and shows the picture.

use space3d_compositor::Graph;

use super::Shell;

impl Shell {
    /// The graph the panel edits.
    pub fn composite_graph(&self) -> &Graph {
        &self.composite.graph
    }

    /// Replaces the graph (a graph file read, the dev hook).
    pub fn set_composite_graph(&mut self, graph: Graph) {
        self.composite.graph = graph;
        self.composite.revision += 1;
    }

    /// Grows with every edit of the graph: evaluate again when it changed.
    pub fn composite_revision(&self) -> u64 {
        self.composite.revision
    }

    /// Whether the compositing workspace is on screen (nothing is evaluated otherwise).
    pub fn composite_visible(&self) -> bool {
        self.layouts.active == crate::workspace::Workspace::Composite
    }

    /// Sets the texture showing the composited picture and its size (`None` clears it).
    pub fn set_composite_texture(&mut self, texture: Option<(egui::TextureId, [u32; 2])>) {
        self.composite.texture = texture;
    }

    /// The composited picture on show and its size.
    pub fn composite_texture(&self) -> Option<(egui::TextureId, [u32; 2])> {
        self.composite.texture
    }

    /// Why the graph could not be evaluated, as the panel shows it.
    pub fn composite_error(&self) -> Option<&str> {
        self.composite.error.as_deref()
    }

    /// Tells the panel why the graph could not be evaluated (`None` = it could).
    pub fn set_composite_error(&mut self, error: Option<String>) {
        self.composite.error = error;
    }
}
