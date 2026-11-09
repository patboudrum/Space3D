//! Headless GPU test: renders the viewport offscreen and inspects pixels.
//! Prefers a software adapter (`llvmpipe`), skips when the machine has no adapter at all.

use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_render::{Camera, DrawObject, ViewportRenderer};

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

const CUBE: u64 = 1;

/// A renderer with a cube mesh uploaded under [`CUBE`].
fn renderer_with_cube(device: &wgpu::Device, queue: &wgpu::Queue) -> ViewportRenderer {
    let mut renderer = ViewportRenderer::new(device, queue);
    renderer.resize([W, H]);
    renderer.upload_mesh(CUBE, &primitives::cube(2.0).unwrap().flat_mesh());
    renderer
}

fn cube_at(y: f64, selected: bool, face: Option<u32>) -> DrawObject {
    DrawObject {
        mesh: CUBE,
        world: DMat4::from_translation(DVec3::new(0.0, y, 0.0)),
        selected,
        face,
    }
}

fn luma(p: [u8; 4]) -> u32 {
    u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])
}

/// Number of pixels that differ between two renders.
fn changed_pixels(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

fn is_orange(p: [u8; 4]) -> bool {
    // Linear (1.0, 0.62, 0.18) shows as about (255, 207, 118) in the sRGB target; the red X axis
    // has g close to b, which the last test excludes.
    p[0] > 200 && p[1] > 110 && p[2] < 140 && p[1] > p[2].saturating_add(30)
}

fn count_orange(img: &[u8]) -> usize {
    (0..W * H)
        .filter(|&i| is_orange(pixel(img, i % W, i / W)))
        .count()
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
    renderer.upload_mesh(CUBE, &primitives::cube(2.0).unwrap().flat_mesh());
    assert!(renderer.has_mesh(CUBE));
    renderer.render(&Camera::default(), &[cube_at(1.0, false, None)]);
    let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));

    // The cube sits at the centre of the default view and is clearly lit.
    let centre = pixel(&img, W / 2, H / 2);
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
    let mut renderer = renderer_with_cube(&device, &queue);
    for (target_x, distance) in [(1.0e9, 5.0), (0.0, 1e-3), (0.0, 1e11)] {
        let camera = Camera {
            target: glam::DVec3::new(target_x, 0.0, target_x),
            distance,
            ..Camera::default()
        };
        renderer.render(&camera, &[cube_at(0.0, true, Some(0))]);
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
}

/// Renders `objects` from the default camera and reads the image back.
fn shot(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut ViewportRenderer,
    objects: &[DrawObject],
) -> Vec<u8> {
    renderer.render(&Camera::default(), objects);
    read_rgba(device, queue, renderer.color_texture().expect("target"))
}

#[test]
fn objects_appear_move_away_and_unknown_meshes_are_skipped() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let empty = shot(&device, &queue, &mut renderer, &[]);
    let with_cube = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    assert!(
        changed_pixels(&empty, &with_cube) > 800,
        "the cube should cover a large part of the view"
    );

    // Same cube 300 units to the side (far outside the view), plus an object whose mesh was
    // never uploaded: nothing changes compared to the empty scene.
    let ghost = DrawObject {
        mesh: 99,
        ..cube_at(1.0, true, None)
    };
    let far = DrawObject {
        world: DMat4::from_translation(DVec3::new(300.0, 1.0, 0.0)),
        ..cube_at(1.0, false, None)
    };
    let img = shot(&device, &queue, &mut renderer, &[ghost, far]);
    assert_eq!(changed_pixels(&empty, &img), 0);
}

#[test]
fn selection_draws_an_outline_and_a_highlighted_face() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let read = |renderer: &ViewportRenderer| {
        read_rgba(&device, &queue, renderer.color_texture().expect("target"))
    };
    renderer.render(&Camera::default(), &[cube_at(1.0, false, None)]);
    assert_eq!(count_orange(&read(&renderer)), 0, "nothing selected");

    renderer.render(&Camera::default(), &[cube_at(1.0, true, None)]);
    let outlined = count_orange(&read(&renderer));
    assert!(outlined > 40, "selection outline missing ({outlined} px)");

    // Highlighting a face adds a large orange area on top of the outline.
    renderer.render(&Camera::default(), &[cube_at(1.0, true, Some(2))]);
    let highlighted = count_orange(&read(&renderer));
    assert!(
        highlighted > outlined + 100,
        "face highlight missing ({highlighted} vs {outlined})"
    );
}

#[test]
fn many_objects_grow_the_per_object_buffer() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let objects: Vec<DrawObject> = (0..100)
        .map(|i| DrawObject {
            world: DMat4::from_translation(DVec3::new(f64::from(i) * 3.0 - 150.0, 1.0, -20.0)),
            ..cube_at(1.0, i % 2 == 0, None)
        })
        .collect();
    renderer.render(&Camera::default(), &objects);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
}

#[test]
fn open_surfaces_get_an_outline_too() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.upload_mesh(7, &primitives::plane(4.0, 4.0, 2, 2).unwrap().flat_mesh());
    let plane = DrawObject {
        mesh: 7,
        world: DMat4::IDENTITY,
        selected: true,
        face: None,
    };
    renderer.render(&Camera::default(), &[plane]);
    let img = read_rgba(&device, &queue, renderer.color_texture().expect("target"));
    assert!(count_orange(&img) > 40, "plane outline missing");
}

#[test]
fn edited_meshes_render_and_unused_meshes_are_freed() {
    use space3d_mesh::{RegionMode, extrude_faces};

    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let cube = primitives::cube(2.0).unwrap();
    let top = cube
        .faces()
        .find(|&f| cube.face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap();
    let tall = extrude_faces(&cube, &[top], 2.0, RegionMode::Region).unwrap();
    const TALL: u64 = 1_001;
    renderer.upload_mesh(TALL, &tall.mesh.flat_mesh());

    let empty = shot(&device, &queue, &mut renderer, &[]);
    let plain = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    let edited = DrawObject {
        mesh: TALL,
        ..cube_at(1.0, false, None)
    };
    let stretched = shot(&device, &queue, &mut renderer, &[edited]);
    assert!(
        changed_pixels(&empty, &stretched) > changed_pixels(&empty, &plain) + 200,
        "the extruded block must cover clearly more of the view than the cube"
    );

    renderer.retain_meshes(|key| key == TALL);
    assert!(renderer.has_mesh(TALL));
    assert!(!renderer.has_mesh(CUBE), "unused buffers are released");
    let after = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    assert_eq!(
        changed_pixels(&empty, &after),
        0,
        "a freed mesh is skipped, not a crash"
    );
}
