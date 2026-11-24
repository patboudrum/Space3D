//! Gizmo glue of the viewport panel: which target the gizmo drives (the object or the selected
//! face) and how a drag turns into preview / commit requests.

use egui::{Key, PointerButton, Rect, Ui};
use glam::DMat4;
use space3d_core::{ElementSelection, NodeId, Transform, elements_centroid, faces_centroid};

use super::{SelectMode, ViewportContext, ViewportPanel, gizmo};
use crate::outliner::EditRequest;
use crate::scene_objects::world_with_preview;

/// Transform that takes a face from `start` to `now` (both in the node's space).
fn face_delta(start: Transform, now: Transform) -> DMat4 {
    now.matrix() * start.matrix().inverse()
}

/// What the gizmo moves in the current selection mode.
enum Moved<'a> {
    /// The whole object.
    Object,
    /// The selected faces.
    Faces(&'a [u32]),
    /// The selected edges or vertices.
    Elements(&'a ElementSelection),
}

impl ViewportPanel {
    fn moved<'a>(&self, ctx: &'a ViewportContext) -> Moved<'a> {
        match self.mode {
            SelectMode::Face if !ctx.faces.is_empty() => Moved::Faces(ctx.faces),
            SelectMode::Edge | SelectMode::Vertex => ctx
                .elements
                .of(ctx.selection)
                .map_or(Moved::Object, Moved::Elements),
            _ => Moved::Object,
        }
    }

    /// The request that shows (`commit` false) or records (`commit` true) a drag that moved the
    /// gizmo from `start` to `to`. `None` if what the drag moves is no longer selected.
    pub(super) fn gizmo_request(
        &self,
        ctx: &ViewportContext,
        (node, faces, start): (NodeId, bool, Transform),
        to: Transform,
        commit: bool,
    ) -> Option<EditRequest> {
        let delta = face_delta(start, to);
        if !faces {
            return Some(if commit {
                EditRequest::Commit {
                    node,
                    from: start,
                    to,
                }
            } else {
                EditRequest::Preview(node, to)
            });
        }
        Some(match (self.moved(ctx), commit) {
            (Moved::Faces(f), false) => EditRequest::PreviewFace {
                node,
                faces: f.to_vec(),
                delta,
            },
            (Moved::Faces(f), true) => EditRequest::CommitFace {
                node,
                faces: f.to_vec(),
                delta,
            },
            (Moved::Elements(e), false) => EditRequest::PreviewElements {
                node,
                elements: e.clone(),
                delta,
            },
            (Moved::Elements(e), true) => EditRequest::CommitElements {
                node,
                elements: e.clone(),
                delta,
            },
            (Moved::Object, _) => return None,
        })
    }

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
        let moved = self.moved(ctx);
        if !matches!(moved, Moved::Object) {
            // Face / edge / vertex gizmo: pivot at the centre of the selection, frame = the node's
            // own axes. While dragging, the gizmo follows the previewed elements.
            let frame = match (&self.drag, self.last_preview) {
                (Some(d), Some(t)) if d.faces => t,
                (Some(d), None) if d.faces => d.start,
                _ => Transform::from_translation(match moved {
                    Moved::Faces(f) => faces_centroid(ctx.scene, id, f)?,
                    Moved::Elements(e) => elements_centroid(ctx.scene, id, e)?,
                    Moved::Object => unreachable!("checked above"),
                }),
            };
            return Some(gizmo::Target {
                id,
                local: frame,
                world: object_world * frame.matrix(),
                parent_world: object_world,
                faces: true,
            });
        }
        Some(gizmo::Target {
            id,
            local,
            world: object_world,
            parent_world,
            faces: false,
        })
    }

    fn drag_request(
        &self,
        ctx: &ViewportContext,
        drag: &gizmo::Drag,
        to: Transform,
        commit: bool,
    ) -> Option<EditRequest> {
        self.gizmo_request(ctx, (drag.node, drag.faces, drag.start), to, commit)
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
                out.extend(self.drag_request(ctx, &drag, transform, false));
            }
        }
        if response.drag_stopped() {
            self.drag = None;
            match self.last_preview.take() {
                Some(to) if to != drag.start => match self.drag_request(ctx, &drag, to, true) {
                    Some(request) => out.push(request),
                    None => out.push(EditRequest::CancelPreview),
                },
                _ => out.push(EditRequest::CancelPreview),
            }
        }
    }
}
