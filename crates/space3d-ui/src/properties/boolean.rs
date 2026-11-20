//! The "Boolean" section of the Properties panel: combine the selected mesh with another one.
//!
//! The choice (operation, second object) is UI state kept between frames; "Apply" sends one
//! [`EditRequest::Boolean`], which the shell runs off the UI thread and records as a single
//! undo-able command (ADR-0013, ADR-0140). The second object is deleted unless "Keep" is ticked.
//! "Preview" shows the result in the viewport first; "Apply" then records it as it is (ADR-0142).

use egui::{ComboBox, RichText, Ui};
use space3d_core::{BooleanOp, Node, NodeId, Scene};

use super::PropertiesPanel;
use crate::outliner::EditRequest;
use crate::strings::{self, PropText};
use crate::theme;

/// The choice a boolean preview was computed for: target, second object, operation, keep.
pub(super) type PreviewKey = (NodeId, NodeId, BooleanOp, bool);

/// What the user picked in the section so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BooleanChoice {
    op: BooleanOp,
    tool: Option<NodeId>,
    /// Leave the second object in the scene (kept between operations).
    keep: bool,
}

impl Default for BooleanChoice {
    fn default() -> Self {
        Self {
            op: BooleanOp::Difference,
            tool: None,
            keep: false,
        }
    }
}

/// Mesh nodes `node` can be combined with: any other mesh. Unless the second object is kept, it
/// must have no children (it is deleted by the operation, and they would go with it).
fn candidates(scene: &Scene, node: &Node, keep: bool) -> Vec<(NodeId, String)> {
    let others: Vec<&Node> = scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| scene.node(id))
        .filter(|n| {
            n.id != node.id && n.base_shared_mesh().is_some() && (keep || n.children.is_empty())
        })
        .collect();
    others
        .iter()
        .map(|n| {
            // Names are not unique ("Cube", "Cube"): tell namesakes apart by their id.
            let twins = others.iter().filter(|o| o.name == n.name).count();
            let label = if twins > 1 || n.name == node.name {
                format!("{} #{}", n.name, n.id.raw())
            } else {
                n.name.clone()
            };
            (n.id, label)
        })
        .collect()
}

impl PropertiesPanel {
    /// Tells the panel which boolean the viewport is previewing (none when it is not).
    pub(crate) fn set_boolean_preview(&mut self, key: Option<PreviewKey>) {
        self.boolean_preview = key;
    }

    pub(super) fn boolean(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        node: &Node,
        requests: &mut Vec<EditRequest>,
    ) {
        let text = |t| strings::properties(t);
        let mut choice = self.boolean;

        ui.label(RichText::new(text(PropText::Boolean)).strong());
        ui.label(
            RichText::new(text(PropText::BooleanHint))
                .small()
                .color(theme::TEXT_DIM),
        );
        ui.add_space(4.0);
        let keep = ui
            .checkbox(&mut choice.keep, text(PropText::BooleanKeep))
            .on_hover_text(text(PropText::BooleanKeepHint));
        self.mark("boolean-keep", &keep);
        let options = candidates(scene, node, choice.keep);
        if !options.iter().any(|(id, _)| Some(*id) == choice.tool) {
            choice.tool = None;
        }
        if options.is_empty() {
            ui.label(
                RichText::new(text(PropText::BooleanNoTool))
                    .italics()
                    .color(theme::TEXT_DIM),
            );
            self.boolean = choice;
            return;
        }

        ui.horizontal_wrapped(|ui| {
            for op in BooleanOp::ALL {
                let button = ui
                    .selectable_label(choice.op == op, strings::boolean_op(op))
                    .on_hover_text(strings::boolean_op_hint(op));
                self.mark(&format!("boolean-{op:?}"), &button);
                if button.clicked() {
                    choice.op = op;
                }
            }
        });
        let mut items = Vec::new();
        ui.horizontal(|ui| {
            ui.label(text(PropText::BooleanWith));
            let selected = options
                .iter()
                .find(|(id, _)| Some(*id) == choice.tool)
                .map_or_else(|| text(PropText::BooleanChoose), |(_, name)| name.clone());
            let combo = ComboBox::from_id_salt(("boolean-tool", node.id.raw()))
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for (id, name) in &options {
                        let item = ui.selectable_label(choice.tool == Some(*id), name);
                        if item.clicked() {
                            choice.tool = Some(*id);
                        }
                        items.push((format!("boolean-tool-{}", id.raw()), item));
                    }
                });
            self.mark("boolean-tool", &combo.response);
        });
        for (name, item) in &items {
            self.mark(name, item);
        }
        // A preview of another choice (or of nothing chosen) is of no use: drop it.
        let key = choice
            .tool
            .map(|tool| (node.id, tool, choice.op, choice.keep));
        let previewing = key.is_some() && self.boolean_preview == key;
        if self.boolean_preview.is_some_and(|held| held.0 == node.id) && !previewing {
            requests.push(EditRequest::CancelBooleanPreview);
            self.boolean_preview = None;
        }
        let apply = ui
            .horizontal(|ui| {
                let preview = ui
                    .add_enabled(
                        choice.tool.is_some(),
                        egui::Button::new(text(PropText::BooleanPreview)).selected(previewing),
                    )
                    .on_hover_text(text(PropText::BooleanPreviewHint));
                self.mark("boolean-preview", &preview);
                if let (true, Some((target, tool, op, keep_tool))) = (preview.clicked(), key) {
                    requests.push(if previewing {
                        EditRequest::CancelBooleanPreview
                    } else {
                        EditRequest::PreviewBoolean {
                            target,
                            tool,
                            op,
                            keep_tool,
                        }
                    });
                }
                ui.add_enabled(
                    choice.tool.is_some(),
                    egui::Button::new(text(PropText::BooleanApply)),
                )
            })
            .inner;
        self.mark("boolean-apply", &apply);
        if let (true, Some(tool)) = (apply.clicked(), choice.tool) {
            requests.push(EditRequest::Boolean {
                target: node.id,
                tool,
                op: choice.op,
                keep_tool: choice.keep,
            });
            choice.tool = None;
        }
        self.boolean = choice;
    }
}
