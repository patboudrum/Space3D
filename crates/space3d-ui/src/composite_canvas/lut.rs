//! The controls of the LUT node: the `.cube` file and the strength.

use egui::{Id, Slider, TextEdit, Ui};
use space3d_compositor::NodeId;
use space3d_compositor::NodeKind;

use super::glare::row;
use crate::strings::{self, CompositeText};

const ROW: f32 = 30.0;

/// Height of the controls of a LUT node (the file, then the strength).
pub(super) const BODY_HEIGHT: f32 = 2.0 * ROW;

/// The controls of `kind`, which must be a LUT node.
///
/// The path is typed into a buffer that only reaches the graph when the field loses focus (or
/// on Enter): evaluating the graph, and recording an undo step, on every keystroke would read
/// half-typed paths.
pub(super) fn edit(ui: &mut Ui, id: NodeId, kind: &mut NodeKind) {
    let NodeKind::Lut { path, strength } = kind else {
        return;
    };
    let key = Id::new(("composite-lut-path", id.0));
    row(ui, CompositeText::LutFile, |ui| {
        let mut buffer = ui
            .data_mut(|d| d.get_temp::<String>(key))
            .unwrap_or_else(|| path.clone());
        let field = ui
            .add(
                TextEdit::singleline(&mut buffer)
                    .desired_width(f32::INFINITY)
                    .hint_text("…/look.cube"),
            )
            .on_hover_text(strings::composite(CompositeText::LutHint));
        if field.lost_focus() {
            *path = buffer.trim().to_owned();
            ui.data_mut(|d| d.remove_temp::<String>(key));
        } else if field.has_focus() || buffer != *path {
            ui.data_mut(|d| d.insert_temp(key, buffer));
        }
    });
    row(ui, CompositeText::Strength, |ui| {
        ui.add(Slider::new(strength, 0.0..=1.0));
    });
}
