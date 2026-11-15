//! Headless GPU test of the scissor rectangle of the volumes of haze: a dense, bright box on the
//! dark background fills the screen outline of its eight corners (the rectangle clips nothing),
//! whatever its place, and a volume behind the camera draws nothing.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3, EulerRot, Vec4};
use space3d_render::{Camera, DrawVolume, ViewportRenderer};
use space3d_spacekit::{VolumeParams, VolumeShape};

fn camera() -> Camera {
    Camera {
        target: DVec3::new(0.0, 2.0, 0.0),
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    }
}

/// A dense, bright box.
fn slab(centre: DVec3, scale: DVec3, turn: f64) -> DrawVolume {
    DrawVolume {
        params: VolumeParams {
            density: 40.0,
            shape: VolumeShape::Box,
            ..VolumeParams::default()
        },
        world: DMat4::from_scale_rotation_translation(
            scale,
            DQuat::from_euler(EulerRot::XYZ, turn, turn * 0.7, 0.2),
            centre,
        ),
    }
}

fn shoot(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut ViewportRenderer,
    volumes: &[DrawVolume],
) -> Vec<u8> {
    renderer.set_volumes(volumes);
    renderer.render(&camera(), &[]);
    read_rgba(device, queue, renderer.color_texture().unwrap())
}

/// Where the eight corners of the box land (pixels, `f64`), or `None` if one is behind the eye.
fn hull(v: &DrawVolume) -> Option<([f64; 2], [f64; 2])> {
    let cam = camera();
    let vp = cam.view_proj(W as f32 / H as f32);
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for corner in 0..8u32 {
        let bit = |b: u32| if corner >> b & 1 == 1 { 1.0 } else { -1.0 };
        let world = v.world.transform_point3(DVec3::new(bit(0), bit(1), bit(2)));
        let clip: Vec4 = vp * cam.to_camera_relative(world).extend(1.0);
        if clip.w <= 0.0 {
            return None;
        }
        let x = f64::from(clip.x / clip.w + 1.0) * 0.5 * f64::from(W);
        let y = f64::from(1.0 - clip.y / clip.w) * 0.5 * f64::from(H);
        lo = [lo[0].min(x), lo[1].min(y)];
        hi = [hi[0].max(x), hi[1].max(y)];
    }
    Some((lo, hi))
}

/// Bounding box `(min, max)` of the pixels that differ visibly from `clear`.
fn lit_bounds(clear: &[u8], img: &[u8]) -> Option<([u32; 2], [u32; 2])> {
    let mut lo = [u32::MAX; 2];
    let mut hi = [0u32; 2];
    let mut any = false;
    for y in 0..H {
        for x in 0..W {
            if luma(pixel(img, x, y)).abs_diff(luma(pixel(clear, x, y))) > 12 {
                any = true;
                lo = [lo[0].min(x), lo[1].min(y)];
                hi = [hi[0].max(x), hi[1].max(y)];
            }
        }
    }
    any.then_some((lo, hi))
}

#[test]
fn the_rectangle_clips_nothing_of_the_box() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let clear = shoot(&device, &queue, &mut renderer, &[]);
    let cases = [
        (DVec3::new(0.0, 2.0, 0.0), DVec3::new(1.2, 0.7, 0.9), 0.4),
        (DVec3::new(2.2, 2.9, -1.0), DVec3::new(0.8, 0.5, 0.6), 0.9),
        (DVec3::new(-2.5, 1.2, 1.5), DVec3::new(0.6, 1.0, 0.5), 2.1),
    ];
    for (centre, scale, turn) in cases {
        let volume = slab(centre, scale, turn);
        let (lo, hi) = hull(&volume).expect("in front of the eye");
        // What is off the image is not drawn anywhere.
        let size = [f64::from(W), f64::from(H)];
        let lo = [lo[0].clamp(0.0, size[0]), lo[1].clamp(0.0, size[1])];
        let hi = [hi[0].clamp(0.0, size[0]), hi[1].clamp(0.0, size[1])];
        let img = shoot(&device, &queue, &mut renderer, &[volume]);
        let (found_lo, found_hi) = lit_bounds(&clear, &img).expect("the box shows");
        for axis in 0..2 {
            // A corner is a thin wedge: its last pixels are faint, hence the slack inward; a
            // rectangle that clipped the box would be short by more, and nothing may fall outside.
            let (near, far) = (f64::from(found_lo[axis]), f64::from(found_hi[axis]) + 1.0);
            assert!(
                near >= lo[axis].floor() - 1.0,
                "{centre}: starts {near} < {}",
                lo[axis]
            );
            assert!(
                far <= hi[axis].ceil() + 1.0,
                "{centre}: ends {far} > {}",
                hi[axis]
            );
            assert!(
                near <= lo[axis] + 3.0,
                "{centre}: clipped at the start: {near} vs {}",
                lo[axis]
            );
            assert!(
                far >= hi[axis] - 3.0,
                "{centre}: clipped at the end: {far} vs {}",
                hi[axis]
            );
        }
    }
}

#[test]
fn a_volume_behind_the_camera_draws_nothing_and_one_around_it_fills_the_screen() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let clear = shoot(&device, &queue, &mut renderer, &[]);
    let eye = camera().eye();
    let behind = slab(eye + DVec3::new(0.0, 0.0, 6.0), DVec3::splat(1.0), 0.0);
    assert_eq!(
        changed_pixels(&clear, &shoot(&device, &queue, &mut renderer, &[behind])),
        0
    );
    let around = slab(eye, DVec3::splat(2.0), 0.0);
    let img = shoot(&device, &queue, &mut renderer, &[around]);
    let (lo, hi) = lit_bounds(&clear, &img).expect("the haze fills the view");
    assert_eq!((lo, hi), ([0, 0], [W - 1, H - 1]));
}
