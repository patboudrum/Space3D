//! The 3D viewport panel: shows the texture rendered by the app, turns mouse / keyboard input
//! into camera gestures, picks objects and faces, and drives the transform gizmos. The UI never
//! touches the renderer; it reports what the user did.

use egui::{Key, PointerButton, Rect, Sense, TextureId, Ui, pos2};
use space3d_core::{Axis, NodeId, Scene, Transform};

use crate::outliner::EditRequest;
use crate::scene_objects::Preview;
use crate::theme;

mod click;
mod elements;
mod face_tools;
mod focus;
mod gizmo;
mod gizmo_access;
mod gizmo_drive;
mod gizmo_keys;
mod keys;
mod light_markers;
mod mirror_plane;
mod modal;
mod perf;
mod toolbar;
mod view;
mod volume_outlines;

pub use gizmo::GizmoMode;
pub use perf::PerfReport;
pub use view::ViewportView;

/// Pinch / Ctrl+scroll zoom factor to scroll-point equivalent (`ln(factor) * this`).
const PINCH_TO_SCROLL: f32 = 400.0;

/// What the user did in the viewport during one frame, in physical pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ViewportFrame {
    /// Size the image should be rendered at, in physical pixels.
    pub size_px: [u32; 2],
    /// Orbit drag since last frame.
    pub orbit: [f32; 2],
    /// Pan drag since last frame.
    pub pan: [f32; 2],
    /// Zoom amount (positive = zoom in), in scroll points.
    pub zoom: f32,
    /// The user asked to go back to the default view.
    pub reset: bool,
    /// World box `(min, max)` the camera should be brought to look at (a model was imported).
    pub frame_bounds: Option<(glam::DVec3, glam::DVec3)>,
    /// Point of view the camera should take (a model file brought its own camera); wins over
    /// `frame_bounds`.
    pub view_pose: Option<ViewPose>,
}

/// Where the camera should stand, from a camera of an imported file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewPose {
    /// Position in the world.
    pub eye: glam::DVec3,
    /// Unit vector to look along.
    pub forward: glam::DVec3,
    /// A point the view should be centred on in depth (the imported model's middle).
    pub look_at: Option<glam::DVec3>,
}

/// What a click in the viewport selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SelectMode {
    /// Whole objects.
    #[default]
    Object,
    /// Faces of the clicked object.
    Face,
    /// Edges of the clicked object.
    Edge,
    /// Vertices of the clicked object.
    Vertex,
}

/// Read-only editor state the viewport needs to draw and to pick.
pub(crate) struct ViewportContext<'a> {
    pub scene: &'a Scene,
    pub selection: Option<NodeId>,
    /// Selected faces of the selected mesh; the last one is the active face.
    pub faces: &'a [u32],
    /// Selected edges or vertices (they count for the selected node only).
    pub elements: &'a space3d_core::ElementSelection,
    /// The mesh shown instead of the selected node's own while a gizmo drags faces or elements.
    pub mesh_preview: &'a crate::scene_objects::MeshPreview,
    pub preview: Preview,
    /// The modifier stack shown instead of the selected node's own while a parameter is dragged.
    pub modifier_preview: &'a crate::scene_objects::ModifierPreview,
    /// Camera of the last rendered frame (`None` before the first render).
    pub view: Option<ViewportView>,
}

/// State of the viewport panel between frames.
#[derive(Debug, Default)]
pub(crate) struct ViewportPanel {
    amounts: face_tools::ToolAmounts,
    /// The operator started from the keyboard that is waiting for its value.
    modal: Option<modal::Modal>,
    /// Buttons drawn over the viewport last frame: a press there never starts a gizmo drag.
    overlay_rects: Vec<Rect>,
    /// What the performance overlay shows (`None` = hidden).
    perf: Option<PerfReport>,
    /// Where the face-tool buttons were drawn last frame (tests click them).
    #[cfg(test)]
    tool_rects: Vec<(space3d_core::MeshOp, Rect)>,
    /// Where the region / individual switch was drawn last frame (tests click it).
    #[cfg(test)]
    mode_rect: Option<Rect>,
    /// Where the symmetry buttons were drawn last frame (tests click them).
    #[cfg(test)]
    symmetry_rects: Vec<(Axis, Rect)>,
    texture: Option<TextureId>,
    frame: Option<ViewportFrame>,
    mode: SelectMode,
    /// Modeling symmetry: the axis whose mirror plane (through the object's origin) makes an edit
    /// of faces, edges or vertices apply to their mirror image too. UI state, not saved.
    symmetry: Option<Axis>,
    tool: GizmoMode,
    /// What the keyboard does in the view.
    keys: keys::ViewKeys,
    /// Commands the palette asked for, done on the next frame the view is drawn.
    queued: Vec<crate::commands::Command>,
    /// Whether the view was drawn last shell frame / has been drawn in this one.
    shown_last: bool,
    shown_now: bool,
    /// The view has the focus and got it from the keyboard (Tab), so the ring shows.
    keyboard_focus: bool,
    /// The palette asked to move the focus to the view, done on the next frame it is drawn.
    focus_wanted: bool,
    /// The view is only for looking (Easy mode): the keyboard does not step the selection.
    look_only: bool,
    drag: Option<gizmo::Drag>,
    /// What a screen reader says about the last gizmo step from the keyboard, and for which object.
    announcement: Option<(NodeId, String)>,
    /// Last transform previewed by the drag in progress.
    last_preview: Option<Transform>,
}

impl ViewportPanel {
    /// Texture holding the latest rendered image (`None` until the app has rendered one).
    pub fn set_texture(&mut self, texture: Option<TextureId>) {
        self.texture = texture;
    }

    /// What the performance overlay shows (`None` hides it).
    pub fn set_perf(&mut self, report: Option<PerfReport>) {
        self.perf = report;
    }

    /// Input gathered while drawing this frame; `None` if the viewport was not visible.
    pub fn take_frame(&mut self) -> Option<ViewportFrame> {
        self.frame.take()
    }

    /// Makes the view look-only (Easy mode: nothing is selected or edited from it) or not.
    pub fn set_look_only(&mut self, look_only: bool) {
        self.look_only = look_only;
    }

    /// Forgets last frame's input (call once at the start of each shell frame).
    pub fn begin_frame(&mut self) {
        self.frame = None;
        self.age_queue();
    }

    /// The modeling symmetry axis in force: `None` in object mode, where nothing is mirrored.
    pub fn model_symmetry(&self) -> Option<Axis> {
        self.symmetry.filter(|_| self.mode != SelectMode::Object)
    }

    /// Puts the panel in `mode` with the symmetry `axis` (shell tests).
    #[cfg(test)]
    pub fn use_symmetry(&mut self, mode: SelectMode, axis: Option<Axis>) {
        self.mode = mode;
        self.symmetry = axis;
    }

    /// Current selection mode (objects or faces).
    #[cfg(test)]
    pub fn select_mode(&self) -> SelectMode {
        self.mode
    }

    /// Draws the viewport; records camera gestures and appends edit requests to `out`.
    pub fn show(&mut self, ui: &mut Ui, ctx: &ViewportContext, out: &mut Vec<EditRequest>) {
        self.shown_now = true;
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let state = self.state_text(ctx);
        self.track_focus(ui, &response, &state);
        let ppp = ui.ctx().pixels_per_point();
        self.paint_background(ui, rect);

        // While an operator waits for its value the pointer sets it: no gizmo, no picking.
        let busy = self.modal.is_some();
        if busy {
            self.run_modal(ui, &response, rect, ctx, out);
        } else {
            self.handle_keys(ui, &response, rect, ctx, out);
        }
        let target = if busy { None } else { self.gizmo_target(ctx) };
        let alt = ui.input(|i| i.modifiers.alt);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let hovered_axis = match (&self.drag, &target, ctx.view, pointer) {
            (None, Some(t), Some(v), Some(p)) if rect.contains(p) => {
                gizmo::hit_test(&v, rect, self.tool, t, p)
            }
            _ => None,
        };
        self.drive_drag(ui, &response, rect, ctx, target.as_ref(), out);
        if !busy && self.owns_keyboard(ui, &response) {
            self.gizmo_keys(ui, ctx, target.as_ref(), out);
        }
        if let (Some(t), Some(v)) = (&target, ctx.view) {
            let lit = self.drag.map(|d| d.axis()).or(hovered_axis);
            gizmo::draw(ui.painter(), &v, rect, self.tool, t, lit);
        }
        if let Some(v) = ctx.view {
            elements::draw(
                ui.painter(),
                &v,
                rect,
                ctx,
                (self.mode, self.model_symmetry()),
            );
            light_markers::draw(
                ui.painter(),
                &v,
                rect,
                ctx.scene,
                ctx.preview,
                ctx.selection,
            );
        }
        if let Some(v) = ctx.view {
            mirror_plane::draw(ui.painter(), &v, rect, ctx);
            volume_outlines::draw(
                ui.painter(),
                &v,
                rect,
                ctx.scene,
                ctx.preview,
                ctx.selection,
            );
        }
        if hovered_axis.is_some() || self.drag.is_some() {
            ui.set_cursor_icon(egui::CursorIcon::Grab);
        }
        if !busy {
            self.pick_on_click(&response, rect, ctx, hovered_axis, alt, out);
        }
        self.gizmo_access(ui, &response, ctx, target.as_ref());
        self.toolbar(ui, rect, ctx, out);
        self.face_tools(ui, rect, ctx, out);
        self.overlay_texts(ui, rect, ctx);
        self.overlay_perf(ui, rect);
        self.draw_focus(ui, rect, state);
        let mut frame = Self::camera_frame(ui, &response, rect, ppp);
        if busy {
            // The wheel sets the bevel segments while an operator waits for its value.
            frame.zoom = 0.0;
        } else if self.owns_keyboard(ui, &response) {
            self.keyboard_camera(ui, ppp, &mut frame);
        }
        self.frame = Some(frame);
    }

    fn paint_background(&self, ui: &Ui, rect: Rect) {
        match self.texture {
            Some(texture) => {
                ui.painter().image(
                    texture,
                    rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            None => {
                ui.painter().rect_filled(rect, 0.0, theme::bg_deep());
            }
        }
    }

    /// Camera gestures of this frame.
    fn camera_frame(ui: &Ui, response: &egui::Response, rect: Rect, ppp: f32) -> ViewportFrame {
        let mut frame = ViewportFrame {
            size_px: [
                (rect.width() * ppp).round().max(1.0) as u32,
                (rect.height() * ppp).round().max(1.0) as u32,
            ],
            ..Default::default()
        };
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let gesture_button = response.dragged_by(PointerButton::Middle)
            || (alt && response.dragged_by(PointerButton::Primary));
        if gesture_button {
            let delta = response.drag_delta() * ppp;
            if shift {
                frame.pan = [delta.x, delta.y];
            } else {
                frame.orbit = [delta.x, delta.y];
            }
        }
        if response.hovered() {
            ui.input(|i| {
                frame.zoom = i.smooth_scroll_delta.y + i.zoom_delta().ln() * PINCH_TO_SCROLL;
                // Ctrl+Home is the gizmo's uniform scale, not the camera.
                frame.reset = i.key_pressed(Key::Home) && !i.modifiers.command;
            });
        }
        frame
    }
}

#[cfg(test)]
mod gizmo_tests;
#[cfg(test)]
mod tests;
