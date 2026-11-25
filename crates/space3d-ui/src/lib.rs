//! egui theme, docking layout, workspaces, panels, command palette.
//!
//! This crate is the only one (besides the app wiring) that knows about egui widgets.

mod access_names;
mod appearance;
mod commands;
mod composite_canvas;
mod composite_export;
mod composite_panel;
mod keymap;
mod layout;
mod layout_scale;
mod log_panel;
mod outliner;
mod palette;
mod properties;
mod render_failure;
mod render_panel;
mod render_settings;
mod scene_objects;
mod settings;
mod shell;
mod strings;
mod theme;
mod thumbnail;
mod viewport;
mod workspace;

pub use access_names::name_controls;
pub use appearance::{Appearance, TEXT_SCALE_RANGE};
pub use commands::Command;
pub use composite_export::CompositeExport;
pub use composite_panel::object_id;
pub use keymap::{BindError, Keymap};
pub use layout::{LAYOUT_FORMAT_VERSION, LayoutError, Layouts};
pub use render_failure::{DenoiseFailure, RenderFailure};
pub use render_panel::{RenderCommand, RenderFilter, RenderLimit, RenderStatus, RenderView};
pub use render_settings::{
    ATROUS_SAMPLES, DenoiseMode, OidnDevice, RENDER_SAMPLES, RENDER_SIZES, RenderDevice,
    RenderSettings,
};
pub use scene_objects::{SceneCity, SceneField, SceneLight, SceneObject, SceneVolume};
pub use settings::{AUTOSAVE_MINUTES, SETTINGS_FORMAT_VERSION, Settings, SettingsError, UiMode};
pub use shell::{
    FileFailure, FileOp, FileRequest, IMAGE_SIZES, ImageFailure, ImagePass, ImageRequest,
    ImportOutcome, PassesProblem, Shell, TileFailure, UserTemplate,
};
pub use space3d_core::{
    AoParams, EasyAmbience, EasyShip, EmissionPattern, FogParams, ImageId, LensParams, Material,
    MaterialId, NodeId, PlanetParams, PostParams, PrimitiveKind, Recipe, SceneImage, ShadowParams,
    StarParams, Surface, WorldParams,
};
pub use theme::{apply_appearance, apply_theme};
pub use viewport::{PerfReport, ViewPose, ViewportFrame, ViewportView};
pub use workspace::{Panel, Workspace};

/// Short description of the GPU the application renders with, shown in the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuSummary {
    /// Adapter name as reported by the driver (e.g. "AMD Radeon 890M (RADV GFX1150)").
    pub name: String,
    /// Graphics backend in use (Vulkan, Dx12, Metal, Gl...).
    pub backend: String,
    /// Adapter class (discrete, integrated, software...).
    pub device_type: String,
}

/// Texture identifier egui uses to display the viewport image (re-exported for the app).
pub use egui::TextureId;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_runs_headless_in_every_workspace() {
        let ctx = egui::Context::default();
        apply_theme(&ctx);
        let gpu = GpuSummary {
            name: "test".into(),
            backend: "Vulkan".into(),
            device_type: "Cpu".into(),
        };
        let mut shell = Shell::new(Layouts::default(), gpu);
        for ws in Workspace::ALL {
            shell.set_active(ws);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.show(ui));
            output.textures_delta.clear(); // no GPU here; intentionally discard font uploads
            assert!(!output.shapes.is_empty(), "{ws:?} drew nothing");
        }
    }
}
