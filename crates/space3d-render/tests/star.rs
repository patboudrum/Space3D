//! Headless GPU tests of stars and their lens flares: a hot star is blue and a cool one red, the
//! ghosts land where the CPU reference says, things in front of a star hide its flare and things
//! behind it do not, and a flare of 0 draws nothing beyond the glow.

mod common;

use common::*;
use glam::{DMat4, DVec3, Vec4};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{StarKind, StarParams, flare_ghosts};

const SW: u32 = 256;
const SH: u32 = 192;

fn setup() -> Option<(wgpu::Device, wgpu::Queue)> {
    let found = device();
    if found.is_none() {
        eprintln!("no GPU adapter available; skipping");
    }
    found
}

fn camera() -> Camera {
    Camera {
        target: DVec3::ZERO,
        distance: 10.0,
        yaw: 0.0,
        pitch: 0.0,
        ..Camera::default()
    }
}

/// World position that lands at `ndc` on the screen, `depth` in front of the camera.
fn at(camera: &Camera, ndc: [f64; 2], depth: f64) -> DVec3 {
    let (right, up, forward) = camera.basis_f64();
    let tan = (camera.fov_y * 0.5).tan();
    let aspect = f64::from(SW) / f64::from(SH);
    camera.eye()
        + forward * depth
        + right * (ndc[0] * tan * aspect * depth)
        + up * (ndc[1] * tan * depth)
}

/// Where a world point lands on the screen, in pixels (y down).
fn pixel_of(camera: &Camera, p: DVec3) -> [f32; 2] {
    let clip =
        camera.view_proj(SW as f32 / SH as f32) * Vec4::from((camera.to_camera_relative(p), 1.0));
    [
        (clip.x / clip.w * 0.5 + 0.5) * SW as f32,
        (0.5 - clip.y / clip.w * 0.5) * SH as f32,
    ]
}

/// A star with only the features under test switched on.
fn star(f: impl FnOnce(&mut StarParams)) -> StarParams {
    let mut s = StarParams {
        corona: 0.0,
        flare: 0.0,
        ghosts: 0,
        streaks: 0,
        halo: 0.0,
        dispersion: 0.0,
        ..StarParams::new(StarKind::Sun, 5)
    };
    f(&mut s);
    s
}

/// Radius of the stars of these tests: small, so the ghosts do not hide in its saturated disc.
const RADIUS: f64 = 0.3;

fn star_object(star: StarParams, at: DVec3) -> DrawObject {
    DrawObject {
        star: Some(star),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(at) * DMat4::from_scale(DVec3::splat(RADIUS)),
        )
    }
}

fn cube_object(at: DVec3, half: f64) -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_translation(at) * DMat4::from_scale(DVec3::splat(half)),
    )
}

struct Shot {
    gpu: (wgpu::Device, wgpu::Queue),
    renderer: ViewportRenderer,
}

impl Shot {
    fn new() -> Option<Self> {
        let gpu = setup()?;
        let mut renderer = renderer_with_cube(&gpu.0, &gpu.1);
        renderer.resize([SW, SH]);
        Some(Self { gpu, renderer })
    }

    fn render(&mut self, camera: &Camera, objects: &[DrawObject]) -> Vec<u8> {
        self.renderer.render(camera, objects);
        let texture = self.renderer.color_texture().expect("target");
        read_rgba_sized(&self.gpu.0, &self.gpu.1, texture, SW, SH)
    }
}

fn px(img: &[u8], x: i32, y: i32) -> [u8; 3] {
    let i =
        ((y.clamp(0, SH as i32 - 1) as u32 * SW + x.clamp(0, SW as i32 - 1) as u32) * 4) as usize;
    [img[i], img[i + 1], img[i + 2]]
}

fn diff_at(a: &[u8], b: &[u8], x: i32, y: i32) -> u32 {
    let (p, q) = (px(a, x, y), px(b, x, y));
    (0..3).map(|k| u32::from(p[k].abs_diff(q[k]))).sum()
}

/// Pixels (with their position) where two images differ by more than `threshold`.
fn changed(a: &[u8], b: &[u8], threshold: u32) -> Vec<(i32, i32)> {
    (0..SH as i32)
        .flat_map(|y| (0..SW as i32).map(move |x| (x, y)))
        .filter(|&(x, y)| diff_at(a, b, x, y) > threshold)
        .collect()
}

fn total_added(a: &[u8], b: &[u8]) -> u64 {
    a.iter()
        .zip(b)
        .map(|(p, q)| u64::from(p.abs_diff(*q)))
        .sum()
}

#[test]
fn a_star_is_bright_and_its_temperature_tints_it() {
    let Some(mut shot) = Shot::new() else { return };
    let cam = camera();
    let mut centre = |t: f32| {
        let img = shot.render(
            &cam,
            &[star_object(star(|s| s.temperature = t), DVec3::ZERO)],
        );
        px(&img, SW as i32 / 2, SH as i32 / 2)
    };
    let (cool, sun, hot) = (centre(2500.0), centre(5800.0), centre(30000.0));
    let empty = shot.render(&cam, &[]);
    assert!(px(&empty, 128, 96)[0] < 30, "the background is dark");
    assert!(
        cool[0] > 150 && u16::from(cool[0]) > u16::from(cool[2]) + 40,
        "cool = red: {cool:?}"
    );
    assert!(
        sun.iter().all(|&c| c > 150),
        "the sun is nearly white: {sun:?}"
    );
    assert!(
        u16::from(hot[2]) > u16::from(hot[0]) + 10,
        "hot = blue: {hot:?}"
    );
}

#[test]
fn a_flare_of_zero_draws_only_the_glow() {
    let Some(mut shot) = Shot::new() else { return };
    let cam = camera();
    let at = at(&cam, [0.4, 0.25], 10.0);
    let plain = shot.render(&cam, &[star_object(star(|_| {}), at)]);
    let silent = shot.render(
        &cam,
        &[star_object(
            star(|s| (s.ghosts, s.streaks, s.halo) = (8, 4, 1.0)),
            at,
        )],
    );
    assert_eq!(
        plain, silent,
        "with flare 0, ghosts, spikes and ring are not drawn"
    );
    let loud = shot.render(
        &cam,
        &[star_object(star(|s| (s.flare, s.ghosts) = (0.8, 4)), at)],
    );
    assert_ne!(plain, loud);
    let again = shot.render(
        &cam,
        &[star_object(star(|s| (s.flare, s.ghosts) = (0.8, 4)), at)],
    );
    assert_eq!(loud, again, "deterministic");
}

#[test]
fn ghosts_land_where_the_cpu_reference_says() {
    let Some(mut shot) = Shot::new() else { return };
    let cam = camera();
    let ndc = [0.4, 0.25];
    let position = at(&cam, ndc, 10.0);
    let base = shot.render(&cam, &[star_object(star(|s| s.flare = 1.0), position)]);
    let with = star(|s| (s.flare, s.ghosts) = (1.0, 4));
    let img = shot.render(&cam, &[star_object(with, position)]);

    let ghosts = flare_ghosts(&with);
    assert_eq!(ghosts.len(), 4);
    let half_height = SH as f32 / 2.0;
    let boxes: Vec<([f32; 2], f32)> = ghosts
        .iter()
        .map(|g| {
            let x = ndc[0] as f32 * g.scale;
            let y = ndc[1] as f32 * g.scale;
            (
                [(x * 0.5 + 0.5) * SW as f32, (0.5 - y * 0.5) * SH as f32],
                g.size * half_height,
            )
        })
        .collect();
    // A ghost over the (white) star disc cannot add light there: check the others.
    let star_px = pixel_of(&cam, position);
    let star_radius = (RADIUS / (10.0 * (cam.fov_y * 0.5).tan())) as f32 * half_height;
    let mut checked = 0;
    for (i, (centre, size)) in boxes.iter().enumerate() {
        let apart = ((centre[0] - star_px[0]).powi(2) + (centre[1] - star_px[1]).powi(2)).sqrt();
        if apart < star_radius + size + 2.0 {
            continue;
        }
        checked += 1;
        let added = diff_at(&img, &base, centre[0] as i32, centre[1] as i32);
        assert!(added > 8, "ghost {i} at {centre:?} adds only {added}");
    }
    assert!(checked >= 2, "only {checked} ghosts away from the star");
    // Everything that changed is inside one ghost's square (2 px of margin).
    let moved = changed(&img, &base, 2);
    assert!(moved.len() > 40, "ghosts are visible: {}", moved.len());
    for (x, y) in moved {
        let inside = boxes.iter().any(|(c, r)| {
            (x as f32 + 0.5 - c[0]).abs() <= r + 2.0 && (y as f32 + 0.5 - c[1]).abs() <= r + 2.0
        });
        assert!(inside, "stray light at ({x}, {y})");
    }
}

#[test]
fn spikes_and_ring_reach_beyond_the_star() {
    let Some(mut shot) = Shot::new() else { return };
    let cam = camera();
    let position = at(&cam, [0.0, 0.0], 10.0);
    let centre = pixel_of(&cam, position);
    let base = shot.render(&cam, &[star_object(star(|s| s.flare = 1.0), position)]);
    let far_pixels = |img: &[u8], min: f32| {
        changed(img, &base, 6)
            .into_iter()
            .filter(|&(x, y)| {
                ((x as f32 - centre[0]).powi(2) + (y as f32 - centre[1]).powi(2)).sqrt() > min
            })
            .count()
    };

    let spikes = |len: f32| star(|s| (s.flare, s.streaks, s.streak_length) = (1.0, 2, len));
    let short = shot.render(&cam, &[star_object(spikes(0.1), position)]);
    let long = shot.render(&cam, &[star_object(spikes(1.0), position)]);
    let (n_short, n_long) = (far_pixels(&short, 50.0), far_pixels(&long, 50.0));
    assert!(
        n_long > n_short + 15,
        "longer spikes reach farther: {n_short} -> {n_long}"
    );

    // The ring is a circle around the star: nothing well inside or well outside it.
    let ring = shot.render(
        &cam,
        &[star_object(
            star(|s| (s.flare, s.halo) = (1.0, 1.0)),
            position,
        )],
    );
    let r_star = (RADIUS / (10.0 * (cam.fov_y * 0.5).tan())) as f32;
    let radius = (0.3 + 2.0 * r_star) * SH as f32 / 2.0;
    let moved = changed(&ring, &base, 6);
    assert!(moved.len() > 60, "the ring is visible: {}", moved.len());
    for (x, y) in moved {
        let d = ((x as f32 - centre[0]).powi(2) + (y as f32 - centre[1]).powi(2)).sqrt();
        assert!(
            (d - radius).abs() < radius * 0.2,
            "ring pixel at distance {d}, ring {radius}"
        );
    }
}

#[test]
fn what_is_in_front_hides_the_flare_and_what_is_behind_does_not() {
    let Some(mut shot) = Shot::new() else { return };
    let cam = camera();
    let ndc = [0.4, 0.25];
    let position = at(&cam, ndc, 10.0);
    let lit = star(|s| (s.flare, s.ghosts, s.streaks, s.halo) = (1.0, 4, 2, 0.6));
    let quiet = star(|s| s.flare = 0.0);
    let flare_light = |shot: &mut Shot, occluder: Option<DrawObject>| {
        let mut with = vec![star_object(lit, position)];
        let mut without = vec![star_object(quiet, position)];
        for list in [&mut with, &mut without] {
            list.extend(occluder.clone());
        }
        let (a, b) = (shot.render(&cam, &with), shot.render(&cam, &without));
        total_added(&a, &b)
    };
    let open = flare_light(&mut shot, None);
    assert!(open > 2000, "an open star flares: {open}");

    let in_front = cube_object(at(&cam, ndc, 5.0), 2.0);
    assert_eq!(
        flare_light(&mut shot, Some(in_front)),
        0,
        "hidden star, no flare"
    );

    let behind = cube_object(at(&cam, ndc, 25.0), 2.0);
    let behind_light = flare_light(&mut shot, Some(behind));
    assert!(
        behind_light * 10 >= open * 9,
        "a star in front of a wall keeps its flare: {behind_light} vs {open}"
    );
}

#[test]
fn the_glow_is_cut_where_something_nearer_covers_it() {
    let Some(mut shot) = Shot::new() else { return };
    let cam = camera();
    let position = at(&cam, [0.0, 0.0], 10.0);
    let wall = cube_object(at(&cam, [0.0, 0.0], 5.0), 2.0);
    let with = shot.render(
        &cam,
        &[
            wall.clone(),
            star_object(star(|s| s.corona = 1.0), position),
        ],
    );
    let without = shot.render(&cam, &[wall]);
    let (cx, cy) = (SW as i32 / 2, SH as i32 / 2);
    for (dx, dy) in [(0, 0), (8, 0), (-8, 5), (0, -9)] {
        assert_eq!(
            px(&with, cx + dx, cy + dy),
            px(&without, cx + dx, cy + dy),
            "the wall stays in front of the star at ({dx}, {dy})"
        );
    }
    // Away from the wall the glow is there.
    let open = shot.render(&cam, &[star_object(star(|s| s.corona = 1.0), position)]);
    let dark = shot.render(&cam, &[]);
    assert!(
        diff_at(&open, &dark, cx + 70, cy) > 10,
        "the glow reaches 70 px"
    );
}

#[test]
fn a_star_behind_the_camera_or_off_screen_draws_nothing_and_does_not_fail() {
    let Some(mut shot) = Shot::new() else { return };
    let cam = camera();
    let (_, _, forward) = cam.basis_f64();
    let flaring =
        star(|s| (s.flare, s.ghosts, s.streaks, s.halo, s.corona) = (1.0, 8, 4, 1.0, 1.0));
    let dark = shot.render(&cam, &[]);
    let behind = shot.render(&cam, &[star_object(flaring, cam.eye() - forward * 30.0)]);
    assert_eq!(dark, behind, "behind the camera");
    let far_off = shot.render(&cam, &[star_object(flaring, at(&cam, [40.0, 40.0], 10.0))]);
    assert!(
        total_added(&dark, &far_off) < 40_000,
        "far off-screen: no blaze"
    );
    // Camera inside the star: the screen fills, nothing panics.
    let inside = shot.render(&cam, &[star_object(flaring, cam.eye())]);
    assert_eq!(inside.len(), dark.len());
}
