//! Glue between the UI viewport panel and the offscreen renderer: applies camera gestures,
//! resizes the target, renders, and exposes the image to egui as a native texture.

use egui_wgpu::RenderState;
use space3d_render::{Camera, ViewportRenderer};
use space3d_ui::{TextureId, ViewportFrame};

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

    /// Applies this frame's gestures, renders, and returns the texture to display.
    pub fn update(&mut self, frame: &ViewportFrame) -> Option<TextureId> {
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
        self.renderer.render(&self.camera);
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
