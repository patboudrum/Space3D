//! The compositor in the application: evaluates the shell's graph on the render's picture and
//! shows the result in the compositing preview.

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use space3d_compositor::{Compositor, Graph, SourceImage};
use space3d_ui::{Shell, Workspace};

use crate::path_render::PathRender;

/// Name of the source node that reads the render's picture.
const IMAGE: &str = "image";

/// Evaluates the graph when it or the picture changed, and only while the compositing workspace
/// is on screen.
pub struct Composite {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Built when the compositing workspace is first shown, so that a GPU that cannot run it
    /// costs nothing elsewhere.
    compositor: Option<Compositor>,
    texture: Option<TextureHandle>,
    /// The graph revision and the picture stamp the texture shows.
    shown: Option<(u64, Option<u64>)>,
}

impl Composite {
    /// A compositor on the application's device (its pipelines are built on first use).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            compositor: None,
            texture: None,
            shown: None,
        }
    }

    /// Brings the preview up to date. Returns whether a picture was just made.
    pub fn wire(&mut self, shell: &mut Shell, render: &PathRender, ctx: &Context) -> bool {
        if !shell.composite_visible() {
            return false;
        }
        let key = (shell.composite_revision(), render.source_stamp());
        if self.shown == Some(key) {
            return false;
        }
        self.shown = Some(key);
        let Some(source) = render.source_picture() else {
            self.texture = None;
            shell.set_composite_texture(None);
            shell.set_composite_error(None);
            return false;
        };
        let image = SourceImage {
            name: IMAGE,
            size: source.size,
            rgba: &source.rgba,
        };
        let (device, queue) = (&self.device, &self.queue);
        let compositor = self
            .compositor
            .get_or_insert_with(|| Compositor::new(device, queue));
        let result = compositor
            .evaluate(shell.composite_graph(), &[image])
            .and_then(|evaluated| Ok((evaluated.size(), evaluated.read_srgb8()?)));
        match result {
            Ok((size, bytes)) => {
                let picture = ColorImage::from_rgba_unmultiplied(size.map(|s| s as usize), &bytes);
                match &mut self.texture {
                    Some(texture) => texture.set(picture, TextureOptions::LINEAR),
                    None => {
                        self.texture =
                            Some(ctx.load_texture("composite", picture, TextureOptions::LINEAR));
                    }
                }
                shell.set_composite_texture(self.texture.as_ref().map(|t| (t.id(), size)));
                shell.set_composite_error(None);
            }
            Err(err) => {
                tracing::error!("compositing failed: {err}");
                shell.set_composite_error(Some(err.to_string()));
            }
        }
        true
    }
}

/// Dev hook `SPACE3D_DEV_COMPOSITE=<graph file>` (with `SPACE3D_DEV_RENDER`): once the render is
/// over, loads that graph file (`1` = the starting graph) and opens the compositing workspace;
/// the dev screenshot waits for it.
pub struct DevHook {
    file: Option<std::ffi::OsString>,
    /// Frame at which the workspace was opened.
    opened: Option<u64>,
}

impl DevHook {
    /// The hook the environment asks for (none if the variable is not set).
    pub fn from_env() -> Self {
        Self {
            file: std::env::var_os("SPACE3D_DEV_COMPOSITE"),
            opened: None,
        }
    }

    /// Opens the workspace the first time the render is over (`dev_frames`: frames the dev
    /// render has counted).
    pub fn step(&mut self, shell: &mut Shell, render: &PathRender, dev_frames: u32, frame: u64) {
        let Some(file) = &self.file else { return };
        let status = render.status();
        let over = dev_frames >= 10 && status.total > 0 && !status.running && !render.passes_busy();
        if !over || self.opened.is_some() {
            return;
        }
        if file != "1" {
            let graph = std::fs::read_to_string(file)
                .map_err(|e| e.to_string())
                .and_then(|text| Graph::from_json(&text).map_err(|e| e.to_string()));
            match graph {
                Ok(graph) => shell.set_composite_graph(graph),
                Err(err) => tracing::error!("dev composite graph: {err}"),
            }
        }
        shell.set_active(Workspace::Composite);
        self.opened = Some(frame);
    }

    /// Whether the screenshot must wait for the workspace to be opened and drawn.
    pub fn pending(&self, frame: u64) -> bool {
        self.file.is_some() && self.opened.is_none_or(|at| frame < at + 6)
    }
}

#[cfg(test)]
mod tests {
    use space3d_ui::{DenoiseMode, GpuSummary, Layouts};

    use super::*;
    use crate::path_render_tests::{settle, started};

    fn shell() -> Shell {
        let gpu = GpuSummary {
            name: "test".into(),
            backend: "test".into(),
            device_type: "test".into(),
        };
        Shell::new(Layouts::default(), gpu)
    }

    #[test]
    fn the_render_reaches_the_compositor_as_linear_light() {
        let Some((mut render, ctx, s)) = started(4, DenoiseMode::Off) else {
            return;
        };
        assert!(render.source_stamp().is_none() && render.source_picture().is_none());
        settle(&mut render, &ctx, &s);
        let picture = render.source_picture().expect("a picture");
        assert_eq!(picture.size, [32, 24]);
        assert_eq!(picture.rgba.len(), 32 * 24 * 4);
        // The sky of the test scene is (0.3, 0.4, 0.6) in linear light, seen in a corner.
        for (got, want) in picture.rgba[..3].iter().zip([0.3, 0.4, 0.6]) {
            assert!((got - want).abs() < 0.02, "{got} vs {want}");
        }
        assert_eq!(picture.rgba[3], 1.0);
        let stamp = render.source_stamp().expect("a stamp");
        assert_eq!(
            render.source_stamp(),
            Some(stamp),
            "stable while nothing changes"
        );
    }

    #[test]
    fn the_preview_is_made_only_when_visible_and_only_when_something_changed() {
        let Some((mut render, ctx, s)) = started(4, DenoiseMode::Off) else {
            return;
        };
        let (device, queue) = crate::path_render_tests::device().expect("a device");
        let mut composite = Composite::new(&device, &queue);
        let mut shell = shell();
        settle(&mut render, &ctx, &s);
        // Not on screen: nothing is evaluated.
        shell.set_active(Workspace::Model);
        assert!(!composite.wire(&mut shell, &render, &ctx));
        assert!(shell.composite_texture().is_none());
        // On screen: one evaluation, a picture of the render's size.
        shell.set_active(Workspace::Composite);
        assert!(composite.wire(&mut shell, &render, &ctx));
        assert_eq!(shell.composite_texture().map(|t| t.1), Some([32, 24]));
        assert_eq!(shell.composite_error(), None);
        // Nothing changed: nothing is evaluated again.
        assert!(!composite.wire(&mut shell, &render, &ctx));
        // A new render brings a new stamp, and with it a new evaluation.
        let before = render.source_stamp();
        let (scene, camera) = crate::path_render_tests::scene();
        render.start(&scene, &camera, &s);
        settle(&mut render, &ctx, &s);
        assert_ne!(render.source_stamp(), before);
        assert!(composite.wire(&mut shell, &render, &ctx));
    }
}
