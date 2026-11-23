//! Helpers shared by the headless GPU tests: adapter selection, read-back, scene builders.
//! Prefers a software adapter (`llvmpipe`), skips when the machine has no adapter at all.
#![allow(dead_code)]

pub mod city_scene;
pub mod post_rig;

use glam::{DMat4, DVec3};
use glam::{Quat, Vec3};
use space3d_mesh::primitives;
use space3d_render::{Camera, DrawObject, Instance, InstanceBatch, LodLevel, ViewportRenderer};
use space3d_spacekit::WorldParams;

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
    // `SPACE3D_TEST_GPU=hardware` prefers the real GPU (frame-time measurements).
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
            // GPU timestamps when the adapter has both kinds, as the application asks for.
            let stamps =
                wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
            let descriptor = wgpu::DeviceDescriptor {
                required_features: if adapter.features().contains(stamps) {
                    stamps
                } else {
                    wgpu::Features::empty()
                },
                ..Default::default()
            };
            return pollster::block_on(adapter.request_device(&descriptor)).ok();
        }
    }
    None
}

pub fn read_rgba(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
    read_rgba_sized(device, queue, texture, W, H)
}

/// Like [`read_rgba`] for a `w` x `h` target (`w * 4` must be a multiple of 256).
pub fn read_rgba_sized(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    w: u32,
    h: u32,
) -> Vec<u8> {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(w * h * 4),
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
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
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

/// A world with no stars and no nebula: a plain dark background and the classic light, so tests
/// that count coloured pixels do not see the sky.
pub fn empty_world() -> WorldParams {
    WorldParams {
        star_density: 0.0,
        nebula_amount: 0.0,
        ..WorldParams::default()
    }
}

/// A renderer with a cube mesh uploaded under [`CUBE`], in an [`empty_world`].
pub fn renderer_with_cube(device: &wgpu::Device, queue: &wgpu::Queue) -> ViewportRenderer {
    let mut renderer = ViewportRenderer::new(device, queue);
    renderer.set_world(&empty_world());
    renderer.resize([W, H]);
    renderer.upload_mesh(CUBE, &primitives::cube(2.0).unwrap().flat_mesh());
    renderer
}

pub fn cube_at(y: f64, selected: bool, face: Option<u32>) -> DrawObject {
    DrawObject {
        selected,
        faces: face.into_iter().collect(),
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

pub fn level(mesh: u64, min_pixels: f32) -> LodLevel {
    LodLevel {
        mesh,
        material: 0,
        face_materials: None,
        min_pixels,
    }
}

pub fn batch(levels: Vec<LodLevel>, instances: Vec<Instance>) -> InstanceBatch {
    InstanceBatch {
        levels,
        box_pixels: 1.5,
        instances: instances.into(),
        id: 0,
    }
}

pub fn instance(position: DVec3, rotation: Quat, scale: Vec3) -> Instance {
    Instance {
        position,
        rotation,
        scale,
    }
}
