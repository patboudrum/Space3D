//! egui theme, docking layout, workspaces, panels, command palette.
//!
//! This crate is the only one (besides the app wiring) that knows about egui widgets.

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

/// Applies the Space3D visual style to an egui context.
pub fn apply_theme(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
}

/// Draws the whole application shell for one frame.
///
/// P1.1 only shows a placeholder panel; docking and workspaces arrive in P1.2.
pub fn show_shell(root: &mut egui::Ui, gpu: &GpuSummary) {
    egui::CentralPanel::default().show(root, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.35);
            ui.heading(format!("Space3D {}", env!("CARGO_PKG_VERSION")));
            ui.add_space(8.0);
            ui.monospace(format!(
                "{} · {} · {}",
                gpu.name, gpu.backend, gpu.device_type
            ));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_runs_headless_and_emits_shapes() {
        let ctx = egui::Context::default();
        apply_theme(&ctx);
        let gpu = GpuSummary {
            name: "test".into(),
            backend: "Vulkan".into(),
            device_type: "Cpu".into(),
        };
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| show_shell(ui, &gpu));
        output.textures_delta.clear(); // no GPU here; intentionally discard font uploads
        assert!(!output.shapes.is_empty());
    }
}
