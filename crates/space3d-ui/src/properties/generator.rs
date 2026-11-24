//! The "Generator" section of the Properties panel, built from the generator's parameter schema.
//!
//! The section edits a copy of the node's [`Recipe`]. Discrete changes (flag, choice, lock,
//! re-roll) are sent at once as one [`EditRequest::SetGenerator`]; a number being dragged or
//! typed stays in a draft and is sent when the drag ends or the field loses focus, so one edit
//! is one undo step (the object is rebuilt then, not while dragging).

use egui::{Button, ComboBox, DragValue, RichText, Ui};
use space3d_core::{Node, ParamDef, ParamKind, ParamValue, Recipe, presets_for};

use super::{Outcome, PropertiesPanel};
use crate::outliner::EditRequest;
use crate::strings::{self, GenText};
use crate::theme;

impl PropertiesPanel {
    pub(super) fn generator(
        &mut self,
        ui: &mut Ui,
        node: &Node,
        requests: &mut Vec<EditRequest>,
    ) -> bool {
        let Some(stored) = &node.generator else {
            self.gen_draft = None;
            return false;
        };
        let Ok(def) = stored.definition() else {
            self.gen_draft = None;
            ui.label(
                RichText::new(strings::unknown_generator(&stored.generator)).color(theme::error()),
            );
            return true;
        };
        let mut recipe = match &self.gen_draft {
            Some((id, draft)) if *id == node.id => draft.clone(),
            _ => stored.clone(),
        };
        let mut out = Outcome::default();
        let text = strings::generator_text;

        ui.label(RichText::new(text(GenText::Title)).strong());
        ui.label(
            RichText::new(text(GenText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(4.0);

        let styles: Vec<_> = presets_for(&recipe.generator).collect();
        if !styles.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(text(GenText::Style))
                    .on_hover_text(text(GenText::StyleHint));
                for preset in styles {
                    let button = ui
                        .add(Button::new(strings::preset_label(preset)))
                        .on_hover_text(text(GenText::StyleHint));
                    self.mark(&format!("gen-preset-{}", preset.id), &button);
                    if button.clicked() {
                        match recipe.with_preset(preset.id) {
                            Ok(next) => recipe = next,
                            Err(err) => tracing::error!("style preset failed: {err}"),
                        }
                        out.commit = true;
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label(text(GenText::Seed))
                .on_hover_text(text(GenText::SeedHint));
            let field = ui.add(DragValue::new(&mut recipe.seed).speed(1.0));
            out.field("gen-seed".into(), &field);
            let lock = ui
                .checkbox(&mut recipe.seed_locked, "")
                .on_hover_text(text(GenText::LockHint));
            self.mark("gen-seed-lock", &lock);
            out.commit |= lock.changed();
        });
        for param in def.schema() {
            ui.horizontal(|ui| {
                ui.label(strings::param_label(&recipe.generator, param));
                let id = recipe.generator.clone();
                param_widget(ui, &id, param, &mut recipe, &mut out);
                let mut locked = recipe.locked.contains(param.id);
                let lock = ui
                    .checkbox(&mut locked, "")
                    .on_hover_text(text(GenText::LockHint));
                self.mark(&format!("gen-lock-{}", param.id), &lock);
                if lock.changed() {
                    if locked {
                        recipe.locked.insert(param.id.to_owned());
                    } else {
                        recipe.locked.remove(param.id);
                    }
                    out.commit = true;
                }
            });
        }
        ui.add_space(2.0);
        let reroll = ui
            .add(Button::new(text(GenText::Reroll)))
            .on_hover_text(text(GenText::RerollHint));
        self.mark("gen-reroll", &reroll);
        if reroll.clicked() {
            match recipe.reroll() {
                Ok(next) => recipe = next,
                Err(err) => tracing::error!("re-roll failed: {err}"),
            }
            out.commit = true;
        }

        #[cfg(test)]
        self.marks.append(&mut out.marks);
        let pending = self
            .gen_draft
            .as_ref()
            .is_some_and(|(id, _)| *id == node.id);
        if out.commit || (out.released && (out.edited || pending)) {
            self.gen_draft = None;
            if recipe != *stored {
                requests.push(EditRequest::SetGenerator {
                    node: node.id,
                    recipe,
                });
            }
        } else if out.edited || pending {
            self.gen_draft = Some((node.id, recipe));
        }
        true
    }
}

/// The widget of one parameter, writing into `recipe.params`.
fn param_widget(
    ui: &mut Ui,
    generator: &str,
    def: &ParamDef,
    recipe: &mut Recipe,
    out: &mut Outcome,
) {
    let name = format!("gen-param-{}", def.id);
    match (def.kind, recipe.params.get(def.id).cloned()) {
        (ParamKind::Float { min, max, .. }, Some(ParamValue::Float(mut v))) => {
            let field = ui.add(
                DragValue::new(&mut v)
                    .speed((max - min) / 200.0)
                    .fixed_decimals(2)
                    .range(min..=max),
            );
            out.field(name, &field);
            recipe.params.set(def.id, ParamValue::Float(v));
        }
        (ParamKind::Int { min, max, .. }, Some(ParamValue::Int(mut v))) => {
            let field = ui.add(DragValue::new(&mut v).range(min..=max));
            out.field(name, &field);
            recipe.params.set(def.id, ParamValue::Int(v));
        }
        (ParamKind::Bool { .. }, Some(ParamValue::Bool(mut v))) => {
            let check = ui
                .checkbox(&mut v, "")
                .on_hover_text(strings::param_label(generator, def));
            out.mark(name, &check);
            out.commit |= check.changed();
            recipe.params.set(def.id, ParamValue::Bool(v));
        }
        (ParamKind::Choice { options, .. }, Some(ParamValue::Choice(mut v))) => {
            let before = v.clone();
            let combo = ComboBox::from_id_salt(("gen-choice", def.id))
                .selected_text(strings::option_label(generator, def, &v))
                .show_ui(ui, |ui| {
                    for option in options {
                        let label = strings::option_label(generator, def, option);
                        if ui.selectable_label(v == *option, label).clicked() {
                            v = (*option).to_owned();
                        }
                    }
                });
            out.mark(name, &combo.response);
            out.commit |= v != before;
            recipe.params.set(def.id, ParamValue::Choice(v));
        }
        // A stored value of the wrong type cannot come from a validated recipe; show nothing.
        _ => {}
    }
}
