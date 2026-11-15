//! Helpers shared by the headless GPU tests: adapter selection (software `llvmpipe` first) and
//! scene builders.
#![allow(dead_code)]

pub mod air;
pub mod planet_glow;

use std::sync::Arc;

use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::{FlatMesh, primitives};
use space3d_pathtracer::{PathTracer, PtCamera, PtLight, PtMaterial, PtScene, RenderOptions};
use space3d_spacekit::{LightKind, LightParams};

/// One Vulkan instance for the whole test binary, never dropped (see the renderer's tests).
static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();

pub fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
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
            return pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .ok();
        }
    }
    None
}

pub fn flat(mesh: Result<space3d_mesh::HalfEdgeMesh, space3d_mesh::MeshError>) -> Arc<FlatMesh> {
    Arc::new(mesh.expect("primitive").flat_mesh())
}

pub fn plane(size: f64) -> Arc<FlatMesh> {
    flat(primitives::plane(size, size, 1, 1))
}

pub fn sphere(radius: f64) -> Arc<FlatMesh> {
    flat(primitives::uv_sphere(radius, 48, 24))
}

/// A matte-white, mirror-free material of the given base colour.
pub fn matte(base: [f32; 3]) -> PtMaterial {
    PtMaterial {
        base_color: base,
        metallic: 0.0,
        roughness: 1.0,
        specular: 0.0,
        emission: [0.0; 3],
        ..PtMaterial::DEFAULT
    }
}

/// A light at `at` shining along `dir`.
pub fn light(
    kind: LightKind,
    at: DVec3,
    dir: DVec3,
    set: impl FnOnce(&mut LightParams),
) -> PtLight {
    let mut light = LightParams::new(kind);
    light.color = [1.0; 3];
    set(&mut light);
    let world = DMat4::from_rotation_translation(
        DQuat::from_rotation_arc(DVec3::NEG_Z, dir.normalize()),
        at,
    );
    PtLight { light, world }
}

/// Looks straight down at the origin from `height`.
pub fn top_camera(height: f64, fov_deg: f64) -> PtCamera {
    PtCamera::look_at(
        DVec3::new(0.0, height, 0.0),
        DVec3::ZERO,
        DVec3::NEG_Z,
        fov_deg.to_radians(),
    )
}

pub fn options(w: u32, h: u32, samples: u32) -> RenderOptions {
    RenderOptions {
        size: [w, h],
        samples,
        ..RenderOptions::default()
    }
}

/// Renders `scene` to the end and returns the linear image.
pub fn render(
    gpu: &(wgpu::Device, wgpu::Queue),
    scene: &PtScene,
    camera: &PtCamera,
    options: &RenderOptions,
) -> Vec<[f32; 4]> {
    let tracer = PathTracer::new(&gpu.0, &gpu.1);
    let mut job = tracer.begin(scene, camera, options).expect("begin");
    job.finish();
    job.read_linear().expect("read")
}

/// Mean of the pixels in the box `x0..x1` x `y0..y1`, per channel.
pub fn mean(image: &[[f32; 4]], width: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> [f32; 3] {
    let mut sum = [0.0f64; 3];
    let mut n = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = image[(y * width + x) as usize];
            (0..3).for_each(|k| sum[k] += f64::from(p[k]));
            n += 1.0;
        }
    }
    sum.map(|s| (s / n) as f32)
}

/// Writes the image as `$SPACE3D_PT_DUMP/<name>.png` (sRGB, clipped) when that variable is set.
pub fn dump(name: &str, image: &[[f32; 4]], width: u32) {
    let Some(dir) = std::env::var_os("SPACE3D_PT_DUMP") else {
        return;
    };
    let height = image.len() as u32 / width;
    let enc = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0 + 0.5) as u8
    };
    let data: Vec<u8> = image
        .iter()
        .flat_map(|p| [enc(p[0]), enc(p[1]), enc(p[2]), 255])
        .collect();
    let path = std::path::Path::new(&dir).join(format!("{name}.png"));
    let file = std::fs::File::create(path).expect("dump file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .expect("header")
        .write_image_data(&data)
        .expect("data");
}
