//! A plain click in the viewport: what it selects (a light, a volume, an object, a face, an
//! edge or a vertex, depending on the selection mode).

use egui::{PointerButton, Rect};
use space3d_core::{Pick, pick};

use super::{SelectMode, ViewportContext, ViewportPanel, elements, light_markers, volume_outlines};
use crate::outliner::EditRequest;

impl ViewportPanel {
    /// A plain click selects what is under the pointer (or clears the selection).
    pub(super) fn pick_on_click(
        &self,
        response: &egui::Response,
        rect: Rect,
        ctx: &ViewportContext,
        hovered_axis: Option<usize>,
        alt: bool,
        out: &mut Vec<EditRequest>,
    ) {
        if !response.clicked_by(PointerButton::Primary) || alt || hovered_axis.is_some() {
            return;
        }
        let (Some(view), Some(pos)) = (ctx.view, response.interact_pointer_pos()) else {
            return;
        };
        // A light's marker wins over what is behind it: lights have no mesh to click.
        if let Some(light) = light_markers::pick(ctx.scene, ctx.preview, &view, rect, pos) {
            out.push(EditRequest::Select(Some(light)));
            return;
        }
        // So does a volume's outline: it has no mesh either.
        if let Some(volume) = volume_outlines::pick(ctx.scene, ctx.preview, &view, rect, pos) {
            out.push(EditRequest::Select(Some(volume)));
            return;
        }
        match pick(ctx.scene, view.ray(pos, rect)) {
            // A face built by a boolean modifier belongs to no base face: it selects the object.
            Some(Pick {
                node, face: None, ..
            }) => out.push(EditRequest::Select(Some(node))),
            Some(Pick {
                node,
                face: Some(face),
                ..
            }) if self.mode == SelectMode::Face => {
                let face = face.index() as u32;
                // Shift+click adds a face to the selection (or removes it).
                out.push(if response.ctx.input(|i| i.modifiers.shift) {
                    EditRequest::ToggleFace(node, face)
                } else {
                    EditRequest::SelectFace(node, face)
                });
            }
            Some(Pick {
                node,
                face: Some(face),
                ..
            }) if matches!(self.mode, SelectMode::Edge | SelectMode::Vertex) => {
                let shift = response.ctx.input(|i| i.modifiers.shift);
                match elements::pick_element(ctx, &view, rect, pos, (node, face), self.mode) {
                    Some(e) if shift => out.push(EditRequest::ToggleElement(node, e)),
                    Some(e) => out.push(EditRequest::SelectElement(node, e)),
                    // Nothing close enough: a plain click clears the selection, Shift+click keeps it.
                    None if !shift => out.push(EditRequest::Select(Some(node))),
                    None => {}
                }
            }
            Some(hit) => out.push(EditRequest::Select(Some(hit.node))),
            None => out.push(EditRequest::Select(None)),
        }
    }
}
