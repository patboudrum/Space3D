//! Tests of the volume records and screen rectangles.

use super::*;
use glam::{DQuat, Vec4};

fn records(volumes: &[DrawVolume], eye: DVec3) -> Vec<[f32; RECORD_FLOATS]> {
    kept(volumes, eye).iter().map(|v| v.record(eye)).collect()
}

fn at(x: f64, scale: f64) -> DrawVolume {
    DrawVolume {
        params: VolumeParams::default(),
        world: DMat4::from_scale_rotation_translation(
            DVec3::splat(scale),
            glam::DQuat::IDENTITY,
            DVec3::new(x, 0.0, 0.0),
        ),
    }
}

#[test]
fn volumes_are_drawn_far_to_near_and_invalid_ones_dropped() {
    let bad_matrix = DrawVolume {
        world: DMat4::from_scale(DVec3::new(1.0, 0.0, 1.0)),
        ..at(5.0, 1.0)
    };
    let bad_params = DrawVolume {
        params: VolumeParams {
            density: 0.0,
            ..VolumeParams::default()
        },
        ..at(6.0, 1.0)
    };
    let drawn = records(
        &[
            at(1.0, 1.0),
            bad_matrix,
            at(9.0, 1.0),
            bad_params,
            at(4.0, 1.0),
        ],
        DVec3::ZERO,
    );
    assert_eq!(drawn.len(), 3);
    // The matrix's translation is minus the centre seen from the camera: far = first.
    let centres: Vec<f32> = drawn.iter().map(|r| -r[3]).collect();
    assert_eq!(centres, [9.0, 4.0, 1.0]);
    let many = vec![at(1.0, 1.0); MAX_DRAWN + 4];
    assert_eq!(records(&many, DVec3::ZERO).len(), MAX_DRAWN);
    assert!(records(&many, DVec3::splat(f64::NAN)).is_empty());
}

#[test]
fn the_record_maps_a_camera_relative_point_to_the_local_space() {
    let v = at(3.0, 2.0);
    let eye = DVec3::new(0.0, 0.0, 10.0);
    let r = records(&[v], eye)[0];
    // The volume's centre seen from the eye is at (3, 0, -10): local zero.
    let local = |x: [f32; 3]| {
        [0, 4, 8].map(|row| r[row] * x[0] + r[row + 1] * x[1] + r[row + 2] * x[2] + r[row + 3])
    };
    for c in local([3.0, 0.0, -10.0]) {
        assert!(c.abs() < 1e-5);
    }
    // One scale (2 units) further along x is one local unit.
    assert!((local([5.0, 0.0, -10.0])[0] - 1.0).abs() < 1e-5);
    assert_eq!(
        &r[16..20],
        &[0.1, 1.0, 0.0, 1.0],
        "density, sphere, no edge"
    );
}

#[test]
fn the_noise_is_sent_in_cells_per_local_unit() {
    let mut v = at(0.0, 4.0);
    v.params.noise.amount = 0.5;
    v.params.noise.scale = 2.0;
    let r = records(&[v], DVec3::ZERO)[0];
    assert_eq!(r[20], 0.5);
    assert!((r[21] - 2.0).abs() < 1e-6, "size 4 over cells of 2");
    assert_eq!(r[19], v.params.noise.max_factor());
    assert_eq!(
        &r[24..28],
        &[
            v.params.noise.offset()[0] as f32,
            v.params.noise.offset()[1] as f32,
            v.params.noise.offset()[2] as f32,
            0.0
        ]
    );
}

const SIZE: [u32; 2] = [400, 200];

fn cam() -> Camera {
    Camera {
        target: DVec3::new(1.0, 2.0, -3.0),
        distance: 12.0,
        yaw: 0.4,
        pitch: 0.3,
        ..Camera::default()
    }
}

/// Where `world` lands in the target, through the camera's own projection matrix (not the
/// formula of `screen_rect`).
fn project(camera: &Camera, window: Option<&Window>, world: DVec3) -> Option<DVec2> {
    let aspect = window.map_or(SIZE[0] as f32 / SIZE[1] as f32, Window::aspect);
    let tile = window.map_or(glam::Mat4::IDENTITY, |w| w.matrix(SIZE));
    let rel = camera.to_camera_relative(world);
    let clip: Vec4 = tile * camera.view_proj(aspect) * rel.extend(1.0);
    (clip.w > 0.0).then(|| {
        DVec2::new(
            f64::from(clip.x / clip.w + 1.0) * 0.5 * f64::from(SIZE[0]),
            f64::from(1.0 - clip.y / clip.w) * 0.5 * f64::from(SIZE[1]),
        )
    })
}

fn placed(centre: DVec3, scale: DVec3, turn: f64) -> DrawVolume {
    DrawVolume {
        params: VolumeParams::default(),
        world: DMat4::from_scale_rotation_translation(
            scale,
            DQuat::from_euler(glam::EulerRot::XYZ, turn, turn * 0.7, 0.2),
            centre,
        ),
    }
}

fn rect_of(v: &DrawVolume, window: Option<&Window>) -> Option<Rect> {
    v.screen_rect(&cam(), SIZE, window)
}

#[test]
fn the_rect_bounds_every_point_of_the_box_and_hugs_it() {
    let camera = cam();
    let window = Window {
        full: [1200, 600],
        origin: [400, 200],
        jitter: [0.0; 2],
        sample: 0,
    };
    for window in [None, Some(&window)] {
        // Looks at the target: a volume around it is on screen in both cases.
        for (scale, turn) in [(DVec3::splat(1.0), 0.0), (DVec3::new(0.5, 2.0, 1.0), 0.9)] {
            let v = placed(camera.target, scale, turn);
            let Some([x, y, w, h]) = rect_of(&v, window) else {
                panic!("on screen");
            };
            let mut lo = DVec2::splat(f64::INFINITY);
            let mut hi = DVec2::splat(f64::NEG_INFINITY);
            for corner in 0..8u32 {
                let bit = |b: u32| if corner >> b & 1 == 1 { 1.0 } else { -1.0 };
                let world = v.world.transform_point3(DVec3::new(bit(0), bit(1), bit(2)));
                let at = project(&camera, window, world).expect("in front");
                lo = lo.min(at);
                hi = hi.max(at);
            }
            let (x0, y0) = (f64::from(x), f64::from(y));
            let (x1, y1) = (x0 + f64::from(w), y0 + f64::from(h));
            let clipped = |v: f64, max: u32| v.clamp(0.0, f64::from(max));
            // Contains the hull (within a hair), and is no more than margin + rounding wider.
            assert!(x0 <= clipped(lo.x, SIZE[0]) + 1e-3 && x1 >= clipped(hi.x, SIZE[0]) - 1e-3);
            assert!(y0 <= clipped(lo.y, SIZE[1]) + 1e-3 && y1 >= clipped(hi.y, SIZE[1]) - 1e-3);
            let slack = RECT_MARGIN + 1.5;
            assert!(clipped(lo.x, SIZE[0]) - x0 <= slack && x1 - clipped(hi.x, SIZE[0]) <= slack);
            assert!(clipped(lo.y, SIZE[1]) - y0 <= slack && y1 - clipped(hi.y, SIZE[1]) <= slack);
        }
    }
}

#[test]
fn a_small_volume_gets_a_small_rect() {
    let v = placed(cam().target, DVec3::splat(0.5), 0.3);
    let [_, _, w, h] = rect_of(&v, None).expect("on screen");
    assert!(w < SIZE[0] / 4 && h < SIZE[1] / 2, "{w}x{h}");
}

#[test]
fn a_volume_behind_or_off_screen_is_not_drawn_and_one_around_the_eye_fills_the_target() {
    let camera = cam();
    let (_, _, forward) = camera.basis_f64();
    let behind = placed(camera.eye() - forward * 6.0, DVec3::splat(1.0), 0.0);
    assert_eq!(rect_of(&behind, None), None);
    let (right, _, _) = camera.basis_f64();
    let aside = placed(camera.target + right * 400.0, DVec3::splat(1.0), 0.0);
    assert_eq!(rect_of(&aside, None), None);
    let around = placed(camera.eye(), DVec3::splat(3.0), 0.0);
    assert_eq!(rect_of(&around, None), Some([0, 0, SIZE[0], SIZE[1]]));
    // Straddling the camera's plane: the projection is unbounded, so the target is the bound.
    let across = placed(camera.eye() + forward * 2.0, DVec3::splat(3.0), 0.0);
    assert_eq!(rect_of(&across, None), Some([0, 0, SIZE[0], SIZE[1]]));
}

#[test]
fn prepare_drops_what_cannot_show_and_keeps_records_and_rects_paired() {
    let camera = cam();
    let (_, _, forward) = camera.basis_f64();
    let near = placed(camera.target, DVec3::splat(1.0), 0.0);
    let far = placed(camera.target + forward * 5.0, DVec3::splat(1.0), 0.0);
    let behind = placed(camera.eye() - forward * 6.0, DVec3::splat(1.0), 0.0);
    let drawn = prepare(&[near, behind, far], &camera, SIZE, None);
    assert_eq!(drawn.records.len(), 2);
    assert_eq!(drawn.rects.len(), 2);
    // Far first; the nearer one is bigger on screen.
    assert!(drawn.rects[1][2] > drawn.rects[0][2]);
}
