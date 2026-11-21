//! Connects the render panels to the renderer.

use egui::Context;
use space3d_ui::{RenderCommand, Shell, ViewportView};

use super::{Display, PathRender};
use crate::path_scene::{self, SceneData};

/// Connects the render panels to the renderer: starts or cancels what they asked for, draws a
/// slice of the render and tells the panels how it goes. Returns whether to draw another frame.
pub fn wire(
    shell: &mut Shell,
    render: &mut PathRender,
    view: &ViewportView,
    ctx: &Context,
) -> bool {
    match shell.take_render_command() {
        Some(RenderCommand::Start) => {
            let settings = shell.render_settings();
            let data = SceneData {
                objects: shell.scene_objects(),
                cities: shell.scene_cities(),
                fields: shell.scene_fields(),
                materials: shell.materials(),
                images: shell.images(),
                lights: shell.scene_lights(),
                volumes: shell.scene_volumes(),
                world: shell.world(),
                fog: shell.fog(),
            };
            render.start_scene(data, path_scene::camera(view), &settings);
        }
        Some(RenderCommand::Cancel) => render.cancel(),
        None => {}
    }
    if let Some(path) = shell.take_render_save() {
        match render.save(&path) {
            Ok(size) => shell.image_exported(&path, size),
            Err(err) => shell.image_failed(err),
        }
    }
    let display = Display {
        view: shell.render_view(),
        ao: shell.ao(),
        passes: passes_wanted(shell),
    };
    let again = render.tick(ctx, &shell.render_settings(), &display);
    shell.set_render_status(render.status().clone());
    shell.set_render_texture(render.texture());
    again
}

/// Whether the compositing graph on show reads the tracer's passes (they are then drawn
/// whatever the render preview shows).
pub fn passes_wanted(shell: &Shell) -> bool {
    shell.composite_visible()
        && (shell.composite_export_wants_passes()
            || shell
                .composite_graph()
                .source_names()
                .into_iter()
                .any(space3d_compositor::is_pass_source))
}
