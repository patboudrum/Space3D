//! Headless GPU tests of the objects' shadow on the scene lamps in the volumes of haze (viewport):
//! a slab between a lamp and the haze hides the lamp from the haze (screen-space shadow), only
//! with the shadows on, only for the first lamps, and only when the slab is near the haze.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawLight, DrawObject, DrawVolume, ViewportRenderer};
use space3d_spacekit::{
    LightKind, LightParams, ShadowParams, VolumeParams, VolumeShape, WorldParams,
};

const CENTRE: DVec3 = DVec3::new(0.0, 2.0, 1.0);
const RADIUS: f64 = 2.5;

/// A world with no light of its own: only the lamps (and the ambient light) shine.
fn dark_world() -> WorldParams {
    WorldParams {
        light_intensity: 0.0,
        ..empty_world()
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
        let mut renderer = renderer_with_cube(&device, &queue);
        renderer.set_world(&dark_world());
        renderer.set_volumes(&[DrawVolume {
            params: VolumeParams {
                density: 0.6,
                color: [0.8; 3],
                glow: 0.0,
                shape: VolumeShape::Sphere,
                ..VolumeParams::default()
            },
            world: DMat4::from_scale_rotation_translation(
                DVec3::splat(RADIUS),
                DQuat::IDENTITY,
                CENTRE,
            ),
        }]);
        Some(Self {
            device,
            queue,
            renderer,
        })
    }

    /// The linear green of the centre pixel, with `lamps`, a wide slab at height `slab_y` (None:
    /// no slab) and the shadows on or off.
    fn shoot(&mut self, lamps: &[DrawLight], slab_y: Option<f64>, shadows: bool) -> f64 {
        let slab = slab_y.map(|y| slab(DVec3::new(40.0, 0.1, 40.0), DVec3::new(0.0, y, 0.0)));
        self.shoot_objects(lamps, slab.as_slice(), shadows)
    }

    /// The same with any `objects`.
    fn shoot_objects(&mut self, lamps: &[DrawLight], objects: &[DrawObject], shadows: bool) -> f64 {
        let camera = Camera {
            target: DVec3::new(0.0, 2.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            ..Camera::default()
        };
        self.renderer.set_lights(lamps);
        self.renderer.set_shadows(&ShadowParams {
            enabled: shadows,
            ..ShadowParams::default()
        });
        self.renderer.render(&camera, objects);
        let img = read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        );
        to_linear(pixel(&img, W / 2, H / 2)[1])
    }
}

fn slab(scale: DVec3, at: DVec3) -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(scale, DQuat::IDENTITY, at),
    )
}

fn to_linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// A point lamp at `position`, shining down.
fn point(position: DVec3, intensity: f32) -> DrawLight {
    let mut light = LightParams::new(LightKind::Point);
    light.intensity = intensity;
    light.size = 0.2;
    DrawLight {
        light,
        world: DMat4::from_rotation_translation(
            DQuat::from_rotation_arc(DVec3::NEG_Z, DVec3::NEG_Y),
            position,
        ),
    }
}

/// A lamp above the haze.
fn above() -> DrawLight {
    point(CENTRE + DVec3::new(0.0, 4.0, 0.0), 40.0)
}

/// Height of a slab that sits between the haze's middle and the lamp above it (its underside is
/// seen from the camera, which looks horizontally from the haze's height).
const SLAB: f64 = 3.2;

#[test]
fn a_slab_between_the_lamp_and_the_haze_hides_the_lamp() {
    let Some(mut rig) = Rig::new() else { return };
    let dark = rig.shoot(&[], Some(SLAB), true);
    let open = rig.shoot(&[above()], None, true);
    let hidden = rig.shoot(&[above()], Some(SLAB), true);
    assert!(open - dark > 0.2, "the lamp must matter: {dark} -> {open}");
    assert!(open < 0.95, "unclipped: {open}");
    assert!(
        (hidden - dark).abs() < 0.01,
        "the slab hides the lamp: dark {dark}, hidden {hidden}, open {open}"
    );
}

#[test]
fn the_slab_casts_nothing_with_the_shadows_off() {
    let Some(mut rig) = Rig::new() else { return };
    let open = rig.shoot(&[above()], None, false);
    let slab = rig.shoot(&[above()], Some(SLAB), false);
    assert!((open - slab).abs() < 0.005, "{open} vs {slab}");
}

#[test]
fn a_slab_beyond_the_lamp_hides_nothing() {
    let Some(mut rig) = Rig::new() else { return };
    let open = rig.shoot(&[above()], None, true);
    let far = rig.shoot(&[above()], Some(30.0), true);
    assert!((open - far).abs() < 0.005, "{open} vs {far}");
}

#[test]
fn only_the_first_lamps_are_cut_by_the_objects() {
    let Some(mut rig) = Rig::new() else { return };
    // Two unlit lamps take the shadowed places; the third, bright, is not cut.
    let off = point(DVec3::new(20.0, 0.0, 0.0), 0.0);
    let lamps = [off, off, above()];
    let open = rig.shoot(&lamps, None, true);
    let slab = rig.shoot(&lamps, Some(SLAB), true);
    assert!((open - slab).abs() < 0.005, "{open} vs {slab}");
}

#[test]
fn a_slab_far_in_front_of_the_lamp_path_hides_little() {
    let Some(mut rig) = Rig::new() else { return };
    // Between the camera and the haze, off the lamp's path: points of that path project behind
    // its underside, too far behind it to count as hidden by it, except the nearest steps of the
    // ray (screen-space shadows are not exact): most of the light stays (a slab on the path
    // hides all of it, and without the depth limit this one hides 70%).
    let front = slab(DVec3::new(40.0, 0.1, 1.0), DVec3::new(0.0, SLAB, 5.0));
    let open = rig.shoot_objects(&[above()], &[], true);
    let with_front = rig.shoot_objects(&[above()], &[front], true);
    assert!(with_front > 0.6 * open, "{open} -> {with_front}");
}
