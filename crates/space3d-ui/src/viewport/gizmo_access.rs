//! The gizmo for screen readers (E9.6m). It is painted, so it has no widgets of its own; this
//! gives it nodes in the accessibility tree instead: a list named after the tool and the object,
//! one item per handle (axis, value, keys), and a live region that says the result of each
//! keyboard step. None of them takes the focus, so the Tab order is unchanged.

use egui::accesskit::{Live, Role};
use egui::{Rect, Response, Sense, Ui, UiBuilder, Vec2};
use space3d_core::NodeId;

use super::gizmo::{self, spoken};
use super::{ViewportContext, ViewportPanel};

impl ViewportPanel {
    /// The sentence a screen reader says now about the last keyboard step, kept while the same
    /// object stays selected (a new one would announce another object's values).
    pub(super) fn set_announcement(&mut self, object: NodeId, text: String) {
        self.announcement = Some((object, text));
    }

    /// Adds the nodes of the gizmo (`target`, if drawn) and of the announcement under the view.
    pub(super) fn gizmo_access(
        &self,
        ui: &mut Ui,
        view: &Response,
        ctx: &ViewportContext,
        target: Option<&gizmo::Target>,
    ) {
        // Nothing to do (and nothing built) when no screen reader is attached.
        if ui.ctx().accesskit_node_builder(view.id, |_| ()).is_none() {
            return;
        }
        let name_of = |id: NodeId| {
            ctx.scene
                .node(id)
                .map(|n| n.name.as_str())
                .unwrap_or_default()
        };
        // Nodes without a size: they must never catch the pointer meant for the view. A child Ui
        // already has a node of its own (a plain container): it is turned into the node wanted.
        let nowhere = Rect::from_min_size(view.rect.min, Vec2::ZERO);
        let mut under = |salt: &str| {
            ui.new_child(
                UiBuilder::new()
                    .id_salt((view.id, salt))
                    .accessibility_parent(view.id)
                    .max_rect(nowhere),
            )
        };
        if let Some(target) = target {
            let words = spoken(self.tool, target, name_of(target.id));
            let list = under("gizmo");
            list.ctx().accesskit_node_builder(list.unique_id(), |node| {
                node.set_role(Role::List);
                node.set_label(words.name.clone());
            });
            for (i, handle) in words.handles.iter().enumerate() {
                let id = list.unique_id().with(i);
                let item = list.interact(nowhere, id, Sense::hover());
                item.ctx.accesskit_node_builder(item.id, |node| {
                    node.set_role(Role::ListItem);
                    node.set_label(handle.label.clone());
                    node.set_description(handle.keys.clone());
                });
            }
        }
        if let Some((object, text)) = &self.announcement
            && ctx.selection == Some(*object)
        {
            let live = under("announcement");
            live.ctx().accesskit_node_builder(live.unique_id(), |node| {
                node.set_role(Role::Status);
                node.set_live(Live::Polite);
                node.set_label(text.clone());
            });
        }
    }
}
