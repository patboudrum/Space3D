//! Headless GPU tests of the temporal anti-aliasing (P6.3): smoother edges, no drift, no
//! flicker once settled, no trail, and the grain of the other screen-space passes calmed.

mod common;

use common::post_rig::*;
use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject};
use space3d_spacekit::{AoParams, FogParams, LensParams, PostParams};

/// The distinct values along the silhouette of the lamp: pixels that are neither the background
/// nor the lamp itself.
fn edge_pixels(img: &[u8], bg: u32, fill: u32) -> usize {
    img.chunks(4)
        .map(|p| luma([p[0], p[1], p[2], 0]))
        .filter(|&l| l.abs_diff(bg) > 6 && l.abs_diff(fill) > 6)
        .count()
}

/// Centre of mass of what is brighter than the background, in pixels.
fn centroid(img: &[u8], bg: u32) -> [f64; 2] {
    let (mut sum, mut x, mut y) = (0.0, 0.0, 0.0);
    for i in 0..W * H {
        let l = f64::from(luma(pixel(img, i % W, i / W)).abs_diff(bg));
        sum += l;
        x += l * f64::from(i % W);
        y += l * f64::from(i / W);
    }
    [x / sum, y / sum]
}

#[test]
fn the_taa_smooths_edges_without_moving_the_picture() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let plain = rig.shoot(&PostParams::default(), 1, &cam(), &lamp());
    let settled = rig.shoot(&taa(), 40, &cam(), &lamp());
    let (bg, fill) = (luma(pixel(&plain, 2, 2)), luma(pixel(&plain, W / 2, H / 2)));
    assert!(fill > bg + 300, "the lamp must stand out ({fill} vs {bg})");
    let (before, after) = (
        edge_pixels(&plain, bg, fill),
        edge_pixels(&settled, bg, fill),
    );
    assert!(
        after > before + 5,
        "edges: {before} -> {after} intermediate pixels"
    );
    let (a, b) = (centroid(&plain, bg), centroid(&settled, bg));
    assert!(
        (a[0] - b[0]).abs() < 0.3 && (a[1] - b[1]).abs() < 0.3,
        "{a:?} vs {b:?}"
    );
}

#[test]
fn a_settled_picture_does_not_flicker() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let objects = lamp();
    let mut last = rig.shoot(&taa(), 30, &cam(), &objects);
    for _ in 0..8 {
        let next = rig.shoot(&taa(), 1, &cam(), &objects);
        assert!(
            mean_diff(&last, &next) < 0.15,
            "{}",
            mean_diff(&last, &next)
        );
        assert!(max_diff(&last, &next) < 40, "{}", max_diff(&last, &next));
        last = next;
    }
}

#[test]
fn what_disappears_leaves_no_trail_and_what_appears_shows_at_once() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let empty = rig.shoot(&PostParams::default(), 1, &cam(), &[]);
    let lit = rig.shoot(&PostParams::default(), 1, &cam(), &lamp());
    rig.shoot(&taa(), 30, &cam(), &lamp());
    let gone = rig.shoot(&taa(), 1, &cam(), &[]);
    assert!(
        mean_diff(&gone, &empty) < 1.0,
        "trail: {}",
        mean_diff(&gone, &empty)
    );
    // The history is the empty scene; the lamp appears in one frame (its inside is not blended).
    let appeared = rig.shoot(&taa(), 1, &cam(), &lamp());
    let (a, b) = (pixel(&appeared, W / 2, H / 2), pixel(&lit, W / 2, H / 2));
    assert!(luma(a).abs_diff(luma(b)) < 12, "{a:?} vs {b:?}");
}

#[test]
fn a_moving_camera_keeps_up_with_the_scene() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let objects = lamp();
    let settled = rig.shoot(&taa(), 20, &cam(), &objects);
    // What the TAA changes of a still picture (smoother edges): the baseline of the comparison.
    let still = mean_diff(
        &settled,
        &rig.shoot(&PostParams::default(), 1, &cam(), &objects),
    );
    let mut moved = cam();
    for _ in 0..6 {
        moved.orbit(2.0, 0.0);
        rig.shoot(&taa(), 1, &moved, &objects);
    }
    let blended = rig.shoot(&taa(), 1, &moved, &objects);
    let plain = rig.shoot(&PostParams::default(), 1, &moved, &objects);
    // Moving, the history is reprojected: the picture stays close to the un-smoothed one, a
    // little further than a still one (the blur of resampling), not smeared along the motion.
    let moving = mean_diff(&blended, &plain);
    assert!(moving < still + 3.0, "{moving} vs {still} when still");
    // And no ghost: hardly any pixel is far from the un-smoothed picture.
    let far = blended
        .chunks(4)
        .zip(plain.chunks(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 80))
        .count();
    assert!(
        far < (W * H) as usize / 200,
        "{far} pixels are far from the plain picture"
    );
}

#[test]
fn a_planet_impostor_is_not_shifted_by_the_jitter() {
    use space3d_spacekit::{PlanetKind, PlanetParams};
    let Some(mut rig) = Rig::new() else { return };
    let planet = PlanetParams {
        atmosphere: 0.0,
        clouds: 0.0,
        city_lights: 0.0,
        ..PlanetParams::new(PlanetKind::Gas, 3)
    };
    let objects = [DrawObject {
        planet: Some(planet),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(DVec3::new(0.0, 1.5, 0.0))
                * DMat4::from_scale(DVec3::splat(1.5)),
        )
    }];
    let plain = rig.shoot(&PostParams::default(), 1, &cam(), &objects);
    let settled = rig.shoot(&taa(), 40, &cam(), &objects);
    let bg = luma(pixel(&plain, 2, 2));
    let (a, b) = (centroid(&plain, bg), centroid(&settled, bg));
    assert!(
        (a[0] - b[0]).abs() < 0.3 && (a[1] - b[1]).abs() < 0.3,
        "{a:?} vs {b:?}"
    );
}

#[test]
fn the_taa_calms_the_grain_of_the_occlusion() {
    let Some(mut rig) = Rig::new() else { return };
    let slab_and_cube = [
        DrawObject::new(
            CUBE,
            DMat4::from_scale_rotation_translation(
                DVec3::new(40.0, 0.1, 40.0),
                DQuat::IDENTITY,
                DVec3::new(0.0, -0.1, 0.0),
            ),
        ),
        DrawObject::new(CUBE, DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0))),
    ];
    let ao = AoParams {
        enabled: true,
        intensity: 2.0,
        ..AoParams::default()
    };
    rig.renderer.set_ao(&ao);
    let camera = Camera {
        target: DVec3::new(0.0, 0.3, 0.0),
        distance: 4.0,
        pitch: 0.9,
        ..Camera::default()
    };
    // Roughness of the slab in front of the cube: distance of each pixel to the mean of its
    // neighbours, where the occlusion fades out.
    let rough = |img: &[u8]| -> f64 {
        let l = |x: u32, y: u32| f64::from(luma(pixel(img, x, y)));
        let mut sum = 0.0;
        for y in H * 2 / 3..H - 2 {
            for x in 2..W - 2 {
                let around = (l(x - 1, y) + l(x + 1, y) + l(x, y - 1) + l(x, y + 1)) / 4.0;
                sum += (l(x, y) - around).abs();
            }
        }
        sum
    };
    let raw = rig.shoot(&PostParams::default(), 1, &camera, &slab_and_cube);
    let settled = rig.shoot(&taa(), 40, &camera, &slab_and_cube);
    assert!(
        rough(&settled) < rough(&raw) * 0.8,
        "{} vs {}",
        rough(&settled),
        rough(&raw)
    );
}

#[test]
fn the_taa_works_with_the_other_screen_space_passes() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 3.0);
    rig.renderer.set_ao(&AoParams {
        enabled: true,
        ..AoParams::default()
    });
    rig.renderer.set_fog(&FogParams {
        enabled: true,
        ..FogParams::default()
    });
    rig.renderer.set_lens(&LensParams {
        dof: true,
        ..LensParams::default()
    });
    let post = PostParams {
        bloom: true,
        ..taa()
    };
    let img = rig.shoot(&post, 12, &cam(), &lamp());
    assert!(img.chunks(4).all(|p| p[3] == 255), "no transparent pixel");
    assert!(total(&img) > 0);
}
