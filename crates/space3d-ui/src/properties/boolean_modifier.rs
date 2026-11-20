//! The boolean modifier of the stack (ADR-0143): the object's mesh combined, live, with another
//! object. Unlike the destructive "Boolean" section, the other object stays in the scene and the
//! result follows it. The card edits the operation and the tool; the tool is chosen when the
//! modifier is added (there is no "no tool yet" state).

use egui::{ComboBox, Ui};
use space3d_core::{BooleanOp, BooleanParams, NodeId, Scene};

use super::Outcome;
use super::mirror::other_objects;
use crate::strings::{self, PropText};

/// Objects a boolean of `node` can use as a tool: any other mesh.
pub(super) fn tools(scene: &Scene, node: NodeId) -> Vec<(NodeId, String)> {
    other_objects(scene, node)
        .into_iter()
        .filter(|(id, _)| scene.node(*id).is_some_and(|n| n.shared_mesh().is_some()))
        .collect()
}

/// The "Boolean with" submenu of the "Add modifier" menu: one entry per usable tool. Returns the
/// modifier to add when one was clicked.
pub(super) fn add_menu(
    ui: &mut Ui,
    scene: &Scene,
    node: NodeId,
    out: &mut Outcome,
) -> Option<BooleanParams> {
    let mut added = None;
    let name = strings::modifier_name(&space3d_core::ModifierKind::Boolean(BooleanParams {
        op: BooleanOp::Difference,
        tool: 0,
    }));
    let menu = ui.menu_button(name, |ui| {
        let options = tools(scene, node);
        if options.is_empty() {
            ui.label(strings::properties(PropText::BooleanNoTool));
        }
        for (id, label) in options {
            let item = ui.button(label);
            out.mark(format!("add-boolean-{}", id.raw()), &item);
            if item.clicked() {
                added = Some(BooleanParams {
                    op: BooleanOp::Difference,
                    tool: id.raw(),
                });
                ui.close();
            }
        }
    });
    out.mark("add-boolean".to_owned(), &menu.response);
    added
}

/// The fields of a boolean modifier card: operation and tool.
pub(super) fn fields(
    ui: &mut Ui,
    index: usize,
    (scene, node): (&Scene, NodeId),
    p: &mut BooleanParams,
    out: &mut Outcome,
) {
    ui.horizontal_wrapped(|ui| {
        for op in BooleanOp::ALL {
            let button = ui
                .selectable_label(p.op == op, strings::boolean_op(op))
                .on_hover_text(strings::boolean_op_hint(op));
            out.mark(format!("boolean-op-{index}-{op:?}"), &button);
            if button.clicked() && p.op != op {
                p.op = op;
                out.commit = true;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(strings::properties(PropText::BooleanWith));
        let options = tools(scene, node);
        let shown = options
            .iter()
            .find(|(id, _)| id.raw() == p.tool)
            .map_or_else(
                || strings::properties(PropText::BooleanToolMissing),
                |(_, label)| label.clone(),
            );
        let combo = ComboBox::from_id_salt(("boolean-tool", index))
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (id, label) in &options {
                    let item = ui.selectable_label(id.raw() == p.tool, label);
                    out.mark(format!("boolean-tool-{index}-{}", id.raw()), &item);
                    if item.clicked() && id.raw() != p.tool {
                        p.tool = id.raw();
                        out.commit = true;
                    }
                }
            });
        out.mark(format!("boolean-tool-{index}"), &combo.response);
    });
}
