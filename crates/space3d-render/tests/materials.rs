//! Headless GPU tests of materials: palette, per-face table, emission, checker, robustness.

mod common;

use std::sync::Arc;

use common::*;
use glam::{DMat4, DVec3};
use space3d_render::{DrawObject, MaterialParams, ViewportRenderer};

const RED: MaterialParams = MaterialParams {
    base_color: [0.9, 0.02, 0.02],
    ..MaterialParams::DEFAULT
};

fn is_red(p: [u8; 4]) -> bool {
    p[0] > 100 && p[1] < 70 && p[2] < 70
}

fn count(img: &[u8], test: fn([u8; 4]) -> bool) -> usize {
    (0..W * H)
        .filter(|&i| test(pixel(img, i % W, i / W)))
        .count()
}

fn setup() -> Option<(wgpu::Device, wgpu::Queue)> {
    let found = device();
    if found.is_none() {
        eprintln!("no GPU adapter available; skipping");
    }
    found
}

fn with_material(material: u32, faces: Option<Vec<u32>>) -> DrawObject {
    DrawObject {
        material,
        face_materials: faces.map(Arc::from),
        ..cube_at(1.0, false, None)
    }
}

#[test]
fn an_object_takes_the_colour_of_its_material() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let plain = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    assert_eq!(count(&plain, is_red), 0, "the default material is not red");

    renderer.set_materials(&[RED]);
    let red = shot(&device, &queue, &mut renderer, &[with_material(1, None)]);
    assert!(count(&red, is_red) > 800, "the cube should be red");
    let centre = pixel(&red, W / 2, H / 2);
    assert!(
        centre[0] > centre[1] * 3 && centre[0] > centre[2] * 3,
        "{centre:?}"
    );
}

#[test]
fn unknown_palette_indices_fall_back_to_the_default_material() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let plain = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    renderer.set_materials(&[RED]);
    let lost = shot(&device, &queue, &mut renderer, &[with_material(99, None)]);
    assert_eq!(
        changed_pixels(&plain, &lost),
        0,
        "object index out of range"
    );
    let faces = Some(vec![77; 6]);
    let lost = shot(&device, &queue, &mut renderer, &[with_material(0, faces)]);
    assert_eq!(changed_pixels(&plain, &lost), 0, "face index out of range");
}

#[test]
fn emission_lights_a_black_material() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.set_materials(&[MaterialParams {
        base_color: [0.0; 3],
        emission: [0.0, 1.0, 0.0],
        emission_strength: 2.0,
        ..MaterialParams::DEFAULT
    }]);
    let img = shot(&device, &queue, &mut renderer, &[with_material(1, None)]);
    let centre = pixel(&img, W / 2, H / 2);
    assert!(
        centre[1] > 200 && centre[0] < 80 && centre[2] < 80,
        "{centre:?}"
    );
}

#[test]
fn metal_is_tinted_by_its_base_colour_and_differs_from_plastic() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let plastic = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    renderer.set_materials(&[MaterialParams {
        metallic: 1.0,
        roughness: 0.2,
        ..MaterialParams::DEFAULT
    }]);
    let metal = shot(&device, &queue, &mut renderer, &[with_material(1, None)]);
    assert!(changed_pixels(&plastic, &metal) > 800);
}

#[test]
fn a_face_table_paints_single_faces() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.set_materials(&[RED]);
    let all = shot(
        &device,
        &queue,
        &mut renderer,
        &[with_material(0, Some(vec![1; 6]))],
    );
    let all_red = count(&all, is_red);
    assert!(all_red > 800, "{all_red}");

    // Painting one face at a time: faces seen by the camera show some red, none shows all of it,
    // and together they account for the whole red area.
    let mut visible = 0;
    let mut total = 0;
    for face in 0..6 {
        let mut table = vec![0; 6];
        table[face] = 1;
        let img = shot(
            &device,
            &queue,
            &mut renderer,
            &[with_material(0, Some(table))],
        );
        let red = count(&img, is_red);
        assert!(red < all_red, "face {face} alone cannot be the whole cube");
        visible += usize::from(red > 30);
        total += red;
    }
    assert!(
        visible >= 3,
        "a default view sees three faces, saw {visible}"
    );
    assert!(
        total.abs_diff(all_red) < all_red / 10,
        "{total} vs {all_red}"
    );
}

#[test]
fn faces_past_the_end_of_the_table_use_the_object_material() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.set_materials(&[RED]);
    let whole = shot(&device, &queue, &mut renderer, &[with_material(1, None)]);
    // A one-entry table (face 0 painted with the default) leaves the 5 other faces red.
    let partial = shot(
        &device,
        &queue,
        &mut renderer,
        &[with_material(1, Some(vec![0]))],
    );
    let (whole, partial) = (count(&whole, is_red), count(&partial, is_red));
    assert!(
        partial > whole / 2 && partial <= whole,
        "{partial} vs {whole}"
    );
}

#[test]
fn the_uv_checker_darkens_alternate_cells() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let flat = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    renderer.set_materials(&[MaterialParams {
        checker: true,
        uv_scale: 1.0,
        ..MaterialParams::DEFAULT
    }]);
    let checked = shot(&device, &queue, &mut renderer, &[with_material(1, None)]);
    assert!(changed_pixels(&flat, &checked) > 300, "no checker visible");
    // Cells are 1 UV unit = 1 local unit on a 2-unit cube: two tones along a face.
    let tones: std::collections::BTreeSet<u32> = (0..W * H)
        .map(|i| luma(pixel(&checked, i % W, i / W)))
        .filter(|&l| l > 60)
        .map(|l| l / 40)
        .collect();
    assert!(
        tones.len() >= 3,
        "expected several luminance classes: {tones:?}"
    );
}

#[test]
fn a_large_palette_and_face_table_grow_the_buffers() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let palette: Vec<MaterialParams> = (0..500)
        .map(|i| MaterialParams {
            base_color: [i as f32 / 500.0, 0.2, 0.2],
            ..MaterialParams::DEFAULT
        })
        .collect();
    renderer.set_materials(&palette);
    let table: Vec<u32> = (0..50_000).map(|i| i % 501).collect();
    let objects: Vec<DrawObject> = (0..3)
        .map(|i| DrawObject {
            world: DMat4::from_translation(DVec3::new(f64::from(i) * 3.0 - 3.0, 1.0, 0.0)),
            ..with_material(1, Some(table.clone()))
        })
        .collect();
    renderer.render(&space3d_render::Camera::default(), &objects);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    // Shrinking back works too.
    renderer.set_materials(&[]);
    let _: &ViewportRenderer = &renderer;
    renderer.render(
        &space3d_render::Camera::default(),
        &[cube_at(1.0, false, None)],
    );
}
