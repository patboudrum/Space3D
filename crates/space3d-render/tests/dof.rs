//! Headless GPU tests of the depth-of-field blur: off = untouched image, what is out of focus
//! blurs and what is in focus stays sharp, a wider aperture blurs more, and any lens is safe.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{F_STOP_RANGE, FOCAL_RANGE, LensParams};

/// Looking straight down -Z from 7 units: a cube at the focus on the left, a big one far behind
/// on the right (x = 3 at depth 27).
fn camera(lens: &LensParams) -> Camera {
    Camera {
        yaw: 0.0,
        pitch: 0.0,
        fov_y: lens.fov_y(),
        ..Camera::default()
    }
}

fn scene() -> [DrawObject; 2] {
    let near = DrawObject::new(CUBE, DMat4::from_translation(DVec3::new(-1.6, 1.0, 0.0)));
    let far = DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::splat(5.0),
            DQuat::IDENTITY,
            DVec3::new(6.0, 1.0, -20.0),
        ),
    );
    [near, far]
}

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: ViewportRenderer,
}

impl Rig {
    fn new() -> Option<Self> {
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

    fn shoot(&mut self, lens: &LensParams) -> Vec<u8> {
        self.renderer.set_lens(lens);
        self.renderer.render(&camera(lens), &scene());
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

/// A telephoto at full aperture focused on the near cube (7 units away): strong blur behind.
fn telephoto() -> LensParams {
    LensParams {
        focal_mm: 135.0,
        f_stop: 1.4,
        dof: true,
        ..LensParams::default()
    }
}

/// The steepest horizontal brightness step in a window: how crisp an edge is (a blur keeps the
/// total step but spreads it over more pixels). Rows stay above the horizon, clear of the grid.
fn crispness(img: &[u8], xs: std::ops::Range<u32>) -> u32 {
    let l = |x: u32, y: u32| luma(pixel(img, x, y)).cast_signed();
    (0..40)
        .flat_map(|y| xs.clone().map(move |x| (x, y)))
        .map(|(x, y)| (l(x + 1, y) - l(x, y)).unsigned_abs())
        .max()
        .unwrap_or(0)
}

/// Window around the right edge of the near cube (the focus) and the left edge of the far one.
const NEAR_EDGE: std::ops::Range<u32> = 6..32;
const FAR_EDGE: std::ops::Range<u32> = 72..112;

#[test]
fn depth_of_field_off_leaves_the_image_untouched() {
    let Some(mut rig) = Rig::new() else { return };
    let plain = LensParams::default();
    let reference = rig.shoot(&plain);
    // Any aperture and focus, but switched off: the very same image.
    let off = LensParams {
        f_stop: 0.7,
        focus_distance: 3.0,
        auto_focus: false,
        ..plain
    };
    assert_eq!(changed_pixels(&reference, &rig.shoot(&off)), 0);
    // Switched on it does something.
    let on = LensParams {
        dof: true,
        ..telephoto()
    };
    let off_telephoto = LensParams { dof: false, ..on };
    let (blurred, sharp) = (rig.shoot(&on), rig.shoot(&off_telephoto));
    assert!(changed_pixels(&blurred, &sharp) > 100);
}

#[test]
fn what_is_out_of_focus_blurs_and_what_is_in_focus_stays_sharp() {
    let Some(mut rig) = Rig::new() else { return };
    let off = rig.shoot(&LensParams {
        dof: false,
        ..telephoto()
    });
    let on = rig.shoot(&telephoto());
    // The telephoto frames a narrow slice: the near cube is on the left, the far one on the right.
    let (sharp_before, sharp_after) = (crispness(&off, NEAR_EDGE), crispness(&on, NEAR_EDGE));
    let (far_before, far_after) = (crispness(&off, FAR_EDGE), crispness(&on, FAR_EDGE));
    assert!(
        far_after * 10 < far_before * 6,
        "the far cube's edge should soften: {far_before} -> {far_after}"
    );
    assert!(
        sharp_after * 10 > sharp_before * 9,
        "the focused cube's edge should stay crisp: {sharp_before} -> {sharp_after}"
    );
}

#[test]
fn focusing_far_blurs_the_near_cube_instead() {
    let Some(mut rig) = Rig::new() else { return };
    let on_near = rig.shoot(&telephoto());
    let on_far = rig.shoot(&LensParams {
        auto_focus: false,
        focus_distance: 27.0,
        ..telephoto()
    });
    assert!(crispness(&on_far, NEAR_EDGE) < crispness(&on_near, NEAR_EDGE));
    assert!(crispness(&on_far, FAR_EDGE) > crispness(&on_near, FAR_EDGE));
}

#[test]
fn a_wider_aperture_blurs_more() {
    let Some(mut rig) = Rig::new() else { return };
    let mut at = |f_stop| {
        crispness(
            &rig.shoot(&LensParams {
                f_stop,
                ..telephoto()
            }),
            FAR_EDGE,
        )
    };
    let (open, mid, closed) = (at(1.4), at(4.0), at(16.0));
    assert!(open < mid && mid < closed, "{open} {mid} {closed}");
}

#[test]
fn every_lens_is_safe() {
    let Some(mut rig) = Rig::new() else { return };
    for focal_mm in [FOCAL_RANGE.0, FOCAL_RANGE.1] {
        for f_stop in [F_STOP_RANGE.0, F_STOP_RANGE.1] {
            for focus in [1e-3, 1.0, 1e9] {
                let lens = LensParams {
                    focal_mm,
                    f_stop,
                    focus_distance: focus,
                    auto_focus: false,
                    dof: true,
                };
                let img = rig.shoot(&lens);
                assert_eq!(img.len(), (W * H * 4) as usize);
                assert!(
                    img.chunks(4).all(|p| p[3] == 255),
                    "{focal_mm} mm f/{f_stop} focus {focus}"
                );
            }
        }
    }
}
