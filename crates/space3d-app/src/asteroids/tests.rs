use std::time::{Duration, Instant};

use super::*;
use space3d_gen::ParamValue;

fn field(seed: u64, count: i64, world: DMat4) -> SceneField {
    let mut recipe = Recipe::new(space3d_gen::ASTEROIDS_ID, seed).unwrap();
    recipe.params.set("count", ParamValue::Int(count));
    SceneField {
        node: space3d_core::Scene::new().allocate_id(),
        recipe,
        world,
        material: None,
    }
}

fn rock(position: [f64; 3], variant: u32) -> RockPlacement {
    RockPlacement {
        position,
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0, 2.0, 3.0],
        variant,
    }
}

#[test]
fn instances_follow_the_world_matrix_and_split_by_model() {
    let rocks = [
        rock([10.0, 0.0, 20.0], 1),
        rock([0.0; 3], 0),
        rock([1.0, 0.0, 0.0], 1),
    ];
    let identity = instances(&rocks, 2, DMat4::IDENTITY);
    assert_eq!((identity[0].len(), identity[1].len()), (1, 2));
    assert_eq!(identity[1][0].position, DVec3::new(10.0, 0.0, 20.0));
    assert_eq!(identity[1][0].scale, glam::Vec3::new(1.0, 2.0, 3.0));

    // A node turned a quarter turn around Y, doubled in size and moved up.
    let quarter = DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2);
    let world = DMat4::from_scale_rotation_translation(
        DVec3::splat(2.0),
        quarter,
        DVec3::new(100.0, 5.0, 0.0),
    );
    let moved = instances(&rocks, 2, world);
    let p = moved[1][1].position; // local (1, 0, 0)
    assert!((p - DVec3::new(100.0, 5.0, -2.0)).length() < 1e-9, "{p:?}");
    assert_eq!(moved[1][1].scale, glam::Vec3::new(2.0, 4.0, 6.0));
    let want = Quat::from_xyzw(
        quarter.x as f32,
        quarter.y as f32,
        quarter.z as f32,
        quarter.w as f32,
    );
    assert!(moved[1][1].rotation.dot(want).abs() > 0.9999);
}

#[test]
fn a_new_field_is_framed_from_outside() {
    let world = DMat4::from_translation(DVec3::new(5.0, 0.0, 7.0));
    let scene_field = field(1, 100, world);
    let focus = focus_of(&scene_field).unwrap();
    assert_eq!(focus.center, DVec3::new(5.0, 0.0, 7.0));
    let radius = field_params(&scene_field.recipe.params).radius;
    assert!((focus.extent - 2.0 * radius).abs() < 1e-9);
}

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::PRIMARY;
    let instance = wgpu::Instance::new(descriptor);
    let adapter = [true, false].into_iter().find_map(|fallback| {
        let options = wgpu::RequestAdapterOptions {
            force_fallback_adapter: fallback,
            ..Default::default()
        };
        pollster::block_on(instance.request_adapter(&options)).ok()
    })?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    // Leaked on purpose: tearing a Vulkan instance down under other threads crashes the loader.
    std::mem::forget(instance);
    Some((device, queue))
}

fn wait_for(
    layer: &mut FieldLayer,
    renderer: &mut ViewportRenderer,
    field: &SceneField,
) -> FieldFrame {
    let started = Instant::now();
    loop {
        let frame = layer.update(renderer, std::slice::from_ref(field), &|_| 0, 600);
        if !layer.busy() {
            return frame;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "field never built"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_field_is_built_in_the_background_then_kept_until_its_recipe_changes() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = ViewportRenderer::new(&device, &queue);
    let mut layer = FieldLayer::default();
    let first = field(1, 2_000, DMat4::IDENTITY);

    // The first frame does not wait for the model: nothing yet, the build is under way.
    let immediate = layer.update(&mut renderer, std::slice::from_ref(&first), &|_| 0, 600);
    assert!(immediate.focus.is_some(), "framed when first seen");
    let ready = wait_for(&mut layer, &mut renderer, &first);
    assert_eq!(ready.batches.len(), 6, "one batch per rock model");
    assert_eq!(ready.keep.len(), 18, "three levels of detail each");
    let drawn: usize = ready.batches.iter().map(|b| b.instances.len()).sum();
    assert_eq!(drawn, 2_000);
    assert!(ready.keep.iter().all(|&k| renderer.has_mesh(k)));
    assert!(ready.batches[0].levels.iter().all(|l| l.min_pixels > 0.0));

    // Same field again: nothing is rebuilt and the camera is left alone.
    let again = layer.update(&mut renderer, std::slice::from_ref(&first), &|_| 0, 600);
    assert!(!layer.busy() && again.focus.is_none());
    assert_eq!(again.keep, ready.keep);

    // A new recipe: the old field stays on screen while the new one is built.
    let edited = field(2, 2_000, DMat4::IDENTITY);
    let during = layer.update(&mut renderer, std::slice::from_ref(&edited), &|_| 0, 600);
    assert!(layer.busy() && !during.batches.is_empty(), "no blink");
    let after = wait_for(&mut layer, &mut renderer, &edited);
    assert_ne!(after.keep, ready.keep, "new meshes");

    // Deleting the node forgets it.
    let none = layer.update(&mut renderer, &[], &|_| 0, 600);
    assert!(none.batches.is_empty() && none.keep.is_empty() && !layer.busy());
}
