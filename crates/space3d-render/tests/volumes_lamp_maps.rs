//! Headless GPU tests of the lamps' shadow maps in the volumes of haze (viewport): a point or area
//! lamp has a cube of maps and a sun has cascades, so an object that is off screen hides them too
//! (a cube in each of the six directions); a lamp beyond the second keeps the screen-space shadow.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawLight, DrawObject, DrawVolume, ViewportRenderer};
use space3d_spacekit::{
    LightKind, LightParams, ShadowParams, VolumeParams, VolumeShape, WorldParams,
};

const CENTRE: DVec3 = DVec3::new(0.0, 2.0, 1.0);
const RADIUS: f64 = 2.5;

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
        // Only the lamps (and the ambient light) shine.
        renderer.set_world(&WorldParams {
            light_intensity: 0.0,
            ..empty_world()
        });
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

    /// The linear green of the centre pixel, seen from `yaw`, with `lamps` and `objects`.
    fn shoot(&mut self, lamps: &[DrawLight], objects: &[DrawObject], yaw: f64) -> f64 {
        let camera = Camera {
            target: DVec3::new(0.0, 2.0, 0.0),
            yaw,
            pitch: 0.0,
            ..Camera::default()
        };
        self.renderer.set_lights(lamps);
        self.renderer.set_shadows(&ShadowParams {
            enabled: true,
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

fn to_linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn cube(scale: DVec3, at: DVec3) -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(scale, DQuat::IDENTITY, at),
    )
}

/// A lamp of `kind` at `position`, shining along `towards`.
fn lamp(kind: LightKind, position: DVec3, towards: DVec3, intensity: f32) -> DrawLight {
    let mut light = LightParams::new(kind);
    light.intensity = intensity;
    light.size = 0.2;
    DrawLight {
        light,
        world: DMat4::from_rotation_translation(
            DQuat::from_rotation_arc(DVec3::NEG_Z, towards.normalize()),
            position,
        ),
    }
}

/// A point lamp 5 units from the haze's middle along `dir`.
fn lamp_at(dir: DVec3) -> DrawLight {
    lamp(LightKind::Point, CENTRE + dir * 5.0, -dir, 60.0)
}

/// A wide plate across `dir`, between the haze and the lamp at `dir`.
fn plate(dir: DVec3) -> DrawObject {
    let thin = DVec3::splat(10.0) - dir.abs() * 9.9;
    cube(thin, CENTRE + dir * 3.4)
}

/// The yaw that keeps the camera on the side opposite to `dir` (the plate must not stand in front
/// of the haze).
fn yaw_for(dir: DVec3) -> f64 {
    if dir.z > 0.5 {
        std::f64::consts::PI
    } else {
        0.0
    }
}

#[test]
fn a_plate_hides_the_lamp_in_each_of_the_six_directions() {
    let Some(mut rig) = Rig::new() else { return };
    for dir in [
        DVec3::X,
        DVec3::NEG_X,
        DVec3::Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
    ] {
        let yaw = yaw_for(dir);
        let dark = rig.shoot(&[], &[plate(dir)], yaw);
        let open = rig.shoot(&[lamp_at(dir)], &[], yaw);
        let hidden = rig.shoot(&[lamp_at(dir)], &[plate(dir)], yaw);
        assert!(
            open - dark > 0.15,
            "{dir}: the lamp must matter: {dark} -> {open}"
        );
        assert!(
            (hidden - dark).abs() < 0.01,
            "{dir}: dark {dark}, hidden {hidden}, open {open}"
        );
    }
}

#[test]
fn an_object_off_screen_hides_the_lamp() {
    let Some(mut rig) = Rig::new() else { return };
    // The lamp is far to the side and the cube between it and the haze is outside the view (its
    // nearest edge is 7 from the axis, the view is under 3.3 wide there): the
    // screen-space shadows could not see it, they let the lamp through.
    let lamp = lamp(
        LightKind::Point,
        CENTRE + DVec3::new(12.0, 0.0, 0.0),
        DVec3::NEG_X,
        200.0,
    );
    let blocker = cube(DVec3::splat(3.0), CENTRE + DVec3::new(8.0, 0.0, 1.0));
    let dark = rig.shoot(&[], &[], 0.0);
    let open = rig.shoot(&[lamp], &[], 0.0);
    let hidden = rig.shoot(&[lamp], &[blocker], 0.0);
    assert!(open - dark > 0.15, "the lamp must matter: {dark} -> {open}");
    assert!(
        (hidden - dark).abs() < 0.01,
        "dark {dark}, hidden {hidden}, open {open}"
    );
}

#[test]
fn an_object_that_is_not_in_the_way_hides_nothing() {
    let Some(mut rig) = Rig::new() else { return };
    // Same lamp, a cube on the other side of the haze and one beside the lamp's path.
    let lamp = lamp_at(DVec3::X);
    let behind = cube(DVec3::splat(3.0), CENTRE - DVec3::X * 6.0);
    let beside = cube(DVec3::splat(1.0), CENTRE + DVec3::new(3.0, 0.0, 6.0));
    let open = rig.shoot(&[lamp], &[], 0.0);
    for (name, object) in [("behind", behind), ("beside", beside)] {
        let with = rig.shoot(&[lamp], &[object], 0.0);
        assert!((open - with).abs() < 0.01, "{name}: {open} vs {with}");
    }
}

#[test]
fn an_area_lamp_has_maps_too() {
    let Some(mut rig) = Rig::new() else { return };
    let dir = DVec3::NEG_Y;
    let area = lamp(LightKind::Area, CENTRE + dir * 5.0, -dir, 60.0);
    let dark = rig.shoot(&[], &[plate(dir)], 0.0);
    let open = rig.shoot(&[area], &[], 0.0);
    let hidden = rig.shoot(&[area], &[plate(dir)], 0.0);
    assert!(open - dark > 0.1, "the lamp must matter: {dark} -> {open}");
    assert!((hidden - dark).abs() < 0.01, "{dark} / {hidden} / {open}");
}

#[test]
fn the_second_slot_has_maps_and_the_third_has_none() {
    let Some(mut rig) = Rig::new() else { return };
    let unlit = lamp(
        LightKind::Point,
        CENTRE + DVec3::new(0.0, 0.0, -20.0),
        DVec3::Z,
        0.0,
    );
    let bright = lamp_at(DVec3::X);
    let blocker = plate(DVec3::X);
    // Second slot: cut.
    let dark = rig.shoot(&[unlit], &[], 0.0);
    let second = rig.shoot(&[unlit, bright], std::slice::from_ref(&blocker), 0.0);
    assert!((second - dark).abs() < 0.01, "{dark} vs {second}");
    // Third slot: only the screen-space shadow could cut it, and the plate is off screen.
    let open = rig.shoot(&[unlit, unlit, bright], &[], 0.0);
    let third = rig.shoot(&[unlit, unlit, bright], &[blocker], 0.0);
    assert!(open - dark > 0.15, "{dark} -> {open}");
    assert!((open - third).abs() < 0.01, "{open} vs {third}");
}

/// A sun at `slot`, shining along `towards`, behind `before` lamps that give no light.
fn sun_after(before: usize, towards: DVec3) -> Vec<DrawLight> {
    let unlit = lamp(
        LightKind::Point,
        CENTRE + DVec3::new(0.0, 0.0, -20.0),
        DVec3::Z,
        0.0,
    );
    let mut lamps = vec![unlit; before];
    lamps.push(lamp(LightKind::Sun, CENTRE, towards, 3.0));
    lamps
}

/// A wide slab above the haze, across the sun's rays.
fn slab() -> DrawObject {
    cube(DVec3::new(40.0, 0.1, 40.0), DVec3::new(0.0, 3.2, 0.0))
}

#[test]
fn a_slab_hides_the_sun() {
    let Some(mut rig) = Rig::new() else { return };
    let sun = sun_after(0, DVec3::NEG_Y);
    let dark = rig.shoot(&[], std::slice::from_ref(&slab()), 0.0);
    let open = rig.shoot(&sun, &[], 0.0);
    let hidden = rig.shoot(&sun, &[slab()], 0.0);
    assert!(open - dark > 0.1, "the sun must matter: {dark} -> {open}");
    // The centre ray runs under the slab: the cascades cut all of the sun there (the old
    // screen-space shadow only cut part of it).
    assert!((hidden - dark).abs() < 0.01, "{dark} / {hidden} / {open}");
}

#[test]
fn an_object_off_screen_hides_the_sun() {
    let Some(mut rig) = Rig::new() else { return };
    // A small plate high above the haze, over the top of the view (the camera sees up to about
    // 4.6 above its height there): only a map can know that it is in the way.
    let plate = cube(DVec3::new(6.0, 0.1, 6.0), DVec3::new(0.0, 9.0, 1.0));
    let sun = sun_after(0, DVec3::NEG_Y);
    let dark = rig.shoot(&[], &[], 0.0);
    let open = rig.shoot(&sun, &[], 0.0);
    let hidden = rig.shoot(&sun, &[plate], 0.0);
    assert!(open - dark > 0.1, "the sun must matter: {dark} -> {open}");
    assert!((hidden - dark).abs() < 0.01, "{dark} / {hidden} / {open}");
}

#[test]
fn an_object_that_is_not_in_the_suns_way_hides_nothing() {
    let Some(mut rig) = Rig::new() else { return };
    let sun = sun_after(0, DVec3::NEG_Y);
    // Under the haze (the sun shines down), and the same plate moved aside of its rays.
    let below = cube(DVec3::new(40.0, 0.1, 40.0), DVec3::new(0.0, -2.0, 0.0));
    let aside = cube(DVec3::new(6.0, 0.1, 6.0), DVec3::new(20.0, 9.0, 1.0));
    let open = rig.shoot(&sun, &[], 0.0);
    for (name, object) in [("below", below), ("aside", aside)] {
        let with = rig.shoot(&sun, &[object], 0.0);
        assert!((open - with).abs() < 0.01, "{name}: {open} vs {with}");
    }
}

#[test]
fn the_suns_shadow_follows_its_direction() {
    let Some(mut rig) = Rig::new() else { return };
    // A sun shining along -X, and a plate on its side of the haze, off the view's side.
    let sun = sun_after(0, DVec3::NEG_X);
    let plate = plate(DVec3::X);
    let dark = rig.shoot(&[], std::slice::from_ref(&plate), 0.0);
    let open = rig.shoot(&sun, &[], 0.0);
    let hidden = rig.shoot(&sun, &[plate], 0.0);
    assert!(open - dark > 0.1, "{dark} -> {open}");
    assert!((hidden - dark).abs() < 0.01, "{dark} / {hidden} / {open}");
}

#[test]
fn a_sun_in_the_second_slot_has_cascades_and_in_the_third_it_has_none() {
    let Some(mut rig) = Rig::new() else { return };
    let dark = rig.shoot(&[], &[], 0.0);
    // Second slot: cut by the off-screen plate.
    let plate = cube(DVec3::new(6.0, 0.1, 6.0), DVec3::new(0.0, 9.0, 1.0));
    let second = rig.shoot(
        &sun_after(1, DVec3::NEG_Y),
        std::slice::from_ref(&plate),
        0.0,
    );
    assert!((second - dark).abs() < 0.01, "{dark} vs {second}");
    // Third slot: only the screen-space shadow could cut it, and the plate is off screen.
    let open = rig.shoot(&sun_after(2, DVec3::NEG_Y), &[], 0.0);
    let third = rig.shoot(&sun_after(2, DVec3::NEG_Y), &[plate], 0.0);
    assert!(open - dark > 0.1, "{dark} -> {open}");
    assert!((open - third).abs() < 0.01, "{open} vs {third}");
}
