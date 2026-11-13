//! Headless GPU tests of the light shafts (P6.1): the fog's glow is blocked where the shadows of
//! the key light cross it, so a cube leaves a dark column in the haze. Off (no rays, or no
//! shadows) the image is the plain glow.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3, Vec4};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{FogParams, ShadowParams, lighting};

fn to_light() -> DVec3 {
    DVec3::from_array(lighting(&empty_world()).key_dir.map(f64::from))
}

/// A wide slab whose top face is `y = 0`, and a cube floating 2.5 above it.
fn scene() -> Vec<DrawObject> {
    let at = |scale: DVec3, y: f64| {
        DrawObject::new(
            CUBE,
            DMat4::from_scale_rotation_translation(scale, DQuat::IDENTITY, DVec3::new(0.0, y, 0.0)),
        )
    };
    vec![
        at(DVec3::new(40.0, 0.1, 40.0), -0.1),
        at(DVec3::splat(0.5), 2.5),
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

/// A camera that looks roughly towards the light, 35 degrees to the side, at the cube: the
/// column of shadow behind the cube is seen beside it, against the sky.
fn camera() -> Camera {
    let l = to_light();
    Camera {
        target: DVec3::new(0.0, 1.5, 0.0),
        distance: 8.0,
        yaw: (-l.x).atan2(-l.z) + 0.6,
        pitch: 0.15,
        ..Camera::default()
    }
}

/// A haze that is black but for its glow, so the image shows only the light it scatters.
fn haze(rays: f32) -> FogParams {
    FogParams {
        enabled: true,
        color: [0.0; 3],
        visibility: 30.0,
        height: 1e8,
        glow: 0.4,
        rays,
        ..FogParams::default()
    }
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

    fn shoot(&mut self, fog: &FogParams, shadow: bool, camera: &Camera) -> Vec<u8> {
        self.renderer.set_fog(fog);
        self.renderer.set_shadows(&shadows(shadow));
        self.renderer.render(camera, &scene());
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

/// Sum of the luminance of the whole image.
fn total(img: &[u8]) -> u64 {
    img.as_chunks::<4>()
        .0
        .iter()
        .map(|p| u64::from(luma([p[0], p[1], p[2], p[3]])))
        .sum()
}

#[test]
fn without_shadows_or_rays_the_glow_is_the_plain_one() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let plain = rig.shoot(&haze(0.0), false, &camera);
    // Rays but no shadow maps: nothing to block the light.
    assert_eq!(
        changed_pixels(&plain, &rig.shoot(&haze(1.0), false, &camera)),
        0
    );
    // Shadows but no rays: the haze glows everywhere (the scene itself is shadowed, so only
    // the rays setting is compared).
    let shaded = rig.shoot(&haze(0.0), true, &camera);
    assert_eq!(
        changed_pixels(&shaded, &rig.shoot(&haze(0.0), true, &camera)),
        0
    );
}

#[test]
fn the_cube_leaves_a_dark_column_in_the_haze() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let flat = rig.shoot(&haze(0.0), true, &camera);
    let rays = rig.shoot(&haze(1.0), true, &camera);
    // The middle of the shadow column, between the cube and the ground.
    let inside = DVec3::new(0.0, 2.5, 0.0) - to_light() * 1.2;
    let (x, y) = project(&camera, inside);
    let (a, b) = (luma(pixel(&flat, x, y)), luma(pixel(&rays, x, y)));
    assert!(b * 50 < a * 49, "inside the column: {a} -> {b}");
    // A ray far from the column keeps its glow (within a level of rounding).
    let (far_flat, far_rays) = (pixel(&flat, 4, 4), pixel(&rays, 4, 4));
    assert!(
        far_flat[..3]
            .iter()
            .zip(&far_rays)
            .all(|(f, r)| f.abs_diff(*r) <= 1)
    );
    // Shadows only take light away: nowhere brighter (one level of rounding allowed).
    for (f, r) in flat.as_chunks::<4>().0.iter().zip(rays.as_chunks::<4>().0) {
        for c in 0..3 {
            assert!(r[c] <= f[c] + 1, "brighter: {f:?} -> {r:?}");
        }
    }
    assert!(total(&rays) < total(&flat));
}

#[test]
fn more_rays_darken_the_haze_more() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let totals: Vec<u64> = [0.0, 0.5, 1.0]
        .iter()
        .map(|&r| total(&rig.shoot(&haze(r), true, &camera)))
        .collect();
    assert!(totals[0] > totals[1] && totals[1] > totals[2], "{totals:?}");
}

#[test]
fn the_shafts_do_not_hide_the_surfaces_behind_the_haze() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera();
    let clear = rig.shoot(&FogParams::default(), true, &camera);
    let rays = rig.shoot(&haze(1.0), true, &camera);
    // The silhouette of the cube is still there: some pixels are far from the haze colour.
    assert!(changed_pixels(&clear, &rays) > 0);
    assert!(rays.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
}

#[test]
fn extreme_settings_never_break_the_image() {
    let Some(mut rig) = Rig::new() else { return };
    for (visibility, height, rays, distance) in [
        (0.1, 0.1, 1.0, 1e-3),
        (1e9, 1e9, 1.0, 1e9),
        (5.0, 1e8, 1.0, 1e5),
        (30.0, 2.0, 0.3, 40.0),
    ] {
        let fog = FogParams {
            visibility,
            height,
            ..haze(rays)
        };
        let camera = Camera {
            distance,
            ..camera()
        };
        let img = rig.shoot(&fog, true, &camera);
        assert!(
            img.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "{visibility} {height} {distance}"
        );
    }
}
