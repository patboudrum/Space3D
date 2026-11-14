//! What the post-processing tests (bloom, TAA) share: a renderer with a white-hot cube.
#![allow(dead_code)]

use super::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject, MaterialParams, ViewportRenderer};
use space3d_spacekit::PostParams;

pub fn bloom(intensity: f32, radius: f32) -> PostParams {
    PostParams {
        bloom: true,
        bloom_intensity: intensity,
        bloom_radius: radius,
        ..PostParams::default()
    }
}

pub fn taa() -> PostParams {
    PostParams {
        taa: true,
        ..PostParams::default()
    }
}

pub struct Rig {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub renderer: ViewportRenderer,
}

impl Rig {
    pub fn new() -> Option<Self> {
        let Some((device, queue)) = device() else {
            eprintln!("no GPU adapter available; skipping");
            return None;
        };
        let renderer = renderer_with_cube(&device, &queue);
        Some(Self {
            device,
            queue,
            renderer,
        })
    }

    /// `frames` renders in a row of the same scene; the last image.
    pub fn shoot(
        &mut self,
        post: &PostParams,
        frames: u32,
        camera: &Camera,
        objects: &[DrawObject],
    ) -> Vec<u8> {
        self.renderer.set_post(post);
        for _ in 0..frames {
            self.renderer.render(camera, objects);
        }
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

/// A white-hot cube of side 1 floating in the empty world (above the grid, nothing else).
pub fn lamp() -> Vec<DrawObject> {
    let mut object = DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::splat(0.5),
            DQuat::from_rotation_y(0.4),
            DVec3::new(0.0, 1.0, 0.0),
        ),
    );
    object.material = 1;
    vec![object]
}

pub fn set_lamp(rig: &mut Rig, strength: f32) {
    rig.renderer.set_materials(&[MaterialParams {
        base_color: [0.0; 3],
        emission: [1.0, 1.0, 1.0],
        emission_strength: strength,
        ..MaterialParams::DEFAULT
    }]);
}

pub fn cam() -> Camera {
    Camera {
        target: DVec3::new(0.0, 1.0, 0.0),
        distance: 8.0,
        pitch: 0.1,
        ..Camera::default()
    }
}

pub fn total(img: &[u8]) -> u64 {
    img.chunks(4)
        .map(|p| u64::from(luma([p[0], p[1], p[2], 0])))
        .sum()
}

/// Largest per-channel difference between two images.
pub fn max_diff(a: &[u8], b: &[u8]) -> u8 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

pub fn mean_diff(a: &[u8], b: &[u8]) -> f64 {
    let sum: u64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    sum as f64 / a.len() as f64
}
