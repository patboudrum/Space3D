//! Gizmo glue of the viewport panel: which target the gizmo drives (the object or the selected
//! face) and how a drag turns into preview / commit requests.

use egui::{Key, PointerButton, Rect, Ui};
use glam::DMat4;
use space3d_core::Transform;

use super::{SelectMode, ViewportContext, ViewportPanel, gizmo};
use crate::outliner::EditRequest;
use crate::scene_objects::world_with_preview;

/// Transform that takes a face from where the drag started to `now` (both in the node's space).
fn face_delta(drag: &gizmo::Drag, now: Transform) -> DMat4 {
    now.matrix() * drag.start.matrix().inverse()
}

impl ViewportPanel {
    /// The selected node as the gizmo needs it (with the live preview applied).
    pub(super) fn gizmo_target(&self, ctx: &ViewportContext) -> Option<gizmo::Target> {
        let id = ctx.selection?;
        let node = ctx.scene.node(id)?;
        let local = match ctx.preview {
            Some((previewed, t)) if previewed == id => t,
            _ => node.transform,
        };
        let parent_world = match node.parent {
            Some(parent) => world_with_preview(ctx.scene, parent, ctx.preview)?,
            None => DMat4::IDENTITY,
        };
        let object_world = parent_world * local.matrix();
        if self.mode == SelectMode::Face
            && let Some(face) = ctx.face
        {
            // Face gizmo: pivot at the face centre, frame = the node's own axes. While dragging,
            // the gizmo follows the previewed face.
            let frame = match (&self.drag, self.last_preview) {
                (Some(d), Some(t)) if d.face == Some(face) => t,
                (Some(d), None) if d.face == Some(face) => d.start,
                _ => Transform::from_translation(node.face_centroid(face)?),
            };
            return Some(gizmo::Target {
                id,
                local: frame,
                world: object_world * frame.matrix(),
                parent_world: object_world,
                face: Some(face),
            });
        }
        Some(gizmo::Target {
            id,
            local,
            world: object_world,
            parent_world,
            face: None,
        })
    }

    /// Starts, follows and ends a gizmo drag; the scene only changes when it ends.
    pub(super) fn drive_drag(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        rect: Rect,
        ctx: &ViewportContext,
        target: Option<&gizmo::Target>,
        out: &mut Vec<EditRequest>,
    ) {
        let alt = ui.input(|i| i.modifiers.alt);
        if self.drag.is_none()
            && response.drag_started_by(PointerButton::Primary)
            && !alt
            && let (Some(t), Some(view)) = (target, ctx.view)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && !self.overlay_rects.iter().any(|r| r.contains(origin))
            && let Some(axis) = gizmo::hit_test(&view, rect, self.tool, t, origin)
        {
            self.drag = gizmo::begin(&view, rect, self.tool, t, axis, view.ray(origin, rect));
            self.last_preview = None;
        }
        let Some(drag) = self.drag else {
            return;
        };
        if !ctx.scene.contains(drag.node) || ui.input(|i| i.key_pressed(Key::Escape)) {
            self.drag = None;
            out.push(EditRequest::CancelPreview);
            return;
        }
        if response.dragged_by(PointerButton::Primary)
            && let (Some(view), Some(pos)) = (ctx.view, ui.input(|i| i.pointer.latest_pos()))
        {
            let uniform = ui.input(|i| i.modifiers.shift);
            if let Some(transform) = gizmo::update(&drag, view.ray(pos, rect), uniform) {
                self.last_preview = Some(transform);
                out.push(match drag.face {
                    Some(face) => EditRequest::PreviewFace {
                        node: drag.node,
                        face,
                        delta: face_delta(&drag, transform),
                    },
                    None => EditRequest::Preview(drag.node, transform),
                });
            }
        }
        if response.drag_stopped() {
            self.drag = None;
            match self.last_preview.take() {
                Some(to) if to != drag.start => out.push(match drag.face {
                    Some(face) => EditRequest::CommitFace {
                        node: drag.node,
                        face,
                        delta: face_delta(&drag, to),
                    },
                    None => EditRequest::Commit {
                        node: drag.node,
                        from: drag.start,
                        to,
                    },
                }),
                _ => out.push(EditRequest::CancelPreview),
            }
        }
    }
}
