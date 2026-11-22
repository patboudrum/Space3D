//! The controls of the mix (blend mode, factor, mask input) and of the identifier mask.

use egui::{Checkbox, ComboBox, RichText, Slider, Ui};
use space3d_compositor::{BlendMode, MAX_MASK_SOFTNESS, NodeId, NodeKind};

use super::glare::row;
use crate::strings::{self, CompositeText};
use crate::theme;

const ROW: f32 = 30.0;

/// Height of a mix's controls: mode, factor and the line that names the mask input.
pub(super) const MIX_BODY_HEIGHT: f32 = 2.0 * ROW + 18.0;

/// Height of an identifier mask's controls: object, softness, invert and the hint.
pub(super) const BODY_HEIGHT: f32 = 3.0 * ROW + 18.0;

fn hint(ui: &mut Ui, short: CompositeText, long: CompositeText) {
    ui.label(
        RichText::new(strings::composite(short))
            .small()
            .color(theme::text_dim()),
    )
    .on_hover_text(strings::composite(long));
}

/// The controls of `kind`, which must be a mix.
pub(super) fn edit_mix(ui: &mut Ui, id: NodeId, kind: &mut NodeKind) {
    let NodeKind::Mix { mode, factor } = kind else {
        return;
    };
    row(ui, CompositeText::Mode, |ui| {
        ComboBox::from_id_salt(("composite-mode", id.0))
            .selected_text(strings::blend_mode(*mode))
            .show_ui(ui, |ui| {
                for m in BlendMode::ALL {
                    ui.selectable_value(mode, m, strings::blend_mode(m));
                }
            });
    });
    row(ui, CompositeText::Factor, |ui| {
        ui.add(Slider::new(factor, 0.0..=1.0));
    });
    hint(ui, CompositeText::MixHint, CompositeText::MixHintLong);
}

/// The name an object is listed under: "name (identifier)".
fn label(id: u32, objects: &[(u32, String)]) -> String {
    if id == 0 {
        return strings::composite(CompositeText::MaskSky);
    }
    match objects.iter().find(|(known, _)| *known == id) {
        Some((_, name)) => format!("{name} ({id})"),
        None => format!("ID {id}"),
    }
}

/// The controls of `kind`, which must be an identifier mask; `objects` are the scene's.
pub(super) fn edit_id_mask(
    ui: &mut Ui,
    node: NodeId,
    kind: &mut NodeKind,
    objects: &[(u32, String)],
) {
    let NodeKind::IdMask {
        id,
        softness,
        invert,
    } = kind
    else {
        return;
    };
    row(ui, CompositeText::MaskObject, |ui| {
        ComboBox::from_id_salt(("composite-mask-object", node.0))
            .width(120.0)
            .selected_text(label(*id, objects))
            .show_ui(ui, |ui| {
                ui.selectable_value(id, 0, label(0, objects));
                for (known, name) in objects {
                    ui.selectable_value(id, *known, format!("{name} ({known})"));
                }
            });
    });
    row(ui, CompositeText::MaskSoftness, |ui| {
        ui.add(Slider::new(softness, 0.0..=MAX_MASK_SOFTNESS));
    });
    ui.add(Checkbox::new(
        invert,
        strings::composite(CompositeText::MaskInvert),
    ));
    hint(ui, CompositeText::MaskHint, CompositeText::MaskHintLong);
}
