//! Headless GPU test: renders the viewport offscreen and inspects pixels.
//! Prefers a software adapter (`llvmpipe`), skips when the machine has no adapter at all.

use space3d_render::{Camera, ViewportRenderer};

const W: u32 = 128;
const H: u32 = 96;

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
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

fn read_rgba(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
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

fn pixel(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

#[test]
fn renders_lit_cube_and_grid_axes() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = ViewportRenderer::new(&device, &queue);
    assert!(renderer.resize([W, H]), "first resize allocates");
    assert!(!renderer.resize([W, H]), "same size is a no-op");
    renderer.render(&Camera::default());
    let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));

    // The cube sits at the centre of the default view and is clearly lit.
    let centre = pixel(&img, W / 2, H / 2);
    let luma = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(luma(centre) > 150, "cube not lit: {centre:?}");
    assert_eq!(centre[3], 255);

    // Far corner is (almost) background: much darker than the cube.
    let corner = pixel(&img, 1, 1);
    assert!(
        luma(corner) < luma(centre) / 2,
        "corner {corner:?} vs centre {centre:?}"
    );

    // The X axis is drawn in red somewhere on the ground plane.
    let has_red = (0..W * H).any(|i| {
        let p = pixel(&img, i % W, i / W);
        p[0] > p[1].saturating_add(40) && p[0] > p[2].saturating_add(40)
    });
    assert!(has_red, "no red X-axis pixels found");
}

#[test]
fn survives_extreme_camera_positions() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = ViewportRenderer::new(&device, &queue);
    renderer.resize([W, H]);
    for (target_x, distance) in [(1.0e9, 5.0), (0.0, 1e-3), (0.0, 1e11)] {
        let camera = Camera {
            target: glam::DVec3::new(target_x, 0.0, target_x),
            distance,
            ..Camera::default()
        };
        renderer.render(&camera);
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
}
