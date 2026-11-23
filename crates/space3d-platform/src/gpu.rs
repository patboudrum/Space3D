//! GPU capability detection: what the selected adapter can do, logged at startup so later phases
//! (HDR targets, compute path tracer, timestamps) can degrade gracefully instead of crashing.

use wgpu::{
    Adapter, AdapterInfo, DeviceType, DownlevelFlags, Features, Limits, TextureFormat,
    TextureFormatFeatureFlags, TextureUsages,
};

/// The optional device features Space3D asks for when the adapter offers them: GPU timestamps
/// (both flavours, since the renderer stamps between passes), for the per-pass times of the
/// performance overlay. Everything works without them.
pub fn optional_features(available: Features) -> Features {
    let timestamps = Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if available.contains(timestamps) {
        timestamps
    } else {
        Features::empty()
    }
}

/// What the GPU adapter supports, reduced to the facts Space3D decides on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuCapabilities {
    /// Adapter name as reported by the driver.
    pub name: String,
    /// Graphics backend (Vulkan, Dx12, Metal, Gl...).
    pub backend: String,
    /// Adapter class (discrete, integrated, virtual, software...).
    pub device_type: String,
    /// Driver name and version string.
    pub driver: String,
    /// `true` for CPU rasterizers such as `llvmpipe` / WARP (slow: lower quality defaults).
    pub is_software: bool,
    /// Compute shaders are available (required by the GPU path tracer).
    pub compute: bool,
    /// Timestamp queries (GPU profiling).
    pub timestamp_query: bool,
    /// 32-bit float textures can be filtered (accumulation buffers).
    pub float32_filterable: bool,
    /// Half-precision shader arithmetic.
    pub shader_f16: bool,
    /// `Rgba16Float` can be rendered to and filtered (HDR render targets).
    pub hdr_target: bool,
    /// 4x MSAA works on `Rgba8UnormSrgb` render targets.
    pub msaa_x4: bool,
    /// Hardware ray queries (experimental in wgpu; not used yet).
    pub ray_query: bool,
    /// Largest 2D texture side in pixels.
    pub max_texture_2d: u32,
    /// Largest buffer in bytes.
    pub max_buffer_size: u64,
    /// Largest storage-buffer binding in bytes (BVH / triangle buffers).
    pub max_storage_binding: u64,
    /// Storage buffers bindable per shader stage.
    pub max_storage_buffers: u32,
    /// Maximum threads per compute workgroup.
    pub max_workgroup_invocations: u32,
}

/// Facts that cannot be read from plain `wgpu` value types (queried from the adapter).
#[derive(Debug, Clone, Copy, Default)]
pub struct FormatSupport {
    /// `Rgba16Float` renderable and filterable.
    pub hdr_target: bool,
    /// 4x MSAA on `Rgba8UnormSrgb`.
    pub msaa_x4: bool,
}

impl GpuCapabilities {
    /// Queries `adapter`.
    pub fn detect(adapter: &Adapter) -> Self {
        let hdr = adapter.get_texture_format_features(TextureFormat::Rgba16Float);
        let ldr = adapter.get_texture_format_features(TextureFormat::Rgba8UnormSrgb);
        let support = FormatSupport {
            hdr_target: hdr
                .allowed_usages
                .contains(TextureUsages::RENDER_ATTACHMENT)
                && hdr.flags.contains(TextureFormatFeatureFlags::FILTERABLE),
            msaa_x4: ldr
                .flags
                .contains(TextureFormatFeatureFlags::MULTISAMPLE_X4),
        };
        Self::from_parts(
            &adapter.get_info(),
            adapter.features(),
            &adapter.limits(),
            adapter.get_downlevel_capabilities().flags,
            support,
        )
    }

    /// Builds the summary from raw wgpu values (also the seam used by tests).
    pub fn from_parts(
        info: &AdapterInfo,
        features: Features,
        limits: &Limits,
        downlevel: DownlevelFlags,
        support: FormatSupport,
    ) -> Self {
        Self {
            name: info.name.clone(),
            backend: format!("{:?}", info.backend),
            device_type: format!("{:?}", info.device_type),
            driver: format!("{} {}", info.driver, info.driver_info)
                .trim()
                .to_owned(),
            is_software: info.device_type == DeviceType::Cpu,
            compute: downlevel.contains(DownlevelFlags::COMPUTE_SHADERS),
            timestamp_query: features.contains(Features::TIMESTAMP_QUERY),
            float32_filterable: features.contains(Features::FLOAT32_FILTERABLE),
            shader_f16: features.contains(Features::SHADER_F16),
            hdr_target: support.hdr_target,
            msaa_x4: support.msaa_x4,
            ray_query: features.contains(Features::EXPERIMENTAL_RAY_QUERY),
            max_texture_2d: limits.max_texture_dimension_2d,
            max_buffer_size: limits.max_buffer_size,
            max_storage_binding: limits.max_storage_buffer_binding_size,
            max_storage_buffers: limits.max_storage_buffers_per_shader_stage,
            max_workgroup_invocations: limits.max_compute_invocations_per_workgroup,
        }
    }

    /// Storage buffers the path tracer's shader binds at once (BVH nodes, triangles, materials,
    /// accumulation, sky table, emitters, instances, triangle ids): a device must offer this many.
    pub const PATH_TRACER_STORAGE_BUFFERS: u32 = 8;

    /// Whether the GPU path tracer can run (compute, the storage buffers its shader binds and the
    /// 8 x 8 workgroup). When it cannot, `space3d_pathtracer::CpuRender` is the fallback.
    pub fn supports_gpu_path_tracing(&self) -> bool {
        self.compute
            && self.max_storage_buffers >= Self::PATH_TRACER_STORAGE_BUFFERS
            && self.max_workgroup_invocations >= 64
    }

    /// Logs every capability on one `tracing` event per topic.
    pub fn log(&self) {
        tracing::info!(
            name = %self.name, backend = %self.backend, device_type = %self.device_type,
            driver = %self.driver, software = self.is_software,
            "GPU adapter"
        );
        tracing::info!(
            compute = self.compute,
            hdr_target = self.hdr_target,
            msaa_x4 = self.msaa_x4,
            float32_filterable = self.float32_filterable,
            timestamp_query = self.timestamp_query,
            shader_f16 = self.shader_f16,
            ray_query = self.ray_query,
            "GPU features"
        );
        tracing::info!(
            max_texture_2d = self.max_texture_2d,
            max_buffer_mib = self.max_buffer_size >> 20,
            max_storage_binding_mib = self.max_storage_binding >> 20,
            max_storage_buffers = self.max_storage_buffers,
            max_workgroup_invocations = self.max_workgroup_invocations,
            "GPU limits"
        );
        if !self.supports_gpu_path_tracing() {
            tracing::warn!(
                "GPU path tracing unavailable on this adapter; CPU fallback will be used"
            );
        }
        if self.is_software {
            tracing::warn!("software rasterizer in use: expect low performance");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(device_type: DeviceType) -> AdapterInfo {
        let mut info = AdapterInfo::new(device_type, wgpu::Backend::Vulkan);
        info.name = "Test GPU".into();
        info.driver = "drv".into();
        info.driver_info = "1.0".into();
        info
    }

    #[test]
    fn timestamps_are_requested_only_when_both_kinds_exist() {
        let both = Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        assert_eq!(optional_features(both | Features::SHADER_F16), both);
        assert_eq!(
            optional_features(Features::TIMESTAMP_QUERY),
            Features::empty()
        );
        assert_eq!(optional_features(Features::empty()), Features::empty());
    }

    #[test]
    fn software_adapter_is_flagged() {
        let caps = GpuCapabilities::from_parts(
            &info(DeviceType::Cpu),
            Features::empty(),
            &Limits::default(),
            DownlevelFlags::all(),
            FormatSupport::default(),
        );
        assert!(caps.is_software);
        assert_eq!(caps.driver, "drv 1.0");
        assert!(!caps.timestamp_query && !caps.hdr_target);
        assert!(caps.supports_gpu_path_tracing());
    }

    #[test]
    fn no_compute_disables_gpu_path_tracing() {
        let caps = GpuCapabilities::from_parts(
            &info(DeviceType::DiscreteGpu),
            Features::TIMESTAMP_QUERY,
            &Limits::default(),
            DownlevelFlags::empty(),
            FormatSupport {
                hdr_target: true,
                msaa_x4: true,
            },
        );
        assert!(!caps.is_software && caps.timestamp_query && caps.hdr_target);
        assert!(!caps.supports_gpu_path_tracing());
    }

    #[test]
    fn too_few_storage_buffers_disable_gpu_path_tracing() {
        // The shader binds eight: a device that offers seven cannot compile it.
        for (buffers, expected) in [(7, false), (8, true)] {
            let limits = Limits {
                max_storage_buffers_per_shader_stage: buffers,
                ..Limits::default()
            };
            let caps = GpuCapabilities::from_parts(
                &info(DeviceType::IntegratedGpu),
                Features::empty(),
                &limits,
                DownlevelFlags::all(),
                FormatSupport::default(),
            );
            assert_eq!(caps.supports_gpu_path_tracing(), expected, "{buffers}");
        }
    }

    #[test]
    fn detects_any_available_adapter_without_panicking() {
        let instance = wgpu::Instance::default();
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no GPU adapter on this machine; skipping");
            return;
        };
        let caps = GpuCapabilities::detect(&adapter);
        assert!(caps.max_texture_2d >= 2048);
        caps.log();
    }
}
