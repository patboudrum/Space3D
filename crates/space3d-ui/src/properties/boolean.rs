//! The "Boolean" section of the Properties panel: combine the selected mesh with one or several
//! others.
//!
//! The choice (operation, other objects) is UI state kept between frames; "Apply" sends one
//! [`EditRequest::Boolean`], which the shell runs off the UI thread and records as a single
//! undo-able command (ADR-0013, ADR-0140, ADR-0148). The other objects are deleted unless "Keep"
//! is ticked.
//! "Preview" shows the result in the viewport first; "Apply" then records it as it is (ADR-0142).

use std::collections::BTreeSet;

use egui::{RichText, ScrollArea, Ui};
use space3d_core::{BooleanOp, Node, NodeId, Scene};

use super::PropertiesPanel;
use crate::outliner::EditRequest;
use crate::strings::{self, PropText};
use crate::theme;

/// The choice a boolean preview was computed for: target, other objects (in id order),
/// operation, keep.
pub(super) type PreviewKey = (NodeId, Vec<NodeId>, BooleanOp, bool);

/// Height of the list of objects before it scrolls.
const LIST_HEIGHT: f32 = 130.0;

/// What the user picked in the section so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BooleanChoice {
    op: BooleanOp,
    /// The ticked objects: the operation is chained over them.
    tools: BTreeSet<NodeId>,
    /// Leave the other objects in the scene (kept between operations).
    keep: bool,
}

impl Default for BooleanChoice {
    fn default() -> Self {
        Self {
            op: BooleanOp::Difference,
            tools: BTreeSet::new(),
            keep: false,
        }
    }
}

/// Mesh nodes `node` can be combined with: any other mesh. Unless the other objects are kept,
/// they must have no children (they are deleted by the operation, and the children would go with
/// them).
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
        let mut choice = self.boolean.clone();

        ui.label(RichText::new(text(PropText::Boolean)).strong());
        ui.label(
            RichText::new(text(PropText::BooleanHint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        let keep = ui
            .checkbox(&mut choice.keep, text(PropText::BooleanKeep))
            .on_hover_text(text(PropText::BooleanKeepHint));
        self.mark("boolean-keep", &keep);
        let options = candidates(scene, node, choice.keep);
        // An object that is no longer offered (deleted, got children...) is dropped from the choice.
        choice
            .tools
            .retain(|tool| options.iter().any(|(id, _)| id == tool));
        if options.is_empty() {
            ui.label(
                RichText::new(text(PropText::BooleanNoTool))
                    .italics()
                    .color(theme::text_dim()),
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
        ui.label(text(PropText::BooleanWith));
        if choice.tools.is_empty() {
            ui.label(
                RichText::new(text(PropText::BooleanChoose))
                    .italics()
                    .color(theme::text_dim()),
            );
        }
        let mut items = Vec::new();
        ScrollArea::vertical()
            .id_salt(("boolean-tools", node.id.raw()))
            .max_height(LIST_HEIGHT)
            .show(ui, |ui| {
                for (id, name) in &options {
                    let mut ticked = choice.tools.contains(id);
                    let item = ui.checkbox(&mut ticked, name);
                    if item.changed() {
                        if ticked {
                            choice.tools.insert(*id);
                        } else {
                            choice.tools.remove(id);
                        }
                    }
                    items.push((format!("boolean-tool-{}", id.raw()), item));
                }
            });
        for (name, item) in &items {
            self.mark(name, item);
        }
        // A preview of another choice (or of nothing chosen) is of no use: drop it.
        let tools: Vec<NodeId> = choice.tools.iter().copied().collect();
        let key = (!tools.is_empty()).then_some((node.id, tools, choice.op, choice.keep));
        let previewing = key.is_some() && self.boolean_preview == key;
        if self
            .boolean_preview
            .as_ref()
            .is_some_and(|held| held.0 == node.id)
            && !previewing
        {
            requests.push(EditRequest::CancelBooleanPreview);
            self.boolean_preview = None;
        }
        let apply = ui
            .horizontal(|ui| {
                let preview = ui
                    .add_enabled(
                        key.is_some(),
                        egui::Button::new(text(PropText::BooleanPreview)).selected(previewing),
                    )
                    .on_hover_text(text(PropText::BooleanPreviewHint));
                self.mark("boolean-preview", &preview);
                if let (true, Some((target, tools, op, keep_tool))) =
                    (preview.clicked(), key.clone())
                {
                    requests.push(if previewing {
                        EditRequest::CancelBooleanPreview
                    } else {
                        EditRequest::PreviewBoolean {
                            target,
                            tools,
                            op,
                            keep_tool,
                        }
                    });
                }
                let hint = strings::button_hint(strings::ButtonHint::BooleanApply);
                ui.add_enabled(
                    key.is_some(),
                    egui::Button::new(text(PropText::BooleanApply)),
                )
                .on_hover_text(&hint)
                .on_disabled_hover_text(&hint)
            })
            .inner;
        self.mark("boolean-apply", &apply);
        if let (true, Some((target, tools, op, keep_tool))) = (apply.clicked(), key) {
            requests.push(EditRequest::Boolean {
                target,
                tools,
                op,
                keep_tool,
            });
            choice.tools.clear();
        }
        self.boolean = choice;
    }
}
