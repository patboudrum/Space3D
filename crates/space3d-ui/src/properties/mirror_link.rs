//! The live link of a mirror plane to another object (ADR-0132).
//!
//! "Follow object" works like "Plane of object" but stores a link: the plane then goes where the
//! object goes. While linked, the fields that set the plane by hand are disabled (they would be
//! overwritten at the next move); "Unlink" keeps the plane where it is and frees them.

use egui::Ui;
use space3d_core::{Axis, MirrorParams, NodeId, PlaneLink, Scene};

use super::mirror::other_objects;
use super::{Outcome, axis_name};
use crate::strings::{self, PropText};

/// A menu button listing every other object with one button per local axis; `pick` is called
/// with the object and axis that were clicked (the menu then closes) and says whether it changed
/// the modifier. Widgets are marked
/// `{prefix}-{index}` for the button and `{prefix}-{index}-{object}-{axis}` for the entries.
pub(super) fn object_axis_menu(
    ui: &mut Ui,
    (title, hint, prefix): (PropText, PropText, &str),
    (index, scene, node): (usize, &Scene, NodeId),
    out: &mut Outcome,
    mut pick: impl FnMut(NodeId, Axis) -> bool,
) {
    let menu = ui
        .menu_button(strings::properties(title), |ui| {
            let others = other_objects(scene, node);
            if others.is_empty() {
                ui.label(strings::properties(PropText::NoOtherObject));
            }
            for (id, label) in others {
                ui.horizontal(|ui| {
                    ui.label(label);
                    for axis in Axis::ALL {
                        let item = ui.button(axis_name(axis));
                        out.mark(
                            format!("{prefix}-{index}-{}-{}", id.raw(), axis.id()),
                            &item,
                        );
                        if item.clicked() {
                            out.commit |= pick(id, axis);
                            ui.close();
                        }
                    }
                });
            }
        })
        .response
        .on_hover_text(strings::properties(hint));
    out.mark(format!("{prefix}-{index}"), &menu);
}

/// The link line: what the plane follows (with "Unlink"), and the "Follow object" menu.
pub(super) fn follow_row(
    ui: &mut Ui,
    index: usize,
    (scene, node): (&Scene, NodeId),
    p: &mut MirrorParams,
    out: &mut Outcome,
) {
    ui.horizontal(|ui| {
        if let Some(link) = p.link {
            ui.label(status(scene, link));
            let unlink = ui
                .button(strings::properties(PropText::Unlink))
                .on_hover_text(strings::properties(PropText::UnlinkHint));
            out.mark(format!("unlink-{index}"), &unlink);
            if unlink.clicked() {
                p.link = None;
                out.commit = true;
            }
        }
        object_axis_menu(
            ui,
            (PropText::FollowObject, PropText::FollowObjectHint, "follow"),
            (index, scene, node),
            out,
            |object, axis| {
                let link = PlaneLink {
                    object: object.raw(),
                    axis,
                };
                let mut changed = p.link != Some(link);
                p.link = Some(link);
                // The plane goes there at once, so what is stored is already what is drawn.
                if let Some((normal, offset)) = scene.linked_plane(node, link) {
                    changed |= p.normal != Some(normal) || p.offset != offset;
                    p.normal = Some(normal);
                    p.offset = offset;
                }
                changed
            },
        );
    });
}

/// "Follows Wall (X)", or the note that the object is gone and the last plane is kept.
fn status(scene: &Scene, link: PlaneLink) -> String {
    match scene.linked_object(link).and_then(|id| scene.node(id)) {
        Some(object) => strings::mirror_link(&object.name, axis_name(link.axis)),
        None => strings::properties(PropText::LinkMissing),
    }
}
