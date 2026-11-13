//! Headless GPU tests of the cascaded shadows (P6.1): off = untouched image, a cube darkens the
//! ground where its shadow must fall (worked out from the light direction and the camera), far
//! from the origin too, from casters outside the view and from instances, and extreme settings
//! never break the image.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3, Quat, Vec3, Vec4};
use space3d_render::{Camera, DrawObject, ViewportRenderer};
use space3d_spacekit::{ShadowParams, lighting};

/// A thin, wide slab whose top face is the plane `y = 0`, centred on `centre` (xz).
fn ground(centre: DVec3) -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::new(40.0, 0.1, 40.0),
            DQuat::IDENTITY,
            centre + DVec3::new(0.0, -0.1, 0.0),
        ),
    )
}

/// A cube of half-size `half` centred at `at`.
fn cube(at: DVec3, half: f64) -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(DVec3::splat(half), DQuat::IDENTITY, at),
    )
}

fn to_light() -> DVec3 {
    DVec3::from_array(lighting(&empty_world()).key_dir.map(f64::from))
}

/// Where the shadow of the point `p` lands on the ground (`y = 0`).
fn on_ground(p: DVec3) -> DVec3 {
    p - to_light() * (p.y / to_light().y)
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
        shadows: &ShadowParams,
        camera: &Camera,
        objects: &[DrawObject],
    ) -> Vec<u8> {
        self.renderer.set_shadows(shadows);
        self.renderer.render(camera, objects);
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

fn on() -> ShadowParams {
    ShadowParams {
        enabled: true,
        ..ShadowParams::default()
    }
}

/// The default camera looking at the origin region, shifted by `offset` (a far-away scene).
fn camera_at(offset: DVec3) -> Camera {
    let base = Camera::default();
    Camera {
        target: base.target + offset,
        ..base
    }
}

/// Ground slab plus a cube floating 2.5 above it, everything moved by `offset`.
fn scene(offset: DVec3) -> Vec<DrawObject> {
    vec![
        ground(offset),
        cube(offset + DVec3::new(0.0, 2.5, 0.0), 0.5),
    ]
}

fn lum(img: &[u8], (x, y): (u32, u32)) -> u32 {
    luma(pixel(img, x, y))
}

#[test]
fn shadows_off_leave_the_image_untouched() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    let objects = scene(DVec3::ZERO);
    let reference = rig.shoot(&ShadowParams::default(), &camera, &objects);
    // Any settings, but switched off: the very same image.
    let off = ShadowParams {
        enabled: false,
        resolution: 4096,
        strength: 0.3,
        ..ShadowParams::default()
    };
    assert_eq!(
        changed_pixels(&reference, &rig.shoot(&off, &camera, &objects)),
        0
    );
    assert!(changed_pixels(&reference, &rig.shoot(&on(), &camera, &objects)) > 50);
    // And switching them off again restores it exactly.
    assert_eq!(
        changed_pixels(
            &reference,
            &rig.shoot(&ShadowParams::default(), &camera, &objects)
        ),
        0
    );
}

#[test]
fn the_ground_is_dark_where_the_cube_shadow_falls_and_lit_elsewhere() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    let objects = scene(DVec3::ZERO);
    let lit = rig.shoot(&ShadowParams::default(), &camera, &objects);
    let shaded = rig.shoot(&on(), &camera, &objects);

    let inside = project(&camera, on_ground(DVec3::new(0.0, 2.5, 0.0))).expect("on screen");
    assert!(
        lum(&shaded, inside) * 10 < lum(&lit, inside) * 6,
        "under the cube: {} -> {}",
        lum(&lit, inside),
        lum(&shaded, inside)
    );
    // Ground well away from the shadow keeps its light exactly.
    let away = project(&camera, DVec3::new(2.0, 0.0, -2.0)).expect("on screen");
    assert_eq!(pixel(&lit, away.0, away.1), pixel(&shaded, away.0, away.1));
}

#[test]
fn strength_scales_the_darkness_and_zero_removes_it() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    let objects = scene(DVec3::ZERO);
    let lit = rig.shoot(&ShadowParams::default(), &camera, &objects);
    let at = project(&camera, on_ground(DVec3::new(0.0, 2.5, 0.0))).unwrap();
    let mut previous = lum(&lit, at) + 1;
    for strength in [0.25, 0.5, 1.0] {
        let img = rig.shoot(&ShadowParams { strength, ..on() }, &camera, &objects);
        assert!(lum(&img, at) < previous, "strength {strength}");
        previous = lum(&img, at);
    }
    let none = rig.shoot(
        &ShadowParams {
            strength: 0.0,
            ..on()
        },
        &camera,
        &objects,
    );
    assert_eq!(changed_pixels(&lit, &none), 0);
}

#[test]
fn the_shadow_is_there_a_hundred_million_units_from_the_origin() {
    let Some(mut rig) = Rig::new() else { return };
    let offset = DVec3::new(1.0e8, 0.0, -1.0e8);
    let camera = camera_at(offset);
    let objects = scene(offset);
    let lit = rig.shoot(&ShadowParams::default(), &camera, &objects);
    let shaded = rig.shoot(&on(), &camera, &objects);
    let inside =
        project(&camera, on_ground(offset + DVec3::new(0.0, 2.5, 0.0))).expect("on screen");
    assert!(lum(&shaded, inside) * 10 < lum(&lit, inside) * 6);
    // The shadow is as dark as at the origin, to within the f32 noise of the far placement
    // (the picture as a whole differs: the world grid is not the same that far out).
    let near = rig.shoot(&on(), &camera_at(DVec3::ZERO), &scene(DVec3::ZERO));
    let here = project(
        &camera_at(DVec3::ZERO),
        on_ground(DVec3::new(0.0, 2.5, 0.0)),
    )
    .unwrap();
    let (a, b) = (lum(&near, here), lum(&shaded, inside));
    assert!(a.abs_diff(b) * 10 <= a.max(b), "{a} vs {b}");
}

#[test]
fn a_tall_caster_out_of_view_still_shadows_the_ground() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    // 40 units above the ground, far outside the picture, its shadow falls on the origin.
    let tower = cube(to_light() * (40.0 / to_light().y), 1.0);
    assert!(project(&camera, tower.world.w_axis.truncate()).is_none());
    let objects = [ground(DVec3::ZERO), tower];
    let lit = rig.shoot(&ShadowParams::default(), &camera, &objects);
    let shaded = rig.shoot(&on(), &camera, &objects);
    let at = project(&camera, DVec3::ZERO).expect("on screen");
    assert!(
        lum(&shaded, at) * 10 < lum(&lit, at) * 6,
        "{} -> {}",
        lum(&lit, at),
        lum(&shaded, at)
    );
}

#[test]
fn instanced_casters_shadow_too() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    let batches = [batch(
        vec![level(CUBE, 0.0)],
        vec![instance(
            DVec3::new(0.0, 2.5, 0.0),
            Quat::IDENTITY,
            Vec3::splat(0.5),
        )],
    )];
    let objects = [ground(DVec3::ZERO)];
    let shoot = |rig: &mut Rig, shadows: &ShadowParams| {
        rig.renderer.set_shadows(shadows);
        rig.renderer.render_instanced(&camera, &objects, &batches);
        read_rgba(
            &rig.device,
            &rig.queue,
            rig.renderer.color_texture().unwrap(),
        )
    };
    let lit = shoot(&mut rig, &ShadowParams::default());
    let shaded = shoot(&mut rig, &on());
    let at = project(&camera, on_ground(DVec3::new(0.0, 2.5, 0.0))).unwrap();
    assert!(
        lum(&shaded, at) * 10 < lum(&lit, at) * 6,
        "{} -> {}",
        lum(&lit, at),
        lum(&shaded, at)
    );
}

#[test]
fn a_far_cascade_shadows_distant_ground() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    // A 3-unit cube 20 units away from the target: only a far cascade covers it.
    let spot = DVec3::new(-14.0, 0.0, -14.0);
    let objects = [
        ground(DVec3::ZERO),
        cube(spot + DVec3::new(0.0, 3.0, 0.0), 1.5),
    ];
    let params = ShadowParams {
        distance: 80.0,
        ..on()
    };
    let lit = rig.shoot(&ShadowParams::default(), &camera, &objects);
    let shaded = rig.shoot(&params, &camera, &objects);
    let at = project(&camera, on_ground(spot + DVec3::new(0.0, 3.0, 0.0))).expect("on screen");
    assert!(
        lum(&shaded, at) * 10 < lum(&lit, at) * 7,
        "{} -> {}",
        lum(&lit, at),
        lum(&shaded, at)
    );
}

#[test]
fn a_softer_edge_has_more_in_between_pixels() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    let objects = scene(DVec3::ZERO);
    // Coarse maps make the edge wide enough to see at this image size.
    let coarse = ShadowParams {
        resolution: 512,
        cascades: 1,
        distance: 14.0,
        ..on()
    };
    let lit = rig.shoot(&ShadowParams::default(), &camera, &objects);
    let dark = rig.shoot(
        &ShadowParams {
            strength: 1.0,
            softness: 0.0,
            ..coarse
        },
        &camera,
        &objects,
    );
    let soft = rig.shoot(
        &ShadowParams {
            softness: 1.0,
            ..coarse
        },
        &camera,
        &objects,
    );
    let between = |img: &[u8]| {
        (0..W * H)
            .filter(|&i| {
                let (x, y) = (i % W, i / W);
                let (l, s) = (luma(pixel(&lit, x, y)), luma(pixel(img, x, y)));
                l > 0 && s * 10 > l * 3 && s * 10 < l * 9
            })
            .count()
    };
    assert!(
        between(&soft) > between(&dark),
        "{} vs {}",
        between(&soft),
        between(&dark)
    );
}

#[test]
fn extreme_settings_never_blank_or_break_the_image() {
    let Some(mut rig) = Rig::new() else { return };
    let objects = scene(DVec3::ZERO);
    for resolution in [512, 4096] {
        for cascades in [1, 4] {
            for distance in [0.0, 0.1, 1e9] {
                for camera in [
                    camera_at(DVec3::ZERO),
                    Camera {
                        distance: 1e-3,
                        ..camera_at(DVec3::ZERO)
                    },
                    Camera {
                        distance: 1e9,
                        ..camera_at(DVec3::ZERO)
                    },
                ] {
                    let params = ShadowParams {
                        resolution,
                        cascades,
                        distance,
                        bias: 4.0,
                        softness: 1.0,
                        ..on()
                    };
                    let img = rig.shoot(&params, &camera, &objects);
                    assert!(
                        (0..W * H).all(|i| pixel(&img, i % W, i / W)[3] == 255),
                        "{resolution} {cascades} {distance}"
                    );
                }
            }
        }
    }
}

#[test]
fn an_invalid_setting_is_ignored() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    let objects = scene(DVec3::ZERO);
    let reference = rig.shoot(&on(), &camera, &objects);
    rig.renderer.set_shadows(&ShadowParams {
        resolution: 999,
        ..on()
    });
    rig.renderer.render(&camera, &objects);
    let after = read_rgba(
        &rig.device,
        &rig.queue,
        rig.renderer.color_texture().unwrap(),
    );
    assert_eq!(changed_pixels(&reference, &after), 0);
}

#[test]
fn a_lone_slab_does_not_shadow_itself() {
    let Some(mut rig) = Rig::new() else { return };
    // No acne: with nothing above it, the ground is exactly as bright with shadows as without,
    // at every filter width and at a grazing sun.
    let objects = [ground(DVec3::ZERO)];
    for camera in [
        camera_at(DVec3::ZERO),
        Camera {
            pitch: 0.1,
            ..camera_at(DVec3::ZERO)
        },
    ] {
        let lit = rig.shoot(&ShadowParams::default(), &camera, &objects);
        for softness in [0.0, 0.5, 1.0] {
            let shaded = rig.shoot(&ShadowParams { softness, ..on() }, &camera, &objects);
            assert_eq!(changed_pixels(&lit, &shaded), 0, "softness {softness}");
        }
    }
}

/// Stats of one frame with `batches` and the ground, shadows set to `params`.
fn instance_stats(
    rig: &mut Rig,
    params: &ShadowParams,
    batches: &[space3d_render::InstanceBatch],
) -> space3d_render::InstanceStats {
    rig.renderer.set_shadows(params);
    rig.renderer
        .render_instanced(&camera_at(DVec3::ZERO), &[ground(DVec3::ZERO)], batches)
}

fn cubes_at(points: &[DVec3]) -> Vec<space3d_render::InstanceBatch> {
    let all = points
        .iter()
        .map(|&p| instance(p, Quat::IDENTITY, Vec3::splat(0.5)))
        .collect();
    vec![batch(vec![level(CUBE, 0.0)], all)]
}

#[test]
fn an_instanced_tower_out_of_view_still_shadows_the_ground() {
    let Some(mut rig) = Rig::new() else { return };
    let camera = camera_at(DVec3::ZERO);
    let tower = to_light() * (40.0 / to_light().y);
    assert!(project(&camera, tower).is_none(), "out of the picture");
    let batches = cubes_at(&[tower]);
    let objects = [ground(DVec3::ZERO)];
    let mut shoot = |shadows: &ShadowParams| {
        rig.renderer.set_shadows(shadows);
        let stats = rig.renderer.render_instanced(&camera, &objects, &batches);
        let img = read_rgba(
            &rig.device,
            &rig.queue,
            rig.renderer.color_texture().unwrap(),
        );
        (stats, img)
    };
    let (_, lit) = shoot(&ShadowParams::default());
    let (stats, shaded) = shoot(&on());
    assert_eq!(stats.culled, 1, "not in the main pass");
    assert_eq!(stats.drawn(), 0);
    assert!(stats.shadow_drawn.iter().sum::<usize>() >= 1, "{stats:?}");
    let at = project(&camera, DVec3::ZERO).expect("on screen");
    assert!(
        lum(&shaded, at) * 10 < lum(&lit, at) * 6,
        "{} -> {}",
        lum(&lit, at),
        lum(&shaded, at)
    );
}

#[test]
fn each_cascade_only_gets_the_instances_that_can_reach_its_map() {
    let Some(mut rig) = Rig::new() else { return };
    let params = ShadowParams {
        distance: 80.0,
        ..on()
    };
    let cascades = params.cascades as usize;
    let near = DVec3::new(0.0, 1.0, 0.0);
    let far = DVec3::new(-30.0, 1.0, -30.0);
    let too_far = DVec3::new(5000.0, 1.0, 5000.0);
    let below = near - to_light() * 5000.0;

    let one = |rig: &mut Rig, p: DVec3| instance_stats(rig, &params, &cubes_at(&[p])).shadow_drawn;
    let near_counts = one(&mut rig, near);
    assert_eq!(near_counts.len(), cascades);
    assert_eq!(near_counts[0], 1, "the nearest cascade covers the target");
    let far_counts = one(&mut rig, far);
    assert_eq!(
        far_counts[0], 0,
        "{far_counts:?}: too far for the first map"
    );
    assert!(far_counts.contains(&1), "{far_counts:?}");
    assert_eq!(
        one(&mut rig, too_far),
        vec![0; cascades],
        "beyond every map"
    );
    assert_eq!(one(&mut rig, below), vec![0; cascades], "behind every map");

    // Together: each cascade counts its own, nothing is sent twice to the same one.
    let all = instance_stats(&mut rig, &params, &cubes_at(&[near, far, too_far, below]));
    assert!(
        all.shadow_drawn.iter().all(|&n| n <= 2),
        "{:?}",
        all.shadow_drawn
    );
    assert_eq!(all.shadow_drawn[0], 1);
}

#[test]
fn shadows_off_send_no_instance_to_the_maps() {
    let Some(mut rig) = Rig::new() else { return };
    let stats = instance_stats(
        &mut rig,
        &ShadowParams::default(),
        &cubes_at(&[DVec3::new(0.0, 1.0, 0.0)]),
    );
    assert!(stats.shadow_drawn.is_empty());
    assert_eq!(stats.drawn(), 1);
}
