//! Headless GPU tests of the scene lamps' shadows on the surfaces of the viewport: a slab hides
//! the ground from a point, area or sun lamp (also when it is off screen), shadows off or a lamp
//! past the second leave the ground lit, and a plain ground never shows acne.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3, Vec4};
use space3d_render::{Camera, DrawLight, DrawObject, ViewportRenderer};
use space3d_spacekit::{LightKind, LightParams, ShadowParams, WorldParams};

/// A thin, wide slab whose top face is the plane `y = 0`.
fn ground() -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::new(40.0, 0.1, 40.0),
            DQuat::IDENTITY,
            DVec3::new(0.0, -0.1, 0.0),
        ),
    )
}

/// A cube of half-size `half` centred at `at`, floating above the ground.
fn block(at: DVec3, half: f64) -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(DVec3::splat(half), DQuat::IDENTITY, at),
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

fn point(position: DVec3) -> DrawLight {
    lamp(LightKind::Point, position, DVec3::NEG_Y, 60.0)
}

/// Where the shadow of `p` falls on the ground for a lamp at `position`.
fn from_point(position: DVec3, p: DVec3) -> DVec3 {
    let d = p - position;
    position + d * (position.y / -d.y)
}

/// Pixel of the world point `p` seen by `camera`, if it is on screen.
fn project(camera: &Camera, p: DVec3) -> Option<(u32, u32)> {
    let aspect = W as f32 / H as f32;
    let clip = camera.view_proj(aspect) * Vec4::from((camera.to_camera_relative(p), 1.0));
    let (x, y) = (clip.x / clip.w, clip.y / clip.w);
    if clip.w <= 0.0 || x.abs() >= 1.0 || y.abs() >= 1.0 {
        return None;
    }
    Some((
        ((x * 0.5 + 0.5) * W as f32) as u32,
        ((0.5 - y * 0.5) * H as f32) as u32,
    ))
}

/// Looking down at `target` on the ground.
fn camera(target: DVec3, distance: f64) -> Camera {
    Camera {
        target,
        distance,
        yaw: 0.0,
        pitch: 1.0,
        ..Camera::default()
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
        // Only the lamps (and the ambient light) shine.
        renderer.set_world(&WorldParams {
            light_intensity: 0.0,
            ..empty_world()
        });
        Some(Self {
            device,
            queue,
            renderer,
        })
    }

    fn shoot(
        &mut self,
        shadows: bool,
        lamps: &[DrawLight],
        camera: &Camera,
        objects: &[DrawObject],
    ) -> Vec<u8> {
        self.renderer.set_lights(lamps);
        self.renderer.set_shadows(&ShadowParams {
            enabled: shadows,
            ..ShadowParams::default()
        });
        self.renderer.render(camera, objects);
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

fn luma_at(img: &[u8], at: (u32, u32)) -> u32 {
    luma(pixel(img, at.0, at.1))
}

/// Pixels whose brightness differs by more than `tolerance` between two renders.
fn differing(a: &[u8], b: &[u8], tolerance: u32) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(p, q)| {
            luma([p[0], p[1], p[2], 0]).abs_diff(luma([q[0], q[1], q[2], 0])) > tolerance
        })
        .count()
}

/// The shadow of a block at (3, 2, 0) cast by `lamp` onto `shadow`: the slab darkens it, the lamp
/// lights it without the slab, and a point far from the shadow does not change.
fn check_shadow(rig: &mut Rig, lamps: &[DrawLight], shadow: DVec3, what: &str) {
    let cam = camera(shadow, 7.0);
    let at = project(&cam, shadow).expect("the shadow is on screen");
    let slab = block(DVec3::new(3.0, 2.0, 0.0), 0.6);
    let lit = rig.shoot(true, lamps, &cam, &[ground()]);
    let shadowed = rig.shoot(true, lamps, &cam, &[ground(), slab.clone()]);
    let off = rig.shoot(false, lamps, &cam, &[ground(), slab]);
    let (l, s, o) = (luma_at(&lit, at), luma_at(&shadowed, at), luma_at(&off, at));
    assert!(l > 150, "{what}: the lamp lights the ground ({l})");
    assert!(s * 2 < l, "{what}: the slab shadows it: {s} against {l}");
    assert!(
        l.abs_diff(o) <= 4,
        "{what}: shadows off = lit: {o} against {l}"
    );
    // Away from the shadow (and the slab) the image is the same with or without it.
    let far = project(&cam, shadow - DVec3::new(3.0, 0.0, 0.0)).expect("on screen");
    assert!(
        luma_at(&lit, far).abs_diff(luma_at(&shadowed, far)) <= 4,
        "{what}: a point outside the shadow changed"
    );
}

#[test]
fn a_slab_shadows_the_ground_from_a_point_lamp() {
    let Some(mut rig) = Rig::new() else { return };
    let at = DVec3::new(0.0, 4.0, 0.0);
    let shadow = from_point(at, DVec3::new(3.0, 2.0, 0.0));
    check_shadow(&mut rig, &[point(at)], shadow, "point");
}

#[test]
fn a_slab_shadows_the_ground_from_an_area_lamp() {
    let Some(mut rig) = Rig::new() else { return };
    let at = DVec3::new(0.0, 4.0, 0.0);
    let mut area = lamp(LightKind::Area, at, DVec3::NEG_Y, 60.0);
    area.light.size = 0.5;
    let shadow = from_point(at, DVec3::new(3.0, 2.0, 0.0));
    check_shadow(&mut rig, &[area], shadow, "area");
}

#[test]
fn a_slab_shadows_the_ground_from_a_sun() {
    let Some(mut rig) = Rig::new() else { return };
    let towards = DVec3::new(-0.5, -1.0, 0.0).normalize();
    let sun = lamp(LightKind::Sun, DVec3::new(0.0, 50.0, 0.0), towards, 3.0);
    // The slab's centre (3, 2, 0) slides along the sun's rays down to the ground.
    let shadow = DVec3::new(3.0, 2.0, 0.0) + towards * (2.0 / -towards.y);
    check_shadow(&mut rig, &[sun], shadow, "sun");
}

#[test]
fn a_caster_off_screen_still_shadows_the_ground() {
    let Some(mut rig) = Rig::new() else { return };
    let at = DVec3::new(0.0, 4.0, 0.0);
    let slab = block(DVec3::new(3.0, 2.0, 0.0), 0.6);
    let shadow = from_point(at, DVec3::new(3.0, 2.0, 0.0));
    let cam = camera(shadow, 2.5);
    assert!(
        project(&cam, DVec3::new(3.0, 2.0, 0.0)).is_none(),
        "the slab is out of the frame"
    );
    let px = project(&cam, shadow).expect("the shadow is in the frame");
    let lit = rig.shoot(true, &[point(at)], &cam, &[ground()]);
    let shadowed = rig.shoot(true, &[point(at)], &cam, &[ground(), slab]);
    assert!(
        luma_at(&shadowed, px) * 2 < luma_at(&lit, px),
        "{} against {}",
        luma_at(&shadowed, px),
        luma_at(&lit, px)
    );
}

#[test]
fn only_the_first_two_lamps_cast() {
    let Some(mut rig) = Rig::new() else { return };
    let at = DVec3::new(0.0, 4.0, 0.0);
    // Two lamps that give next to nothing, then the real one.
    let faint = |x: f64| {
        lamp(
            LightKind::Point,
            DVec3::new(x, 30.0, 30.0),
            DVec3::NEG_Y,
            0.001,
        )
    };
    let lamps = [faint(-30.0), faint(30.0), point(at)];
    let shadow = from_point(at, DVec3::new(3.0, 2.0, 0.0));
    let cam = camera(shadow, 7.0);
    let px = project(&cam, shadow).unwrap();
    let slab = block(DVec3::new(3.0, 2.0, 0.0), 0.6);
    let lit = rig.shoot(true, &lamps, &cam, &[ground()]);
    let shadowed = rig.shoot(true, &lamps, &cam, &[ground(), slab]);
    assert!(
        luma_at(&lit, px).abs_diff(luma_at(&shadowed, px)) <= 4,
        "the third lamp has no map: {} against {}",
        luma_at(&shadowed, px),
        luma_at(&lit, px)
    );
}

#[test]
fn a_plain_ground_shows_no_acne_at_any_angle() {
    let Some(mut rig) = Rig::new() else { return };
    let lamps: [(&str, DrawLight); 5] = [
        ("overhead", point(DVec3::new(0.0, 4.0, 0.0))),
        ("grazing", point(DVec3::new(-7.0, 1.2, 0.0))),
        ("far", point(DVec3::new(20.0, 15.0, 10.0))),
        (
            "sun",
            lamp(
                LightKind::Sun,
                DVec3::new(0.0, 50.0, 0.0),
                DVec3::new(-0.5, -1.0, 0.3),
                3.0,
            ),
        ),
        (
            "low sun",
            lamp(
                LightKind::Sun,
                DVec3::new(0.0, 50.0, 0.0),
                DVec3::new(-1.0, -0.25, 0.0),
                3.0,
            ),
        ),
    ];
    for (name, lamp) in lamps {
        let cam = camera(DVec3::new(0.0, 0.0, 0.0), 7.0);
        let with = rig.shoot(true, std::slice::from_ref(&lamp), &cam, &[ground()]);
        let without = rig.shoot(false, std::slice::from_ref(&lamp), &cam, &[ground()]);
        let bad = differing(&with, &without, 6);
        assert_eq!(bad, 0, "{name}: {bad} pixels of the ground changed");
    }
}

#[test]
fn the_shadow_strength_setting_weakens_the_shadow() {
    let Some(mut rig) = Rig::new() else { return };
    let at = DVec3::new(0.0, 4.0, 0.0);
    let shadow = from_point(at, DVec3::new(3.0, 2.0, 0.0));
    let cam = camera(shadow, 7.0);
    let px = project(&cam, shadow).unwrap();
    let objects = [ground(), block(DVec3::new(3.0, 2.0, 0.0), 0.6)];
    let full = rig.shoot(true, &[point(at)], &cam, &objects);
    rig.renderer.set_lights(&[point(at)]);
    rig.renderer.set_shadows(&ShadowParams {
        enabled: true,
        strength: 0.4,
        ..ShadowParams::default()
    });
    rig.renderer.render(&cam, &objects);
    let weak = read_rgba(
        &rig.device,
        &rig.queue,
        rig.renderer.color_texture().unwrap(),
    );
    assert!(
        luma_at(&weak, px) > luma_at(&full, px) + 60,
        "{} against {}",
        luma_at(&weak, px),
        luma_at(&full, px)
    );
}
