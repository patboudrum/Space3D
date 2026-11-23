//! wgpu + egui-wgpu setup: instance, adapter, device and surface painting.

use std::sync::Arc;

use anyhow::{Context as _, anyhow};
use egui_wgpu::{
    RendererOptions, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew, winit::Painter,
};
use space3d_platform::GpuCapabilities;
use space3d_ui::GpuSummary;
use winit::{event_loop::ActiveEventLoop, window::Window};

/// Creates the egui-wgpu painter bound to `window` and describes the chosen adapter.
///
/// Developer overrides: `SPACE3D_ADAPTER=<name substring>` forces an adapter (e.g. `llvmpipe` for
/// software Vulkan), `SPACE3D_POWER=low|high` sets the power preference, and wgpu's own
/// `WGPU_BACKEND` applies too.
pub fn create_painter(
    event_loop: &ActiveEventLoop,
    ctx: &egui::Context,
    window: &Arc<Window>,
) -> anyhow::Result<(Painter, GpuSummary)> {
    let mut setup = WgpuSetupCreateNew::from_display_handle(event_loop.owned_display_handle());
    setup.power_preference = match std::env::var("SPACE3D_POWER").as_deref() {
        Ok("low") => wgpu::PowerPreference::LowPower,
        _ => wgpu::PowerPreference::HighPerformance,
    };
    if let Ok(wanted) = std::env::var("SPACE3D_ADAPTER") {
        let wanted = wanted.to_lowercase();
        setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
            adapters
                .iter()
                .find(|a| {
                    a.get_info().name.to_lowercase().contains(&wanted)
                        && surface.is_none_or(|s| a.is_surface_supported(s))
                })
                .cloned()
                .ok_or_else(|| format!("no adapter matching '{wanted}'"))
        }));
    }
    // Ask for GPU timestamps on top of egui's device when the adapter has them.
    let base = Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = Arc::new(move |adapter| {
        let mut descriptor = base(adapter);
        descriptor.required_features |= space3d_platform::optional_features(adapter.features());
        descriptor
    });
    let config = WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    };

    pollster::block_on(async {
        let mut painter =
            Painter::new(ctx.clone(), config, false, RendererOptions::default()).await;
        painter
            .set_window(egui::ViewportId::ROOT, Some(window.clone()))
            .await
            .context("no compatible GPU adapter for this window")?;
        let state = painter
            .render_state()
            .ok_or_else(|| anyhow!("wgpu render state missing after set_window"))?;
        let caps = GpuCapabilities::detect(&state.adapter);
        caps.log();
        tracing::info!(format = ?state.target_format, "surface format");
        let summary = GpuSummary {
            name: caps.name,
            backend: caps.backend,
            device_type: caps.device_type,
        };
        Ok((painter, summary))
    })
}
