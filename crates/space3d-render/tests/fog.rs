//! Headless GPU tests of the fog: off = untouched image, a far object fades towards the fog colour
//! by the amount the CPU formula says, the fog pools near the ground, and it never breaks the
//! image.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::FogParams;

/// Eye height of the test camera: it looks straight down -Z, level, from 7 units in front of the
/// origin.
const EYE_Y: f64 = 2.0;

fn camera() -> Camera {
    Camera {
        target: DVec3::new(0.0, EYE_Y, 0.0),
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    }
}

/// A cube of half-size `half` whose front face is `distance` units from the eye, dead ahead.
fn cube_ahead(distance: f64, half: f64) -> DrawObject {
    let z = 7.0 - distance - half;
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::splat(half),
            glam::DQuat::IDENTITY,
            DVec3::new(0.0, EYE_Y, z),
        ),
    )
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

    fn shoot(&mut self, fog: &FogParams, objects: &[DrawObject]) -> Vec<u8> {
        self.renderer.set_fog(fog);
        self.renderer.render(&camera(), objects);
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

/// A fog with no glow, a flat density (huge scale height) and a vivid colour.
fn flat(visibility: f32) -> FogParams {
    FogParams {
        enabled: true,
        color: [1.0, 0.0, 0.0],
        visibility,
        height: 1e8,
        base: 0.0,
        glow: 0.0,
        sky: 1.0,
        rays: 0.0,
        ..FogParams::default()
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

fn centre(img: &[u8]) -> [u8; 4] {
    pixel(img, W / 2, H / 2)
}

#[test]
fn fog_off_leaves_the_image_untouched() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(30.0, 3.0)];
    let reference = rig.shoot(&FogParams::default(), &objects);
    // Any settings, but switched off: the very same image.
    let off = FogParams {
        enabled: false,
        ..flat(5.0)
    };
    assert_eq!(changed_pixels(&reference, &rig.shoot(&off, &objects)), 0);
    // Switched on it does something.
    let on = flat(60.0);
    assert!(changed_pixels(&reference, &rig.shoot(&on, &objects)) > 1000);
}

#[test]
fn a_far_object_fades_by_the_amount_the_formula_says() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(40.0, 3.0)];
    let clear = rig.shoot(&FogParams::default(), &objects);
    let fog = flat(150.0);
    let foggy = rig.shoot(&fog, &objects);
    // The centre pixel looks straight along the axis: a level ray, 40 units to the front face.
    let t = fog.transmittance(EYE_Y, 0.0, 40.0);
    assert!((0.2..0.9).contains(&t), "test needs a visible fog, got {t}");
    let (c, f) = (centre(&clear), centre(&foggy));
    for (channel, fog_colour) in [1.0, 0.0, 0.0].into_iter().enumerate() {
        let expected = to_linear(c[channel]) * t + fog_colour * (1.0 - t);
        let got = to_linear(f[channel]);
        assert!(
            (got - expected).abs() < 0.02,
            "channel {channel}: {got:.3} vs {expected:.3} (t = {t:.3})"
        );
    }
}

#[test]
fn a_thicker_fog_hides_more() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(40.0, 3.0)];
    let red = |img: &[u8]| u32::from(centre(img)[0]) - u32::from(centre(img)[1]);
    let thin = rig.shoot(&flat(400.0), &objects);
    let thick = rig.shoot(&flat(40.0), &objects);
    let solid = rig.shoot(&flat(2.0), &objects);
    assert!(red(&thin) < red(&thick), "{} {}", red(&thin), red(&thick));
    assert!(red(&thick) < red(&solid), "{} {}", red(&thick), red(&solid));
    // 2 units of visibility at 40 units: nothing of the cube is left, only the fog colour.
    let p = centre(&solid);
    assert!(p[0] > 240 && p[1] < 20 && p[2] < 20, "{p:?}");
}

#[test]
fn the_fog_pools_near_the_ground() {
    let Some(mut rig) = Rig::new() else { return };
    // The same fog seen from the ground and from high above, looking at the same far cube.
    let fog = FogParams {
        height: 6.0,
        ..flat(60.0)
    };
    let objects = [cube_ahead(40.0, 3.0)];
    let low = rig.shoot(&fog, &objects);
    let high_fog = FogParams {
        base: -500.0,
        ..fog
    };
    let high = rig.shoot(&high_fog, &objects);
    let red = |img: &[u8]| i32::from(centre(img)[0]) - i32::from(centre(img)[1]);
    assert!(red(&low) > red(&high) + 30, "{} {}", red(&low), red(&high));
    // The CPU formula agrees on which is foggier.
    assert!(fog.optical_depth(EYE_Y, 0.0, 40.0) > high_fog.optical_depth(EYE_Y, 0.0, 40.0));
}

#[test]
fn the_sky_gets_the_fog_only_in_proportion_to_its_sky_setting() {
    let Some(mut rig) = Rig::new() else { return };
    let clear = rig.shoot(&FogParams::default(), &[]);
    // A level view: the sky just above the horizon is seen through a lot of fog.
    let fog = flat(30.0);
    let veiled = rig.shoot(&fog, &[]);
    let top = |img: &[u8]| pixel(img, W / 2, 2);
    let near_horizon = |img: &[u8]| pixel(img, W / 2, H / 2 - 4);
    assert!(near_horizon(&veiled)[0] > near_horizon(&clear)[0] + 100);
    // With no veil on the sky the sky is as it was (nothing else is in the picture, apart from
    // the grid, which the fog does not touch either).
    let open = FogParams { sky: 0.0, ..fog };
    let unveiled = rig.shoot(&open, &[]);
    assert_eq!(changed_pixels(&clear, &unveiled), 0);
    assert!(top(&veiled)[0] >= top(&clear)[0]);
}

#[test]
fn the_glow_brightens_the_fog_towards_the_light() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(40.0, 3.0)];
    let plain = rig.shoot(&flat(60.0), &objects);
    let lit = rig.shoot(
        &FogParams {
            glow: 2.0,
            ..flat(60.0)
        },
        &objects,
    );
    assert!(luma(centre(&lit)) > luma(centre(&plain)));
}

#[test]
fn extreme_fogs_never_blank_or_break_the_image() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(10.0, 2.0)];
    let mut fogs = vec![];
    for visibility in [0.1, 1e3, 1e9] {
        for height in [0.1, 25.0, 1e9] {
            for base in [-1e9, 0.0, 1e9] {
                fogs.push(FogParams {
                    visibility,
                    height,
                    base,
                    glow: 2.0,
                    ..flat(1.0)
                });
            }
        }
    }
    for fog in fogs {
        let img = rig.shoot(&fog, &objects);
        assert!(
            img.chunks(4).all(|p| p[3] == 255),
            "transparent pixel with {fog:?}"
        );
    }
    // An invalid fog is ignored: the previous one stays.
    let before = rig.shoot(&flat(40.0), &objects);
    let after = rig.shoot(
        &FogParams {
            visibility: f32::NAN,
            ..flat(5.0)
        },
        &objects,
    );
    assert_eq!(changed_pixels(&before, &after), 0);
}

#[test]
fn fog_is_safe_with_depth_of_field() {
    let Some(mut rig) = Rig::new() else { return };
    rig.renderer.set_lens(&space3d_spacekit::LensParams {
        dof: true,
        f_stop: 1.4,
        ..space3d_spacekit::LensParams::default()
    });
    let img = rig.shoot(&flat(40.0), &[cube_ahead(30.0, 3.0)]);
    assert!(img.chunks(4).all(|p| p[3] == 255));
    let _: &ViewportRenderer = &rig.renderer;
}
