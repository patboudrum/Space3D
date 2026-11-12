//! Helpers shared by the headless GPU tests: adapter selection, read-back, scene builders.
//! Prefers a software adapter (`llvmpipe`), skips when the machine has no adapter at all.
#![allow(dead_code)]

use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_render::{Camera, DrawObject, ViewportRenderer};

pub const W: u32 = 128;
pub const H: u32 = 96;

/// One Vulkan instance for the whole test binary, never dropped: tests run in parallel threads,
/// and the Vulkan loader crashes (SIGSEGV in `libvulkan`) when one thread tears an instance down
/// (unloading the driver) while another is using it.
static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();

pub fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    // Primary backends only: the GL/EGL backend crashes (`BadAccess`) when tests share it.
    let instance = INSTANCE.get_or_init(|| {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::PRIMARY;
        wgpu::Instance::new(descriptor)
    });
    for fallback in [true, false] {
        let options = wgpu::RequestAdapterOptions {
            force_fallback_adapter: fallback,
            ..Default::default()
        };
        if let Ok(adapter) = pollster::block_on(instance.request_adapter(&options)) {
            eprintln!("adapter: {}", adapter.get_info().name);
            return pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .ok();
        }
    }
    None
}

pub fn read_rgba(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(W * H * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(W * 4), // 512, a multiple of 256
                rows_per_image: Some(H),
            },
        },
        wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    buffer.get_mapped_range(..).expect("range").to_vec()
}

pub fn pixel(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

pub const CUBE: u64 = 1;

/// A renderer with a cube mesh uploaded under [`CUBE`].
pub fn renderer_with_cube(device: &wgpu::Device, queue: &wgpu::Queue) -> ViewportRenderer {
    let mut renderer = ViewportRenderer::new(device, queue);
    renderer.resize([W, H]);
    renderer.upload_mesh(CUBE, &primitives::cube(2.0).unwrap().flat_mesh());
    renderer
}

pub fn cube_at(y: f64, selected: bool, face: Option<u32>) -> DrawObject {
    DrawObject {
        selected,
        face,
        ..DrawObject::new(CUBE, DMat4::from_translation(DVec3::new(0.0, y, 0.0)))
    }
}

pub fn luma(p: [u8; 4]) -> u32 {
    u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
}

/// Number of pixels that differ between two renders.
pub fn changed_pixels(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

pub fn is_orange(p: [u8; 4]) -> bool {
    // Linear (1.0, 0.62, 0.18) shows as about (255, 207, 118) in the sRGB target; the red X axis
    // has g close to b, which the last test excludes.
    p[0] > 200 && p[1] > 110 && p[2] < 140 && p[1] > p[2].saturating_add(30)
}

pub fn count_orange(img: &[u8]) -> usize {
    (0..W * H)
        .filter(|&i| is_orange(pixel(img, i % W, i / W)))
        .count()
}

/// Renders `objects` from the default camera and reads the image back.
pub fn shot(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut ViewportRenderer,
    objects: &[DrawObject],
) -> Vec<u8> {
    renderer.render(&Camera::default(), objects);
    read_rgba(device, queue, renderer.color_texture().expect("target"))
}
