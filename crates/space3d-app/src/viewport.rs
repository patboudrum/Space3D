//! Glue between the UI viewport panel and the offscreen renderer: applies camera gestures,
//! resizes the target, renders, and exposes the image to egui as a native texture.

use egui_wgpu::RenderState;
use space3d_render::{Camera, DrawObject, MeshKey, ViewportRenderer};
use space3d_ui::{PrimitiveKind, SceneObject, TextureId, ViewportFrame, ViewportView};

/// Owns the camera and the offscreen renderer of the (single, shared) 3D viewport.
pub struct ViewportBridge {
    state: RenderState,
    renderer: ViewportRenderer,
    camera: Camera,
    texture: Option<TextureId>,
}

impl ViewportBridge {
    /// Creates the renderer on the same device as the UI.
    pub fn new(state: RenderState) -> Self {
        let renderer = ViewportRenderer::new(&state.device, &state.queue);
        Self {
            state,
            renderer,
            camera: Camera::default(),
            texture: None,
        }
    }

    /// Whether an egui texture is bound yet (false before the first render).
    pub fn has_texture(&self) -> bool {
        self.texture.is_some()
    }

    /// The camera as the UI needs it for picking and gizmos.
    pub fn view(&self) -> ViewportView {
        let (right, up, forward) = self.camera.basis_f64();
        ViewportView {
            eye: self.camera.eye(),
            right,
            up,
            forward,
            tan_half_fov: (self.camera.fov_y * 0.5).tan(),
        }
    }

    /// Key under which a primitive's mesh is stored in the renderer.
    fn mesh_key(primitive: PrimitiveKind) -> MeshKey {
        PrimitiveKind::ALL
            .iter()
            .position(|&p| p == primitive)
            .unwrap_or(0) as MeshKey
    }

    /// Applies this frame's gestures, renders the scene objects, and returns the texture to display.
    pub fn update(&mut self, frame: &ViewportFrame, objects: &[SceneObject]) -> Option<TextureId> {
        if frame.reset {
            self.camera.reset();
        }
        let [ox, oy] = frame.orbit.map(f64::from);
        let [px, py] = frame.pan.map(f64::from);
        self.camera.orbit(ox, oy);
        self.camera.pan(px, py, f64::from(frame.size_px[1]));
        self.camera.zoom(f64::from(frame.zoom));

        if self.renderer.resize(frame.size_px) {
            self.bind_texture();
        }
        let draw: Vec<DrawObject> = objects
            .iter()
            .map(|object| {
                let key = Self::mesh_key(object.primitive);
                if !self.renderer.has_mesh(key) {
                    self.renderer
                        .upload_mesh(key, &object.primitive.mesh().flat_mesh());
                }
                DrawObject {
                    mesh: key,
                    world: object.world,
                    selected: object.selected,
                    face: object.face,
                }
            })
            .collect();
        self.renderer.render(&self.camera, &draw);
        self.texture
    }

    /// (Re)binds the renderer's current target to an egui texture id.
    fn bind_texture(&mut self) {
        let Some(view) = self.renderer.display_view() else {
            return;
        };
        let mut egui_renderer = self.state.renderer.write();
        match self.texture {
            Some(id) => egui_renderer.update_egui_texture_from_wgpu_texture(
                &self.state.device,
                view,
                wgpu::FilterMode::Linear,
                id,
            ),
            None => {
                self.texture = Some(egui_renderer.register_native_texture(
                    &self.state.device,
                    view,
                    wgpu::FilterMode::Linear,
                ));
            }
        }
    }
}
