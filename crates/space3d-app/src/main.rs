//! Space3D desktop application entry point.
// Release builds on Windows are GUI-subsystem programs (no console window behind the app); errors
// still reach `space3d.log` (`logging::init`, `App::fail`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod access;
mod app;
mod asteroids;
mod autosave;
mod city;
mod composite;
mod dev_easy;
mod fsutil;
mod gpu;
mod image_errors;
mod image_export;
mod layout_store;
mod logging;
mod path_build;
mod path_layers;
mod path_passes;
mod path_render;
#[cfg(test)]
mod path_render_tests;
mod path_save;
mod path_scene;
mod pose_hold;
mod project_file;
mod screenshot;
mod settings_store;
mod system_theme;
mod user_templates;
mod viewport;

use winit::event_loop::EventLoop;

fn main() -> anyhow::Result<()> {
    let log_path = logging::init();
    tracing::info!("Space3D {} starting", env!("CARGO_PKG_VERSION"));

    let event_loop = EventLoop::<access::AppEvent>::with_user_event().build()?;
    let mut app = app::App::new(log_path, event_loop.create_proxy());
    event_loop.run_app(&mut app)?;
    match app.error.take() {
        Some(err) => Err(err),
        None => Ok(()),
    }
}
