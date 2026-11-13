//! Headless GPU tests of the per-cascade culling of plain objects as shadow casters (P6.1): each
//! shadow map only receives the objects that can put depth in it, objects out of every map are
//! left out, and leaving them out changes no pixel.

mod common;

use common::*;
use glam::{DMat4, DQuat, DVec3};
use space3d_render::{Camera, DrawObject, InstanceStats, ViewportRenderer};
use space3d_spacekit::{ShadowParams, StarKind, StarParams, lighting};

fn to_light() -> DVec3 {
    DVec3::from_array(lighting(&empty_world()).key_dir.map(f64::from))
}

fn cube(at: DVec3, half: f64) -> DrawObject {
    DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(DVec3::splat(half), DQuat::IDENTITY, at),
    )
}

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

fn params() -> ShadowParams {
    ShadowParams {
        enabled: true,
        distance: 80.0,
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

    fn stats(&mut self, shadows: &ShadowParams, objects: &[DrawObject]) -> InstanceStats {
        self.renderer.set_shadows(shadows);
        self.renderer
            .render_instanced(&Camera::default(), objects, &[])
    }

    fn image(&mut self, shadows: &ShadowParams, objects: &[DrawObject]) -> Vec<u8> {
        self.stats(shadows, objects);
        read_rgba(
            &self.device,
            &self.queue,
            self.renderer.color_texture().unwrap(),
        )
    }
}

/// Objects each cascade received when `objects` are alone in the scene.
fn counts(rig: &mut Rig, objects: &[DrawObject]) -> Vec<usize> {
    rig.stats(&params(), objects).shadow_objects
}

#[test]
fn each_cascade_only_gets_the_objects_that_can_reach_its_map() {
    let Some(mut rig) = Rig::new() else { return };
    let cascades = params().cascades as usize;
    let near = DVec3::new(0.0, 1.0, 0.0);
    let far = DVec3::new(-30.0, 1.0, -30.0);
    let too_far = DVec3::new(5000.0, 1.0, 5000.0);
    let below = near - to_light() * 5000.0;

    let at_near = counts(&mut rig, &[cube(near, 0.5)]);
    assert_eq!(at_near.len(), cascades);
    assert_eq!(at_near[0], 1, "the nearest cascade covers the target");
    let at_far = counts(&mut rig, &[cube(far, 0.5)]);
    assert_eq!(at_far[0], 0, "{at_far:?}: too far for the first map");
    assert!(at_far.contains(&1), "{at_far:?}");
    assert_eq!(
        counts(&mut rig, &[cube(too_far, 0.5)]),
        vec![0; cascades],
        "beyond every map"
    );
    assert_eq!(
        counts(&mut rig, &[cube(below, 0.5)]),
        vec![0; cascades],
        "behind every map"
    );

    // Together: each cascade counts its own, an object is never sent twice to the same one.
    let all = counts(
        &mut rig,
        &[
            cube(near, 0.5),
            cube(far, 0.5),
            cube(too_far, 0.5),
            cube(below, 0.5),
        ],
    );
    assert!(all.iter().all(|&n| n <= 2), "{all:?}");
    assert_eq!(all[0], 1);
}

#[test]
fn a_huge_object_still_reaches_every_cascade_it_overlaps() {
    let Some(mut rig) = Rig::new() else { return };
    // The ground slab is 80 wide: it lies under the first cascade and under the farther ones.
    let all = counts(&mut rig, &[ground()]);
    assert_eq!(all[0], 1, "{all:?}");
    assert!(all.iter().filter(|&&n| n == 1).count() >= 2, "{all:?}");
}

#[test]
fn planets_and_stars_cast_nothing_and_shadows_off_send_nothing() {
    let Some(mut rig) = Rig::new() else { return };
    let mut star = cube(DVec3::new(0.0, 1.0, 0.0), 0.5);
    star.star = Some(StarParams::new(StarKind::Sun, 1));
    assert_eq!(
        counts(&mut rig, &[star]),
        vec![0; params().cascades as usize]
    );
    let off = rig.stats(
        &ShadowParams::default(),
        &[cube(DVec3::new(0.0, 1.0, 0.0), 0.5)],
    );
    assert!(off.shadow_objects.is_empty());
}

#[test]
fn leaving_out_the_objects_no_map_can_use_changes_no_pixel() {
    let Some(mut rig) = Rig::new() else { return };
    let shadows = params();
    let kept = [ground(), cube(DVec3::new(0.0, 2.5, 0.0), 0.5)];
    let reference = rig.image(&shadows, &kept);
    // Out of the picture and of every map (far to the side, and far behind the maps).
    let mut with_extras = kept.to_vec();
    with_extras.push(cube(DVec3::new(5000.0, 1.0, 5000.0), 0.5));
    with_extras.push(cube(DVec3::new(0.0, 1.0, 0.0) - to_light() * 5000.0, 0.5));
    let stats = rig.stats(&shadows, &with_extras);
    assert_eq!(
        stats.shadow_objects,
        rig.stats(&shadows, &kept).shadow_objects,
        "the extras reach no map"
    );
    let img = rig.image(&shadows, &with_extras);
    assert_eq!(changed_pixels(&reference, &img), 0);
    // The shadow is really there (the comparison above is not between two blank pictures).
    let off = rig.image(&ShadowParams::default(), &kept);
    assert!(changed_pixels(&reference, &off) > 50);
}
