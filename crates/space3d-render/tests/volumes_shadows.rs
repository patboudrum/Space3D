//! Headless GPU tests of the shadows in the volumes of haze (viewport): with the shadows on, the
//! key light that reaches each step of the ray is cut by the haze itself (checked against a CPU
//! quadrature of the same integral) and by the objects (a cube leaves a dark column in the
//! haze); with the shadows off the image is the unshadowed one.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3, Vec4};
use space3d_render::{Camera, DrawObject, DrawVolume, ViewportRenderer};
use space3d_spacekit::{ShadowParams, VolumeParams, VolumeShape, glow_anisotropy, lighting};

fn to_light() -> DVec3 {
    DVec3::from_array(lighting(&empty_world()).key_dir.map(f64::from)).normalize()
}

fn shadows(enabled: bool) -> ShadowParams {
    ShadowParams {
        enabled,
        ..ShadowParams::default()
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

    fn shoot(
        &mut self,
        camera: &Camera,
        volume: &DrawVolume,
        objects: &[DrawObject],
        on: bool,
    ) -> Vec<u8> {
        self.renderer.set_volumes(&[*volume]);
        self.renderer.set_shadows(&shadows(on));
        self.renderer.render(camera, objects);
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

fn place(shape: VolumeShape, params: VolumeParams, scale: f64, centre: DVec3) -> DrawVolume {
    DrawVolume {
        params: VolumeParams { shape, ..params },
        world: DMat4::from_scale_rotation_translation(DVec3::splat(scale), DQuat::IDENTITY, centre),
    }
}

/// A scattering haze: white, no phase effect to speak of.
fn milky(density: f32) -> VolumeParams {
    VolumeParams {
        density,
        color: [0.8; 3],
        glow: 0.0,
        ..VolumeParams::default()
    }
}

#[test]
fn the_haze_shades_itself_like_the_cpu_integral() {
    let Some(mut rig) = Rig::new() else { return };
    // The camera looks straight down -Z at a sphere of radius 2.5, its centre 6 units ahead.
    let camera = Camera {
        target: DVec3::new(0.0, 2.0, 0.0),
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    };
    let (eye, centre, radius, density, albedo) = (
        DVec3::new(0.0, 2.0, 7.0),
        DVec3::new(0.0, 2.0, 1.0),
        2.5,
        0.6,
        0.8,
    );
    let v = place(VolumeShape::Sphere, milky(density as f32), radius, centre);
    let light = lighting(&empty_world());
    let l = to_light();
    let g = f64::from(glow_anisotropy(0.0));
    let phase = |cos: f64| (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cos).powf(1.5);
    let dir = DVec3::NEG_Z;
    // Midpoint rule over the chord, the light's optical depth in closed form for the sphere.
    let (t_in, t_out) = (6.0 - radius, 6.0 + radius);
    let steps = 4000;
    let dt = (t_out - t_in) / f64::from(steps);
    let mut expected = [0.0; 3];
    let mut expected_unshadowed = [0.0; 3];
    let mut trans = 1.0;
    for i in 0..steps {
        let x = eye + dir * (t_in + (f64::from(i) + 0.5) * dt);
        let local = (x - centre) / radius;
        let h = local.dot(l);
        let exit = (-h + (h * h - (local.length_squared() - 1.0)).max(0.0).sqrt()) * radius;
        let self_lit = (-density * exit).exp();
        let absorbed = 1.0 - (-density * dt).exp();
        for c in 0..3 {
            let ambient = 0.5 * f64::from(light.ambient_down[c] + light.ambient_up[c]);
            let key = f64::from(light.key_color[c]) * phase(dir.dot(l));
            expected[c] += albedo * trans * absorbed * (key * self_lit + ambient);
            expected_unshadowed[c] += albedo * trans * absorbed * (key + ambient);
        }
        trans *= 1.0 - absorbed;
    }
    let on = rig.shoot(&camera, &v, &[], true);
    let off = rig.shoot(&camera, &v, &[], false);
    let (p_on, p_off) = (pixel(&on, W / 2, H / 2), pixel(&off, W / 2, H / 2));
    for c in 0..3 {
        assert!(
            expected_unshadowed[c] < 0.95,
            "the test needs an unclipped value"
        );
        let (got_on, got_off) = (to_linear(p_on[c]), to_linear(p_off[c]));
        assert!(
            (got_on - expected[c]).abs() < 0.04,
            "channel {c}, shadows on: {got_on:.3} vs {:.3}",
            expected[c]
        );
        // Off: the haze is lit as a whole, the self-shadow is not there.
        assert!(
            (got_off - expected_unshadowed[c]).abs() < 0.04,
            "channel {c}, shadows off: {got_off:.3} vs {:.3}",
            expected_unshadowed[c]
        );
        assert!(
            expected_unshadowed[c] - expected[c] > 0.05,
            "the self-shadow must matter here"
        );
    }
}

/// A wide slab whose top face is `y = 0`, and a cube floating 2.5 above it.
fn scene(cube_x: f64) -> Vec<DrawObject> {
    let at = |scale: DVec3, p: DVec3| {
        DrawObject::new(
            CUBE,
            DMat4::from_scale_rotation_translation(scale, DQuat::IDENTITY, p),
        )
    };
    vec![
        at(DVec3::new(40.0, 0.1, 40.0), DVec3::new(0.0, -0.1, 0.0)),
        at(DVec3::splat(0.5), DVec3::new(cube_x, 2.5, 0.0)),
    ]
}

fn project(camera: &Camera, p: DVec3) -> (u32, u32) {
    let aspect = W as f32 / H as f32;
    let clip = camera.view_proj(aspect) * Vec4::from((camera.to_camera_relative(p), 1.0));
    let (x, y) = (clip.x / clip.w, clip.y / clip.w);
    assert!(clip.w > 0.0 && x.abs() < 1.0 && y.abs() < 1.0, "off screen");
    (
        ((x * 0.5 + 0.5) * W as f32) as u32,
        ((0.5 - y * 0.5) * H as f32) as u32,
    )
}

/// Looks roughly towards the light, 35 degrees to the side: the column of shadow behind the cube
/// is seen beside the cube.
fn side_camera() -> Camera {
    let l = to_light();
    Camera {
        target: DVec3::new(0.0, 1.5, 0.0),
        distance: 8.0,
        yaw: (-l.x).atan2(-l.z) + 0.6,
        pitch: 0.15,
        ..Camera::default()
    }
}

/// A box of haze around the column of shadow the cube casts, so that the column is a good part of
/// the ray's length through the haze.
fn column_haze() -> DrawVolume {
    let middle = DVec3::new(0.0, 2.5, 0.0) - to_light() * 1.2;
    place(VolumeShape::Box, milky(0.3), 2.0, middle)
}

#[test]
fn the_cube_leaves_a_dark_column_in_the_haze() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = side_camera();
    let v = column_haze();
    let with_cube = rig.shoot(&camera, &v, &scene(0.0), true);
    let cube_far_away = rig.shoot(&camera, &v, &scene(200.0), true);
    let inside = DVec3::new(0.0, 2.5, 0.0) - to_light() * 1.2;
    let (x, y) = project(&camera, inside);
    let (dark, bright) = (
        luma(pixel(&with_cube, x, y)),
        luma(pixel(&cube_far_away, x, y)),
    );
    assert!(
        dark * 10 < bright * 9,
        "inside the column: {bright} -> {dark}"
    );
    // Far from the column nothing changes (within a level of rounding).
    let (a, b) = (pixel(&with_cube, 4, 4), pixel(&cube_far_away, 4, 4));
    assert!(a[..3].iter().zip(&b).all(|(p, q)| p.abs_diff(*q) <= 1));
}

#[test]
fn with_the_shadows_off_the_cube_casts_nothing_on_the_haze() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = side_camera();
    let v = column_haze();
    let near = rig.shoot(&camera, &v, &scene(0.0), false);
    let far = rig.shoot(&camera, &v, &scene(200.0), false);
    let inside = DVec3::new(0.0, 2.5, 0.0) - to_light() * 1.2;
    let (x, y) = project(&camera, inside);
    assert_eq!(pixel(&near, x, y), pixel(&far, x, y));
}

#[test]
fn the_shadows_only_take_light_away() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = side_camera();
    let v = column_haze();
    let on = rig.shoot(&camera, &v, &scene(0.0), true);
    let off = rig.shoot(&camera, &v, &scene(0.0), false);
    // The haze's pixels never get brighter (the scene itself is shadowed too, which also only
    // darkens). Two levels of rounding and jitter are allowed.
    for (a, b) in on.as_chunks::<4>().0.iter().zip(off.as_chunks::<4>().0) {
        for c in 0..3 {
            assert!(a[c] <= b[c] + 2, "brighter: {b:?} -> {a:?}");
        }
    }
    assert!(changed_pixels(&on, &off) > 100);
}

#[test]
fn a_noisy_soft_haze_renders_deterministically_with_shadows() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = side_camera();
    let mut params = milky(0.3);
    params.edge = 0.5;
    params.noise.amount = 0.8;
    let v = place(VolumeShape::Sphere, params, 5.0, DVec3::new(0.0, 3.0, 0.0));
    let a = rig.shoot(&camera, &v, &scene(0.0), true);
    assert_eq!(a, rig.shoot(&camera, &v, &scene(0.0), true));
    assert!(a.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
}
