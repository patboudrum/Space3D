//! The modifier stack of a mesh node: the section's header (add, apply), one card per modifier
//! (toggle, reorder, remove, parameters) and the draft / commit logic of a drag.

use egui::{Align, Frame, Layout, Margin, RichText, Ui};
use space3d_core::{ArrayParams, MirrorParams, Modifier, ModifierKind, Node, NodeId, Scene};

use super::{Outcome, PropertiesPanel, array, boolean_modifier, mirror, reorder};
use crate::outliner::EditRequest;
use crate::strings::{self, PropText};
use crate::theme;

impl PropertiesPanel {
    pub(super) fn modifiers(
        &mut self,
        ui: &mut Ui,
        scene: &Scene,
        node: &Node,
        requests: &mut Vec<EditRequest>,
    ) {
        let mut stack = match &self.draft {
            Some((id, draft)) if *id == node.id => draft.clone(),
            _ => node.modifiers.clone(),
        };
        let skipped = node.evaluated.as_ref().map(|e| e.skipped.as_slice());
        let mut out = Outcome::default();

        // Own row for the title: next to both buttons it ran into "Apply" in a narrow panel.
        // The buttons wrap onto a second line when they do not fit side by side.
        let title = ui.label(RichText::new(strings::properties(PropText::Modifiers)).strong());
        self.mark("modifiers-title", &title);
        ui.horizontal_wrapped(|ui| {
            let add = ui.menu_button(strings::properties(PropText::AddModifier), |ui| {
                let kinds = [
                    ModifierKind::Mirror(MirrorParams::default()),
                    ModifierKind::Array(ArrayParams::default()),
                ];
                for kind in kinds {
                    let item = ui
                        .button(strings::modifier_name(&kind))
                        .on_hover_text(strings::modifier_hint(&kind));
                    self.mark(&format!("add-{}", strings::modifier_name(&kind)), &item);
                    if item.clicked() {
                        stack.push(Modifier::new(kind));
                        out.commit = true;
                        ui.close();
                    }
                }
                if let Some(p) = boolean_modifier::add_menu(ui, scene, node.id, &mut out) {
                    stack.push(Modifier::new(ModifierKind::Boolean(p)));
                    out.commit = true;
                    ui.close();
                }
            });
            let add_hint = strings::properties(PropText::ModifiersHint);
            let add_response = add.response.on_hover_text(add_hint);
            self.mark("add", &add_response);
            // Only what is recorded can be baked: not while a drag is pending.
            let bakeable = stack == node.modifiers && stack.iter().any(|m| m.enabled);
            let apply = ui
                .add_enabled(
                    bakeable,
                    egui::Button::new(strings::properties(PropText::ApplyModifiers)),
                )
                .on_hover_text(strings::properties(PropText::ApplyModifiersHint))
                .on_disabled_hover_text(strings::properties(PropText::ApplyModifiersHint));
            self.mark("apply", &apply);
            if apply.clicked() {
                requests.push(EditRequest::ApplyModifiers { node: node.id });
            }
        });
        ui.label(
            RichText::new(strings::properties(PropText::ModifiersHint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);
        if stack.is_empty() {
            ui.label(
                RichText::new(strings::properties(PropText::NoModifiers))
                    .italics()
                    .color(theme::text_dim()),
            );
        }

        let mut action: Option<(usize, Move)> = None;
        let mut cards = Vec::with_capacity(stack.len());
        let last = stack.len().saturating_sub(1);
        for (index, modifier) in stack.iter_mut().enumerate() {
            let failed = skipped.is_some_and(|s| s.contains(&index));
            let card = Frame::new()
                .fill(theme::bg_raised())
                .corner_radius(4)
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(step) = self.card(
                        ui,
                        (index, last),
                        (scene, node.id),
                        (modifier, failed),
                        &mut out,
                    ) {
                        action = Some((index, step));
                    }
                });
            cards.push(card.response.rect);
            ui.add_space(4.0);
        }
        if let Some((index, step)) = action {
            match step {
                Move::Up if index > 0 => stack.swap(index, index - 1),
                Move::Down if index < last => stack.swap(index, index + 1),
                Move::Remove => drop(stack.remove(index)),
                Move::Grab => {
                    self.reorder = Some(reorder::Grab {
                        node: node.id,
                        from: index,
                    });
                }
                _ => {}
            }
            out.commit |= step != Move::Grab;
        }
        if let Some((from, slot)) = reorder::track(ui, &mut self.reorder, node.id, &cards) {
            out.commit |= reorder::moved(&mut stack, from, slot);
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self.draft.as_ref().is_some_and(|(id, _)| *id == node.id);
        if out.commit || (out.released && (out.edited || pending)) {
            self.draft = None;
            if stack != node.modifiers {
                requests.push(EditRequest::SetModifiers {
                    node: node.id,
                    modifiers: stack,
                });
            } else if pending {
                // The drag came back to where it started: drop the live preview.
                requests.push(EditRequest::CancelPreview);
            }
        } else if out.edited || pending {
            if out.edited {
                // Show the drag live in the viewport; only the release records it.
                requests.push(EditRequest::PreviewModifiers {
                    node: node.id,
                    modifiers: stack.clone(),
                });
            }
            self.draft = Some((node.id, stack));
        }
    }

    /// One modifier: header (toggle, name, reorder / remove) and parameters.
    fn card(
        &mut self,
        ui: &mut Ui,
        (index, last): (usize, usize),
        ctx: (&Scene, NodeId),
        (modifier, failed): (&mut Modifier, bool),
        out: &mut Outcome,
    ) -> Option<Move> {
        let mut step = None;
        ui.horizontal(|ui| {
            let grip = reorder::grip(ui).on_hover_text(strings::properties(PropText::DragReorder));
            self.mark(&format!("grip-{index}"), &grip);
            if grip.drag_started() {
                step = Some(Move::Grab);
            }
            let toggle = ui
                .checkbox(&mut modifier.enabled, "")
                .on_hover_text(strings::properties(PropText::Enabled));
            self.mark(&format!("enabled-{index}"), &toggle);
            out.commit |= toggle.changed();
            ui.label(RichText::new(strings::modifier_name(&modifier.kind)).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut button = |ui: &mut Ui, label: &str, hint: PropText, enabled: bool, m| {
                    let r = ui
                        .add_enabled(enabled, icon_button(label))
                        .on_hover_text(strings::properties(hint))
                        .on_disabled_hover_text(strings::properties(hint));
                    self.mark(&format!("{m:?}-{index}"), &r);
                    if r.clicked() {
                        step = Some(m);
                    }
                };
                button(ui, "×", PropText::Remove, true, Move::Remove);
                button(ui, "v", PropText::MoveDown, index < last, Move::Down);
                button(ui, "^", PropText::MoveUp, index > 0, Move::Up);
            });
        });
        if failed && modifier.enabled {
            ui.label(
                RichText::new(strings::properties(PropText::Skipped))
                    .small()
                    .color(theme::error()),
            );
        }
        ui.add_enabled_ui(modifier.enabled, |ui| match &mut modifier.kind {
            ModifierKind::Mirror(p) => mirror::fields(ui, index, ctx, p, out),
            ModifierKind::Array(p) => array::fields(ui, index, p, out),
            ModifierKind::Boolean(p) => boolean_modifier::fields(ui, index, ctx, p, out),
        });
        step
    }
}

/// A reorder / remove request from a card header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    Up,
    Down,
    Remove,
    /// The grip was picked up: a drag-and-drop reorder starts.
    Grab,
}

/// A small square button; the labels `^` and `v` are drawn as chevrons (the arrow glyphs are
/// not in egui's default fonts), anything else as text.
fn icon_button(label: &str) -> impl egui::Widget + '_ {
    move |ui: &mut Ui| {
        let size = egui::vec2(22.0, 18.0);
        if !matches!(label, "^" | "v") {
            return ui.add_sized(size, egui::Button::new(label));
        }
        let response = ui.add_sized(size, egui::Button::new(""));
        let visuals = ui.style().interact(&response);
        let c = response.rect.center();
        let dy = if label == "^" { -2.5 } else { 2.5 };
        let points = vec![
            egui::pos2(c.x - 4.0, c.y - dy),
            egui::pos2(c.x, c.y + dy),
            egui::pos2(c.x + 4.0, c.y - dy),
        ];
        ui.painter().add(egui::Shape::line(
            points,
            egui::Stroke::new(1.5, visuals.fg_stroke.color),
        ));
        response
    }
}
