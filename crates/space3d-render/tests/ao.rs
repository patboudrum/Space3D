//! Headless GPU tests of the ambient occlusion (P6.2): a cube standing on a slab darkens the
//! slab at its foot, nothing else moves, and with the occlusion off the image is untouched.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::AoParams;

/// A slab whose top face is `y = 0`, and a cube of side 1 standing on it.
fn scene() -> Vec<DrawObject> {
    let at = |scale: DVec3, y: f64| {
        DrawObject::new(
            CUBE,
            DMat4::from_scale_rotation_translation(scale, DQuat::IDENTITY, DVec3::new(0.0, y, 0.0)),
        )
    };
    vec![
        at(DVec3::new(40.0, 0.1, 40.0), -0.1),
        at(DVec3::splat(0.5), 0.5),
    ]
}

/// Looking down at the cube from the side, so the foot of its four faces shows on the slab.
fn camera() -> Camera {
    Camera {
        target: DVec3::new(0.0, 0.3, 0.0),
        distance: 3.0,
        yaw: 0.6,
        pitch: 0.9,
        ..Camera::default()
    }
}

fn on(radius: f32) -> AoParams {
    AoParams {
        enabled: true,
        radius,
        ..AoParams::default()
    }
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

    fn shoot(&mut self, ao: &AoParams, objects: &[DrawObject], camera: &Camera) -> Vec<u8> {
        self.renderer.set_ao(ao);
        self.renderer.render(camera, objects);
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

fn total(img: &[u8]) -> u64 {
    img.as_chunks::<4>()
        .0
        .iter()
        .map(|p| u64::from(luma([p[0], p[1], p[2], p[3]])))
        .sum()
}

/// The strongest darkening: the lowest ratio `with / without` over the pixels that were lit.
fn darkest(without: &[u8], with: &[u8]) -> f64 {
    without
        .as_chunks::<4>()
        .0
        .iter()
        .zip(with.as_chunks::<4>().0)
        .map(|(p, s)| (luma([p[0], p[1], p[2], 0]), luma([s[0], s[1], s[2], 0])))
        .filter(|(a, _)| *a > 30)
        .map(|(a, b)| f64::from(b) / f64::from(a))
        .fold(1.0, f64::min)
}

/// Pixels that lost more than `levels` of luminance.
fn darkened(without: &[u8], with: &[u8], levels: u32) -> usize {
    without
        .as_chunks::<4>()
        .0
        .iter()
        .zip(with.as_chunks::<4>().0)
        .filter(|(p, s)| luma([p[0], p[1], p[2], 0]) > luma([s[0], s[1], s[2], 0]) + levels)
        .count()
}

#[test]
fn with_the_occlusion_off_the_image_is_untouched() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let plain = rig.shoot(&AoParams::default(), &scene(), &camera);
    // Enabled then disabled again: same image as one that never heard of it.
    rig.shoot(&on(0.0), &scene(), &camera);
    let off = rig.shoot(&AoParams::default(), &scene(), &camera);
    assert_eq!(changed_pixels(&plain, &off), 0);
}

#[test]
fn the_foot_of_the_cube_is_darkened_and_nothing_gets_brighter() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let plain = rig.shoot(&AoParams::default(), &scene(), &camera);
    let shaded = rig.shoot(&on(0.0), &scene(), &camera);
    assert!(total(&shaded) < total(&plain));
    let worst = darkest(&plain, &shaded);
    assert!(worst < 0.8, "foot of the cube: {worst}");
    assert!(darkened(&plain, &shaded, 6) > 100, "a band, not a line");
    for (p, s) in plain
        .as_chunks::<4>()
        .0
        .iter()
        .zip(shaded.as_chunks::<4>().0)
    {
        for c in 0..3 {
            assert!(s[c] <= p[c], "brighter: {p:?} -> {s:?}");
        }
        assert_eq!(s[3], 255);
    }
    // Slab pixels in the far corners are left alone (within a level of rounding).
    for (x, y) in [(6, 90), (120, 90), (6, 6), (120, 6)] {
        let (a, b) = (pixel(&plain, x, y), pixel(&shaded, x, y));
        assert!(
            a[..3].iter().zip(&b).all(|(p, s)| p.abs_diff(*s) <= 2),
            "{a:?} -> {b:?}"
        );
    }
}

#[test]
fn a_flat_floor_alone_is_not_darkened() {
    let Some(mut rig) = Rig::new() else { return };
    // Seen from straight above the slab fills the view: only a plane, nothing to hide the sky.
    let camera = Camera {
        pitch: 1.5,
        ..camera()
    };
    let floor = &scene()[..1];
    let plain = rig.shoot(&AoParams::default(), floor, &camera);
    let shaded = rig.shoot(&on(0.0), floor, &camera);
    let strongest = plain
        .as_chunks::<4>()
        .0
        .iter()
        .zip(shaded.as_chunks::<4>().0)
        .map(|(p, s)| luma([p[0], p[1], p[2], 0]).abs_diff(luma([s[0], s[1], s[2], 0])))
        .max()
        .unwrap();
    assert!(strongest <= 6, "a flat slab changed by {strongest} levels");
}

#[test]
fn the_sky_is_never_darkened() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = Camera {
        pitch: -0.2,
        distance: 6.0,
        ..camera()
    };
    let plain = rig.shoot(&AoParams::default(), &scene(), &camera);
    let shaded = rig.shoot(&on(0.0), &scene(), &camera);
    // The top row looks past the slab at the sky.
    assert!((0..W).all(|x| pixel(&plain, x, 0) == pixel(&shaded, x, 0)));
}

#[test]
fn intensity_and_radius_darken_more() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let totals = |rig: &mut Rig, params: Vec<AoParams>| -> Vec<u64> {
        params
            .iter()
            .map(|p| total(&rig.shoot(p, &scene(), &camera)))
            .collect()
    };
    let by_intensity = totals(
        &mut rig,
        [0.0, 1.0, 2.0]
            .map(|intensity| AoParams {
                intensity,
                ..on(0.0)
            })
            .to_vec(),
    );
    assert!(
        by_intensity[0] > by_intensity[1] && by_intensity[1] > by_intensity[2],
        "{by_intensity:?}"
    );
    let by_radius = totals(&mut rig, [0.05, 0.3, 1.5].map(on).to_vec());
    assert!(
        by_radius[0] > by_radius[1] && by_radius[1] > by_radius[2],
        "{by_radius:?}"
    );
    // Intensity 0 is the plain image (to a level of rounding).
    let plain = rig.shoot(&AoParams::default(), &scene(), &camera);
    let none = rig.shoot(
        &AoParams {
            intensity: 0.0,
            ..on(0.0)
        },
        &scene(),
        &camera,
    );
    assert!(
        plain.iter().zip(&none).all(|(p, n)| p.abs_diff(*n) <= 1),
        "intensity 0 changed the image"
    );
}

#[test]
fn every_quality_darkens_the_foot() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let plain = rig.shoot(&AoParams::default(), &scene(), &camera);
    for quality in 1..=3 {
        let params = AoParams { quality, ..on(0.0) };
        let shaded = rig.shoot(&params, &scene(), &camera);
        let worst = darkest(&plain, &shaded);
        assert!(worst < 0.85, "quality {quality}: {worst}");
        assert!(darkened(&plain, &shaded, 6) > 50, "quality {quality}");
    }
}

#[test]
fn extreme_settings_never_break_the_image() {
    let Some(mut rig) = Rig::new() else { return };
    for (radius, distance) in [
        (0.001, 6.0),
        (1e6, 6.0),
        (0.0, 1e-3),
        (0.0, 1e9),
        (5.0, 1e5),
    ] {
        let camera = Camera {
            distance,
            ..camera()
        };
        let img = rig.shoot(&on(radius), &scene(), &camera);
        assert!(
            img.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "{radius} {distance}"
        );
    }
    // No object at all: nothing to read, nothing to darken, no crash.
    rig.shoot(&on(0.0), &[], &camera());
}

#[test]
fn an_invalid_setting_keeps_the_previous_one() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let good = rig.shoot(&on(0.0), &scene(), &camera);
    rig.renderer.set_ao(&AoParams {
        radius: f32::NAN,
        ..on(0.0)
    });
    rig.renderer.render(&camera, &scene());
    let again = read_rgba(
        &rig.device,
        &rig.queue,
        rig.renderer.color_texture().unwrap(),
    );
    assert_eq!(changed_pixels(&good, &again), 0);
}

#[test]
fn it_works_with_fog_and_depth_of_field() {
    use space3d_spacekit::{FogParams, LensParams};
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let fog = FogParams {
        enabled: true,
        visibility: 40.0,
        ..FogParams::default()
    };
    let lens = LensParams {
        dof: true,
        ..LensParams::default()
    };
    for (fog, lens) in [
        (fog, LensParams::default()),
        (FogParams::default(), lens),
        (fog, lens),
    ] {
        rig.renderer.set_fog(&fog);
        rig.renderer.set_lens(&lens);
        let plain = rig.shoot(&AoParams::default(), &scene(), &camera);
        let shaded = rig.shoot(&on(0.0), &scene(), &camera);
        assert!(shaded.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        assert!(total(&shaded) < total(&plain), "darker with fog {fog:?}");
    }
}
