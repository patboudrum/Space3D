//! The compositing graph in the shell: the application evaluates it and shows the picture.

use std::path::PathBuf;

use space3d_compositor::Graph;
use space3d_core::SetCompositing;

use super::{ImageFailure, Shell};
use crate::CompositeExport;
use crate::strings;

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
    pub fn composite_error(&self) -> Option<&ImageFailure> {
        self.composite.error.as_ref()
    }

    /// Tells the panel why the graph could not be evaluated (`None` = it could).
    pub fn set_composite_error(&mut self, error: Option<ImageFailure>) {
        self.composite.error = error;
    }

    /// Tells the panel whether a result is still awaited (it says so over the picture).
    pub fn set_composite_busy(&mut self, busy: bool) {
        self.composite.busy = busy;
    }

    /// Whether the application is still evaluating the graph.
    pub fn composite_busy(&self) -> bool {
        self.composite.busy
    }

    /// The export the user asked for, if any (call once per frame). A relative path goes to the
    /// projects folder; the extension is the format's.
    pub fn take_composite_export(&mut self) -> Option<CompositeExport> {
        let (text, options, passes) = self.composite.export.asked.take()?;
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let mut path = PathBuf::from(text);
        if let Some(dir) = self
            .files
            .projects_dir
            .as_ref()
            .filter(|_| path.is_relative())
        {
            path = dir.join(path);
        }
        path.set_extension(options.format.extension());
        Some(CompositeExport {
            path,
            options,
            passes,
        })
    }

    /// Whether the export bar wants the tracer's passes (they are then drawn).
    pub fn composite_export_wants_passes(&self) -> bool {
        self.composite.export.passes
    }

    /// Tells the export bar whether a file is being written and whether the passes are drawn.
    pub fn set_composite_export_state(&mut self, busy: bool, passes_ready: bool) {
        self.composite.export.busy = busy;
        self.composite.export.passes_ready = passes_ready;
    }

    /// Stores the graph in the project once an edit is over: one undo step per gesture (a slider
    /// being dragged, a node being moved) rather than one per frame. `pointer_down` holds the
    /// commit back while the mouse button is still pressed.
    pub(super) fn commit_composite(&mut self, pointer_down: bool) {
        if pointer_down || self.composite.graph == self.composite.committed {
            return;
        }
        let graph = self.composite.graph.clone();
        let document = serde_json::from_str(&graph.to_json()).ok();
        // Whatever happens, this graph is not tried again until it changes.
        self.composite.committed = graph;
        let result = self
            .history
            .execute(&mut self.scene, SetCompositing::new(document));
        if result.is_ok() {
            self.files.mark_dirty();
        }
        self.finish_edit(result);
    }

    /// Makes the graph the one the project holds (after an undo, a redo or a load). A stored
    /// graph that cannot be read is replaced by the starting one, and the user is told.
    pub(super) fn sync_composite(&mut self) {
        let graph = match self.scene.compositing() {
            None => Graph::default(),
            Some(document) => Graph::from_json(&document.to_string()).unwrap_or_else(|err| {
                tracing::error!("compositing graph of the project: {err}");
                self.edit_error = Some(strings::graph_unreadable(&err));
                Graph::default()
            }),
        };
        if graph != self.composite.graph {
            self.composite.graph = graph.clone();
            self.composite.revision += 1;
        }
        self.composite.committed = graph;
    }
}
