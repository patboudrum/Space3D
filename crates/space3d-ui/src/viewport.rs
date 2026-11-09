//! The 3D viewport panel: shows the texture rendered by the app, turns mouse / keyboard input
//! into camera gestures, picks objects and faces, and drives the transform gizmos. The UI never
//! touches the renderer; it reports what the user did.

use egui::{
    Align, Align2, Button, FontId, Key, Layout, Modifiers, PointerButton, Rect, RichText, Sense,
    TextureId, Ui, UiBuilder, Vec2, pos2,
};
use glam::DMat4;
use space3d_core::{NodeId, Scene, Transform, pick};

use crate::outliner::EditRequest;
use crate::scene_objects::{Preview, world_with_preview};
use crate::{strings, theme};

mod face_tools;
mod gizmo;
mod view;

pub use gizmo::GizmoMode;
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
}

/// What a click in the viewport selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SelectMode {
    /// Whole objects.
    #[default]
    Object,
    /// Faces of the clicked object.
    Face,
}

/// Read-only editor state the viewport needs to draw and to pick.
pub(crate) struct ViewportContext<'a> {
    pub scene: &'a Scene,
    pub selection: Option<NodeId>,
    pub face: Option<u32>,
    pub preview: Preview,
    /// Camera of the last rendered frame (`None` before the first render).
    pub view: Option<ViewportView>,
}

/// State of the viewport panel between frames.
#[derive(Debug, Default)]
pub(crate) struct ViewportPanel {
    amounts: face_tools::ToolAmounts,
    /// Where the face-tool buttons were drawn last frame (tests click them).
    #[cfg(test)]
    tool_rects: Vec<(space3d_core::MeshOp, Rect)>,
    texture: Option<TextureId>,
    frame: Option<ViewportFrame>,
    mode: SelectMode,
    tool: GizmoMode,
    drag: Option<gizmo::Drag>,
    /// Last transform previewed by the drag in progress.
    last_preview: Option<Transform>,
}

impl ViewportPanel {
    /// Texture holding the latest rendered image (`None` until the app has rendered one).
    pub fn set_texture(&mut self, texture: Option<TextureId>) {
        self.texture = texture;
    }

    /// Input gathered while drawing this frame; `None` if the viewport was not visible.
    pub fn take_frame(&mut self) -> Option<ViewportFrame> {
        self.frame.take()
    }

    /// Forgets last frame's input (call once at the start of each shell frame).
    pub fn begin_frame(&mut self) {
        self.frame = None;
    }

    /// Current selection mode (objects or faces).
    #[cfg(test)]
    pub fn select_mode(&self) -> SelectMode {
        self.mode
    }

    /// Draws the viewport; records camera gestures and appends edit requests to `out`.
    pub fn show(&mut self, ui: &mut Ui, ctx: &ViewportContext, out: &mut Vec<EditRequest>) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        let ppp = ui.ctx().pixels_per_point();
        self.paint_background(ui, rect);

        self.handle_keys(ui, &response, ctx, out);
        let target = self.gizmo_target(ctx);
        let alt = ui.input(|i| i.modifiers.alt);
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let hovered_axis = match (&self.drag, &target, ctx.view, pointer) {
            (None, Some(t), Some(v), Some(p)) if rect.contains(p) => {
                gizmo::hit_test(&v, rect, self.tool, t, p)
            }
            _ => None,
        };
        self.drive_drag(ui, &response, rect, ctx, target.as_ref(), out);
        if let (Some(t), Some(v)) = (&target, ctx.view) {
            let lit = self.drag.map(|d| d.axis()).or(hovered_axis);
            gizmo::draw(ui.painter(), &v, rect, self.tool, t, lit);
        }
        if hovered_axis.is_some() || self.drag.is_some() {
            ui.set_cursor_icon(egui::CursorIcon::Grab);
        }
        self.pick_on_click(&response, rect, ctx, hovered_axis, alt, out);
        self.toolbar(ui, rect, ctx, out);
        self.face_tools(ui, rect, ctx, out);
        self.overlay_texts(ui, rect, ctx);
        self.frame = Some(Self::camera_frame(ui, &response, rect, ppp));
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
                ui.painter().rect_filled(rect, 0.0, theme::BG_DEEP);
            }
        }
    }

    /// Tool and mode shortcuts (only while the pointer is over the viewport and no text field is active).
    fn handle_keys(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        if !response.hovered() || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if pressed(Key::W) {
            self.tool = GizmoMode::Move;
        } else if pressed(Key::E) {
            self.tool = GizmoMode::Rotate;
        } else if pressed(Key::R) {
            self.tool = GizmoMode::Scale;
        } else if pressed(Key::Num1) {
            self.set_mode(SelectMode::Object, ctx, out);
        } else if pressed(Key::Num2) {
            self.mode = SelectMode::Face;
        } else if pressed(Key::Delete)
            && let Some(id) = ctx.selection
        {
            out.push(EditRequest::Remove(id));
        }
    }

    fn set_mode(&mut self, mode: SelectMode, ctx: &ViewportContext, out: &mut Vec<EditRequest>) {
        if mode == SelectMode::Object && self.mode == SelectMode::Face && ctx.face.is_some() {
            out.push(EditRequest::Select(ctx.selection)); // leaving face mode drops the face
        }
        self.mode = mode;
    }

    /// The selected node as the gizmo needs it (with the live preview applied).
    fn gizmo_target(&self, ctx: &ViewportContext) -> Option<gizmo::Target> {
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
        Some(gizmo::Target {
            id,
            local,
            world: parent_world * local.matrix(),
            parent_world,
        })
    }

    /// Starts, follows and ends a gizmo drag; the scene only changes when it ends.
    fn drive_drag(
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
                out.push(EditRequest::Preview(drag.node, transform));
            }
        }
        if response.drag_stopped() {
            self.drag = None;
            match self.last_preview.take() {
                Some(to) if to != drag.start => out.push(EditRequest::Commit {
                    node: drag.node,
                    from: drag.start,
                    to,
                }),
                _ => out.push(EditRequest::CancelPreview),
            }
        }
    }

    /// A plain click selects what is under the pointer (or clears the selection).
    fn pick_on_click(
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
        match pick(ctx.scene, view.ray(pos, rect)) {
            Some(hit) if self.mode == SelectMode::Face => {
                out.push(EditRequest::SelectFace(hit.node, hit.face.index() as u32));
            }
            Some(hit) => out.push(EditRequest::Select(Some(hit.node))),
            None => out.push(EditRequest::Select(None)),
        }
    }

    /// Selection-mode and gizmo buttons in the top-right corner.
    fn toolbar(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        let builder = UiBuilder::new()
            .max_rect(rect.shrink(8.0))
            .layout(Layout::right_to_left(Align::TOP));
        ui.scope_builder(builder, |ui| {
            let mut tool_button = |ui: &mut Ui, tool: GizmoMode, label: String, key: &str| {
                let text = format!("{label} ({key})");
                let selected = self.tool == tool;
                if ui
                    .add(Button::selectable(selected, RichText::new(label)))
                    .on_hover_text(text)
                    .clicked()
                {
                    self.tool = tool;
                }
            };
            tool_button(ui, GizmoMode::Scale, strings::tool_scale(), "R");
            tool_button(ui, GizmoMode::Rotate, strings::tool_rotate(), "E");
            tool_button(ui, GizmoMode::Move, strings::tool_move(), "W");
            ui.add_space(12.0);
            let mut mode_button = |ui: &mut Ui, mode: SelectMode, label: String, key: &str| {
                let selected = self.mode == mode;
                let button = Button::selectable(selected, RichText::new(label));
                if ui.add(button).on_hover_text(format!("({key})")).clicked() {
                    self.set_mode(mode, ctx, out);
                }
            };
            mode_button(ui, SelectMode::Face, strings::mode_face(), "2");
            mode_button(ui, SelectMode::Object, strings::mode_object(), "1");
        });
    }

    /// Gesture cheat-sheet (bottom left) and the selected face (top left).
    fn overlay_texts(&self, ui: &Ui, rect: Rect, ctx: &ViewportContext) {
        let label = |text: String, anchor: Align2, at: egui::Pos2| {
            let galley = ui
                .painter()
                .layout_no_wrap(text, FontId::proportional(11.5), theme::TEXT);
            let box_rect = anchor
                .anchor_size(at, galley.size())
                .expand2(Vec2::new(6.0, 3.0));
            ui.painter()
                .rect_filled(box_rect, 4.0, theme::BG_DEEP.gamma_multiply(0.8));
            ui.painter()
                .galley(box_rect.min + Vec2::new(6.0, 3.0), galley, theme::TEXT);
        };
        label(
            strings::viewport_hint(),
            Align2::LEFT_BOTTOM,
            rect.left_bottom() + Vec2::new(10.0, -10.0),
        );
        if let (Some(id), Some(face)) = (ctx.selection, ctx.face)
            && let Some(node) = ctx.scene.node(id)
        {
            label(
                strings::face_info(&node.name, face),
                Align2::LEFT_TOP,
                rect.left_top() + Vec2::new(10.0, 10.0),
            );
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
                frame.reset = i.key_pressed(Key::Home);
            });
        }
        frame
    }
}

#[cfg(test)]
mod gizmo_tests;
#[cfg(test)]
mod tests;
