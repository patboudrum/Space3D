//! Headless GPU tests of the volumes of haze in the viewport: no volume = untouched image; an
//! absorbing (black) volume lets through `exp(-density * length)` of what is behind it, with the
//! length of the chord worked out on the CPU (spheres, boxes, a surface inside the volume, the
//! camera inside the volume), the soft edge and the noise against a quadrature of the same
//! `VolumeParams::factor`; volumes pile up; a dense scattering volume shows the light the
//! shader promises.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject, DrawVolume, ViewportRenderer};
use space3d_spacekit::{FogNoise, VolumeParams, VolumeShape, lighting};

/// Eye height of the test camera: it looks straight down -Z, level, from 7 units in front of the
/// origin.
const EYE_Y: f64 = 2.0;
const EYE_Z: f64 = 7.0;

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
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::splat(half),
            DQuat::IDENTITY,
            DVec3::new(0.0, EYE_Y, EYE_Z - distance - half),
        ),
    )
}

/// The volume's unit shape scaled by `scale`, its centre `distance` units ahead of the eye.
fn volume_ahead(params: VolumeParams, distance: f64, scale: DVec3) -> DrawVolume {
    DrawVolume {
        params,
        world: DMat4::from_scale_rotation_translation(
            scale,
            DQuat::IDENTITY,
            DVec3::new(0.0, EYE_Y, EYE_Z - distance),
        ),
    }
}

/// An absorbing volume: no light of its own, it only darkens what is behind.
fn smoke(density: f32) -> VolumeParams {
    VolumeParams {
        density,
        color: [0.0; 3],
        ..VolumeParams::default()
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

    fn shoot(&mut self, volumes: &[DrawVolume], objects: &[DrawObject]) -> Vec<u8> {
        self.renderer.set_volumes(volumes);
        self.renderer.render(&camera(), objects);
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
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

/// Mean linear value of the green channel over the `(2 r + 1)`-pixel square at the centre.
fn centre_green(img: &[u8], r: u32) -> f64 {
    let mut sum = 0.0;
    for y in H / 2 - r..=H / 2 + r {
        for x in W / 2 - r..=W / 2 + r {
            sum += to_linear(pixel(img, x, y)[1]);
        }
    }
    sum / f64::from((2 * r + 1) * (2 * r + 1))
}

/// What got through: the volume's centre over the clear one.
fn kept(clear: &[u8], hazy: &[u8], r: u32) -> f64 {
    centre_green(hazy, r) / centre_green(clear, r)
}

/// Optical depth along the central ray (from the eye, level, towards -Z) up to `reach`, by
/// quadrature of the density `density * factor` of the volume `v`.
fn optical_depth(v: &DrawVolume, reach: f64) -> f64 {
    let inverse = v.world.inverse();
    let size = v.world.determinant().abs().cbrt();
    let steps = 4000;
    let dt = reach / f64::from(steps);
    let sum: f64 = (0..steps)
        .map(|i| {
            let at = DVec3::new(0.0, EYE_Y, EYE_Z - (f64::from(i) + 0.5) * dt);
            let local = inverse.transform_point3(at);
            let inside = match v.params.shape {
                VolumeShape::Sphere => local.length_squared() <= 1.0,
                VolumeShape::Box => local.abs().max_element() <= 1.0,
            };
            if inside {
                f64::from(v.params.factor(local.to_array(), size))
            } else {
                0.0
            }
        })
        .sum();
    f64::from(v.params.density) * sum * dt
}

#[test]
fn no_volume_leaves_the_image_untouched() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(12.0, 2.0)];
    let reference = rig.shoot(&[], &objects);
    // Invalid volumes are dropped: still the very same image.
    let flat = volume_ahead(smoke(0.5), 5.0, DVec3::new(1.0, 0.0, 1.0));
    let thin = volume_ahead(smoke(0.0), 5.0, DVec3::splat(1.0));
    assert_eq!(
        changed_pixels(&reference, &rig.shoot(&[flat, thin], &objects)),
        0
    );
    // A valid one does something, and removing it brings the image back.
    let on = volume_ahead(smoke(0.5), 5.0, DVec3::splat(1.5));
    assert!(changed_pixels(&reference, &rig.shoot(&[on], &objects)) > 100);
    assert_eq!(changed_pixels(&reference, &rig.shoot(&[], &objects)), 0);
}

#[test]
fn an_absorbing_sphere_lets_through_the_exponential_of_its_chord() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(14.0, 3.0)];
    let clear = rig.shoot(&[], &objects);
    assert!(centre_green(&clear, 0) > 0.05, "the test needs a lit cube");
    let sphere = volume_ahead(smoke(0.3), 6.0, DVec3::splat(2.0));
    let got = kept(&clear, &rig.shoot(&[sphere], &objects), 0);
    // The central ray crosses the whole diameter: 4 units.
    let expected = (-0.3f64 * 4.0).exp();
    assert!((got - expected).abs() < 0.03, "{got:.3} vs {expected:.3}");
    // An ellipsoid stretched along the view is longer to cross.
    let long = volume_ahead(smoke(0.3), 6.0, DVec3::new(1.0, 1.0, 3.0));
    let got = kept(&clear, &rig.shoot(&[long], &objects), 0);
    let expected = (-0.3f64 * 6.0).exp();
    assert!((got - expected).abs() < 0.03, "{got:.3} vs {expected:.3}");
}

#[test]
fn a_box_is_crossed_face_to_face_and_the_pixels_off_the_axis_see_less() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(14.0, 6.0)];
    let clear = rig.shoot(&[], &objects);
    let params = VolumeParams {
        shape: VolumeShape::Box,
        ..smoke(0.25)
    };
    let slab = volume_ahead(params, 6.0, DVec3::new(2.0, 1.0, 1.5));
    let hazy = rig.shoot(&[slab], &objects);
    let got = kept(&clear, &hazy, 0);
    let expected = (-0.25f64 * 3.0).exp();
    assert!((got - expected).abs() < 0.03, "{got:.3} vs {expected:.3}");
    // A pixel well outside the box (to the right of its 2-unit half-width at 6 units) is clear.
    let (x, y) = (W - 4, H / 2);
    assert_eq!(pixel(&clear, x, y), pixel(&hazy, x, y));
}

#[test]
fn a_surface_inside_the_volume_stops_the_ray_and_so_does_the_camera_inside() {
    let Some(mut rig) = Rig::new() else { return };
    // The front face of the cube is 4 units away, inside a sphere centred 3 units away with a
    // radius of 2: the ray crosses from 1 to 4 and stops at the cube.
    let objects = [cube_ahead(4.0, 3.0)];
    let clear = rig.shoot(&[], &objects);
    let sphere = volume_ahead(smoke(0.4), 3.0, DVec3::splat(2.0));
    let got = kept(&clear, &rig.shoot(&[sphere], &objects), 0);
    let expected = (-0.4f64 * 3.0).exp();
    assert!((got - expected).abs() < 0.03, "{got:.3} vs {expected:.3}");
    // The cube in front of the volume hides it altogether.
    let behind = volume_ahead(smoke(0.4), 9.0, DVec3::splat(2.0));
    assert_eq!(
        changed_pixels(&clear, &rig.shoot(&[behind], &objects)),
        0,
        "a volume behind the first surface is not seen"
    );
    // Camera inside a big sphere: the ray leaves it 5 units on.
    let far = [cube_ahead(12.0, 3.0)];
    let clear = rig.shoot(&[], &far);
    let around = volume_ahead(smoke(0.1), 0.0, DVec3::splat(5.0));
    let got = kept(&clear, &rig.shoot(&[around], &far), 0);
    let expected = (-0.1f64 * 5.0).exp();
    assert!((got - expected).abs() < 0.03, "{got:.3} vs {expected:.3}");
}

#[test]
fn two_volumes_hide_what_both_hide() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(16.0, 3.0)];
    let clear = rig.shoot(&[], &objects);
    let near = volume_ahead(smoke(0.2), 4.0, DVec3::splat(1.5));
    let far = volume_ahead(smoke(0.35), 9.0, DVec3::splat(2.5));
    let got = kept(&clear, &rig.shoot(&[near, far], &objects), 0);
    let swapped = kept(&clear, &rig.shoot(&[far, near], &objects), 0);
    let expected = (-(0.2f64 * 3.0 + 0.35 * 5.0)).exp();
    assert!((got - expected).abs() < 0.03, "{got:.3} vs {expected:.3}");
    assert!(
        (got - swapped).abs() < 0.01,
        "the order of the list does not matter"
    );
}

#[test]
fn the_soft_edge_follows_the_cpu_factor() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(14.0, 3.0)];
    let clear = rig.shoot(&[], &objects);
    for (shape, edge) in [(VolumeShape::Sphere, 1.0), (VolumeShape::Box, 0.6)] {
        let v = volume_ahead(
            VolumeParams {
                shape,
                edge,
                ..smoke(0.25)
            },
            6.0,
            DVec3::splat(2.5),
        );
        let plain = (-0.25f64 * 5.0).exp();
        let expected = (-optical_depth(&v, 12.0)).exp();
        assert!((expected - plain).abs() > 0.1, "the edge must matter");
        let got = kept(&clear, &rig.shoot(&[v], &objects), 0);
        assert!(
            (got - expected).abs() < 0.03,
            "{shape:?}: {got:.3} vs {expected:.3}"
        );
    }
}

#[test]
fn the_noise_follows_the_cpu_factor() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(14.0, 3.0)];
    let clear = rig.shoot(&[], &objects);
    // A seed whose clouds change the optical depth along the central ray by a quarter or more.
    let (v, expected) = (0..64)
        .find_map(|seed| {
            let v = volume_ahead(
                VolumeParams {
                    noise: FogNoise {
                        amount: 1.0,
                        scale: 1.5,
                        octaves: 2,
                        seed,
                    },
                    ..smoke(0.45)
                },
                6.0,
                DVec3::splat(2.5),
            );
            let plain = 0.45 * 5.0;
            let tau = optical_depth(&v, 12.0);
            ((tau - plain).abs() > 0.25 * plain).then(|| (v, (-tau).exp()))
        })
        .expect("some seed has visible clouds on the axis");
    let got = kept(&clear, &rig.shoot(&[v], &objects), 1);
    // The 3 x 3 block is not exactly the axis, and the sampling is jittered: a looser bound.
    assert!((got - expected).abs() < 0.08, "{got:.3} vs {expected:.3}");
    let plain = (-0.45f64 * 5.0).exp();
    assert!(
        (got - plain).abs() > 0.03,
        "{got:.3} is the plain value {plain:.3}"
    );
    // The same settings give the same picture, the other seed another one.
    let again = rig.shoot(&[v], &objects);
    assert_eq!(again, rig.shoot(&[v], &objects));
    let mut other = v;
    other.params.noise.seed += 1;
    assert!(changed_pixels(&again, &rig.shoot(&[other], &objects)) > 50);
}

#[test]
fn a_dense_scattering_volume_shows_its_albedo_times_the_light() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = [cube_ahead(14.0, 3.0)];
    let world = empty_world();
    let light = lighting(&world);
    let glow = 1.0;
    let g = f64::from(space3d_spacekit::glow_anisotropy(glow));
    let l = DVec3::from_array(light.key_dir.map(f64::from)).normalize();
    let cos = l.dot(DVec3::NEG_Z);
    let phase = (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cos).powf(1.5);
    let albedo = 0.5;
    let v = volume_ahead(
        VolumeParams {
            density: 400.0,
            color: [albedo as f32; 3],
            glow,
            ..VolumeParams::default()
        },
        6.0,
        DVec3::splat(2.0),
    );
    let img = rig.shoot(&[v], &objects);
    let p = pixel(&img, W / 2, H / 2);
    for (c, &byte) in p.iter().take(3).enumerate() {
        let ambient = 0.5 * f64::from(light.ambient_down[c] + light.ambient_up[c]);
        let expected = albedo * (f64::from(light.key_color[c]) * phase + ambient);
        assert!(expected < 0.95, "the test needs an unclipped value");
        let got = to_linear(byte);
        assert!(
            (got - expected).abs() < 0.03,
            "channel {c}: {got:.3} vs {expected:.3}"
        );
    }
}
