//! Headless GPU tests of the scene lights (sun, point, area): they add light to the sky's key
//! light, fall off as they should, and never break the image.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_mesh::primitives;
use space3d_render::{Camera, DrawLight, DrawObject, MaterialParams, ViewportRenderer};
use space3d_spacekit::{LightKind, LightParams, MAX_LIGHTS, WorldParams};

const SPHERE: u64 = 2;

/// Camera looking straight down -Z at the sphere: +X is the right of the screen.
fn front() -> Camera {
    Camera {
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    }
}

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: ViewportRenderer,
}

impl Rig {
    /// A renderer in a world with no light of its own: only the scene's lights shine.
    fn new() -> Option<Self> {
        let Some((device, queue)) = device() else {
            eprintln!("no GPU adapter available; skipping");
            return None;
        };
        let mut renderer = renderer_with_cube(&device, &queue);
        renderer.set_world(&WorldParams {
            light_intensity: 0.0,
            ..empty_world()
        });
        renderer.upload_mesh(
            SPHERE,
            &primitives::uv_sphere(1.0, 48, 24).unwrap().flat_mesh(),
        );
        // A dark glossy dielectric: the highlight stands out from the diffuse light.
        renderer.set_materials(&[MaterialParams {
            base_color: [0.003, 0.003, 0.003],
            roughness: 0.3,
            ..MaterialParams::DEFAULT
        }]);
        Some(Self {
            device,
            queue,
            renderer,
        })
    }

    fn shoot(&mut self, lights: &[DrawLight]) -> Vec<u8> {
        self.renderer.set_lights(lights);
        let sphere = DrawObject {
            material: 1,
            ..DrawObject::new(SPHERE, DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)))
        };
        self.renderer.render(&front(), &[sphere]);
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

/// A light of `kind` at `position` shining along `dir`.
fn light(
    kind: LightKind,
    position: DVec3,
    dir: DVec3,
    edit: impl Fn(&mut LightParams),
) -> DrawLight {
    let mut params = LightParams::new(kind);
    edit(&mut params);
    DrawLight {
        light: params,
        world: DMat4::from_rotation_translation(
            DQuat::from_rotation_arc(DVec3::NEG_Z, dir.normalize()),
            position,
        ),
    }
}

/// Light added by the scene's lights over `dark` (the same render without them), in the columns
/// `xs`: the background and grid cancel out.
fn gain(img: &[u8], dark: &[u8], xs: std::ops::Range<u32>) -> u32 {
    (0..H)
        .flat_map(|y| xs.clone().map(move |x| (x, y)))
        .map(|(x, y)| luma(pixel(img, x, y)).saturating_sub(luma(pixel(dark, x, y))))
        .sum()
}

fn total(img: &[u8], dark: &[u8]) -> u32 {
    gain(img, dark, 0..W)
}

/// Pixels that the lights brightened by more than `threshold` (sum of channels).
fn peaks(img: &[u8], dark: &[u8], threshold: u32) -> usize {
    (0..W * H)
        .filter(|&i| {
            let (x, y) = (i % W, i / W);
            luma(pixel(img, x, y)).saturating_sub(luma(pixel(dark, x, y))) > threshold
        })
        .count()
}

#[test]
fn a_sun_lights_the_side_it_comes_from() {
    let Some(mut rig) = Rig::new() else { return };
    let dark = rig.shoot(&[]);
    // Shining along -X: the light comes from the right of the screen.
    let from_right = rig.shoot(&[light(LightKind::Sun, DVec3::ZERO, DVec3::NEG_X, |_| {})]);
    let from_left = rig.shoot(&[light(LightKind::Sun, DVec3::ZERO, DVec3::X, |_| {})]);
    assert!(total(&from_right, &dark) > 500, "the sphere stays dark");
    let right = |img: &[u8]| gain(img, &dark, W / 2..W);
    let left = |img: &[u8]| gain(img, &dark, 0..W / 2);
    assert!(right(&from_right) > 2 * left(&from_right));
    assert!(left(&from_left) > 2 * right(&from_left));
}

#[test]
fn zero_intensity_and_invalid_lights_change_nothing() {
    let Some(mut rig) = Rig::new() else { return };
    let dark = rig.shoot(&[]);
    let off = light(
        LightKind::Point,
        DVec3::new(3.0, 1.0, 3.0),
        DVec3::NEG_Z,
        |l| l.intensity = 0.0,
    );
    assert_eq!(changed_pixels(&dark, &rig.shoot(&[off])), 0);
    let broken = light(
        LightKind::Point,
        DVec3::new(3.0, 1.0, 3.0),
        DVec3::NEG_Z,
        |l| l.intensity = f32::NAN,
    );
    assert_eq!(changed_pixels(&dark, &rig.shoot(&[broken])), 0);
}

#[test]
fn a_point_light_fades_with_distance() {
    let Some(mut rig) = Rig::new() else { return };
    let dark = rig.shoot(&[]);
    let at = |d: f64| {
        light(
            LightKind::Point,
            DVec3::new(0.0, 1.0, d),
            DVec3::NEG_Z,
            |l| {
                l.size = 0.05;
                l.intensity = 6.0;
            },
        )
    };
    let near = total(&rig.shoot(&[at(3.0)]), &dark);
    let far = total(&rig.shoot(&[at(6.0)]), &dark);
    assert!(far > 0, "the far light still lights the sphere");
    assert!(near > far * 2, "near {near}, far {far}");
}

#[test]
fn an_area_light_shines_on_one_side_only() {
    let Some(mut rig) = Rig::new() else { return };
    let dark = rig.shoot(&[]);
    let position = DVec3::new(0.0, 1.0, 4.0);
    let facing = rig.shoot(&[light(LightKind::Area, position, DVec3::NEG_Z, |_| {})]);
    let away = rig.shoot(&[light(LightKind::Area, position, DVec3::Z, |_| {})]);
    assert!(total(&facing, &dark) > 500);
    assert_eq!(
        total(&away, &dark),
        0,
        "the back of the panel emits nothing"
    );
}

#[test]
fn a_bigger_sun_makes_a_wider_highlight() {
    let Some(mut rig) = Rig::new() else { return };
    // The light comes from the camera's side, so the mirror highlight faces the camera.
    let sun = |degrees: f32| {
        light(LightKind::Sun, DVec3::ZERO, DVec3::NEG_Z, move |l| {
            l.size = degrees;
            l.intensity = 2.0;
        })
    };
    let dark = rig.shoot(&[]);
    let small = peaks(&rig.shoot(&[sun(0.5)]), &dark, 150);
    let large = peaks(&rig.shoot(&[sun(20.0)]), &dark, 150);
    assert!(large > small, "small {small}, large {large}");
}

#[test]
fn only_the_first_lights_count() {
    let Some(mut rig) = Rig::new() else { return };
    let one = light(LightKind::Sun, DVec3::ZERO, DVec3::NEG_X, |l| {
        l.intensity = 0.5
    });
    let capped = rig.shoot(&[one; MAX_LIGHTS]);
    let more = rig.shoot(&[one; MAX_LIGHTS + 5]);
    assert_eq!(changed_pixels(&capped, &more), 0);
    let dark = rig.shoot(&[]);
    let single = rig.shoot(&[one]);
    assert!(
        total(&capped, &dark) > 2 * total(&single, &dark),
        "lights add up"
    );
}
