//! The 3D viewport panel: shows the texture rendered by the app, turns mouse / keyboard input
//! into camera gestures, picks objects and faces, and drives the transform gizmos. The UI never
//! touches the renderer; it reports what the user did.

use egui::{
    Align, Align2, Button, FontId, Key, Layout, Modifiers, PointerButton, Rect, RichText, Sense,
    TextureId, Ui, UiBuilder, Vec2, pos2,
};
use space3d_core::{Axis, NodeId, Pick, Scene, Transform, pick};

use crate::outliner::EditRequest;
use crate::scene_objects::Preview;
use crate::{strings, theme};

mod elements;
mod face_tools;
mod gizmo;
mod gizmo_drive;
mod light_markers;
mod mirror_plane;
mod modal;
mod perf;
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
    drag: Option<gizmo::Drag>,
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

    /// Forgets last frame's input (call once at the start of each shell frame).
    pub fn begin_frame(&mut self) {
        self.frame = None;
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
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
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
        self.toolbar(ui, rect, ctx, out);
        self.face_tools(ui, rect, ctx, out);
        self.overlay_texts(ui, rect, ctx);
        self.overlay_perf(ui, rect);
        let mut frame = Self::camera_frame(ui, &response, rect, ppp);
        if busy {
            // The wheel sets the bevel segments while an operator waits for its value.
            frame.zoom = 0.0;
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
                ui.painter().rect_filled(rect, 0.0, theme::BG_DEEP);
            }
        }
    }

    /// Tool and mode shortcuts (only while the pointer is over the viewport and no text field is active).
    fn handle_keys(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        if !response.hovered() || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        self.start_modal_on_key(ui, rect, ctx);
        if self.modal.is_some() {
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
            self.set_mode(SelectMode::Face, ctx, out);
        } else if pressed(Key::Num3) {
            self.set_mode(SelectMode::Edge, ctx, out);
        } else if pressed(Key::Num4) {
            self.set_mode(SelectMode::Vertex, ctx, out);
        } else if pressed(Key::Delete)
            && let Some(id) = ctx.selection
        {
            out.push(EditRequest::Remove(id));
        }
    }

    fn set_mode(&mut self, mode: SelectMode, ctx: &ViewportContext, out: &mut Vec<EditRequest>) {
        let holds_selection = match self.mode {
            SelectMode::Object => false,
            SelectMode::Face => !ctx.faces.is_empty(),
            SelectMode::Edge | SelectMode::Vertex => ctx.elements.of(ctx.selection).is_some(),
        };
        if mode != self.mode && holds_selection {
            // Changing the kind of element drops the old selection.
            out.push(EditRequest::Select(ctx.selection));
        }
        self.mode = mode;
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

    /// Selection-mode and gizmo buttons in the top-right corner.
    fn toolbar(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        ctx: &ViewportContext,
        out: &mut Vec<EditRequest>,
    ) {
        self.overlay_rects.clear();
        #[cfg(test)]
        self.symmetry_rects.clear();
        let mut rects = Vec::new();
        let builder = UiBuilder::new()
            .max_rect(rect.shrink(8.0))
            .layout(Layout::right_to_left(Align::TOP));
        ui.scope_builder(builder, |ui| {
            let mut tool_button = |ui: &mut Ui, tool: GizmoMode, label: String, key: &str| {
                let text = format!("{label} ({key})");
                let selected = self.tool == tool;
                let response = ui
                    .add(Button::selectable(selected, RichText::new(label)))
                    .on_hover_text(text);
                rects.push(response.rect);
                if response.clicked() {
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
                let response = ui.add(button).on_hover_text(format!("({key})"));
                rects.push(response.rect);
                if response.clicked() {
                    self.set_mode(mode, ctx, out);
                }
            };
            mode_button(ui, SelectMode::Vertex, strings::mode_vertex(), "4");
            mode_button(ui, SelectMode::Edge, strings::mode_edge(), "3");
            mode_button(ui, SelectMode::Face, strings::mode_face(), "2");
            mode_button(ui, SelectMode::Object, strings::mode_object(), "1");
        });
        if self.mode != SelectMode::Object {
            // Under the face info (top left), where it cannot run into the tools on the right.
            let builder = UiBuilder::new()
                .max_rect(rect.shrink(8.0).translate(Vec2::new(0.0, 34.0)))
                .layout(Layout::left_to_right(Align::TOP));
            ui.scope_builder(builder, |ui| {
                ui.label(strings::symmetry_label());
                for axis in Axis::ALL {
                    let selected = self.symmetry == Some(axis);
                    let label = axis.id().to_uppercase();
                    let response = ui
                        .add(Button::selectable(selected, RichText::new(label)))
                        .on_hover_text(strings::symmetry_hint());
                    rects.push(response.rect);
                    #[cfg(test)]
                    self.symmetry_rects.push((axis, response.rect));
                    if response.clicked() {
                        self.symmetry = if selected { None } else { Some(axis) };
                    }
                }
            });
        }
        self.overlay_rects.extend(rects);
    }

    /// Gesture cheat-sheet (bottom left) and the selected face (top left).
    fn overlay_texts(&self, ui: &Ui, rect: Rect, ctx: &ViewportContext) {
        let label = |text: String, anchor: Align2, at: egui::Pos2| {
            let galley = ui.painter().layout_no_wrap(
                text,
                FontId::proportional(theme::scaled(11.5)),
                theme::text(),
            );
            let box_rect = anchor
                .anchor_size(at, galley.size())
                .expand2(Vec2::new(6.0, 3.0));
            ui.painter()
                .rect_filled(box_rect, 4.0, theme::BG_DEEP.gamma_multiply(0.8));
            ui.painter()
                .galley(box_rect.min + Vec2::new(6.0, 3.0), galley, theme::text());
        };
        label(
            strings::viewport_hint(),
            Align2::LEFT_BOTTOM,
            rect.left_bottom() + Vec2::new(10.0, -10.0),
        );
        if let (Some(id), Some(&face)) = (ctx.selection, ctx.faces.last())
            && let Some(node) = ctx.scene.node(id)
        {
            let text = match ctx.faces.len() {
                1 => strings::face_info(&node.name, face),
                n => strings::faces_info(&node.name, n),
            };
            label(
                text,
                Align2::LEFT_TOP,
                rect.left_top() + Vec2::new(10.0, 10.0),
            );
        }
        if let (Some(id), Some(sel)) = (ctx.selection, ctx.elements.of(ctx.selection))
            && let Some(node) = ctx.scene.node(id)
        {
            let text = if sel.edges.is_empty() {
                strings::vertices_info(&node.name, sel.vertices.len())
            } else {
                strings::edges_info(&node.name, sel.edges.len())
            };
            label(
                text,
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
