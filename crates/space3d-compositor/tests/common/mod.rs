//! Shared by the GPU tests: a compositor on the software Vulkan (`llvmpipe`) first.

use space3d_compositor::Compositor;

static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();

pub fn compositor() -> Option<Compositor> {
    let instance = INSTANCE.get_or_init(|| {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::PRIMARY;
        wgpu::Instance::new(descriptor)
    });
    let order: &[bool] = if std::env::var_os("SPACE3D_TEST_GPU").is_some() {
        &[false, true]
    } else {
        &[true, false]
    };
    for &fallback in order {
        let options = wgpu::RequestAdapterOptions {
            force_fallback_adapter: fallback,
            ..Default::default()
        };
        if let Ok(adapter) = pollster::block_on(instance.request_adapter(&options)) {
            eprintln!("adapter: {}", adapter.get_info().name);
            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                    .ok()?;
            return Some(Compositor::new(&device, &queue));
        }
    }
    None
}
