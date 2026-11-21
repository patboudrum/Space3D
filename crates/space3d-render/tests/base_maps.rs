//! Headless GPU tests of the base colour maps: the images are layers of one texture array that
//! materials pick by index, multiplied into the base colour on the object's UVs.

mod common;

use std::sync::Arc;

use common::*;
use space3d_render::{DrawObject, ImageData, MaterialParams};

fn setup() -> Option<(wgpu::Device, wgpu::Queue)> {
    let found = device();
    if found.is_none() {
        eprintln!("no GPU adapter available; skipping");
    }
    found
}

/// A picture of `w × h` pixels from a function of the pixel.
fn picture(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> ImageData {
    let f = &f;
    let rgba: Vec<u8> = (0..h)
        .flat_map(|y| (0..w).flat_map(move |x| f(x, y)))
        .collect();
    ImageData {
        size: [w, h],
        rgba: Arc::from(rgba),
    }
}

fn solid(rgb: [u8; 3]) -> ImageData {
    picture(4, 4, |_, _| [rgb[0], rgb[1], rgb[2], 255])
}

fn mapped(layer: Option<u32>) -> MaterialParams {
    MaterialParams {
        base_color: [1.0; 3],
        base_map: layer,
        ..MaterialParams::DEFAULT
    }
}

fn on_cube(material: u32) -> DrawObject {
    DrawObject {
        material,
        ..cube_at(1.0, false, None)
    }
}

fn is_red(p: [u8; 4]) -> bool {
    p[0] > 100 && p[1] < 70 && p[2] < 70
}

fn is_blue(p: [u8; 4]) -> bool {
    p[2] > 100 && p[0] < 70 && p[1] < 70
}

fn count(img: &[u8], test: fn([u8; 4]) -> bool) -> usize {
    (0..W * H)
        .filter(|&i| test(pixel(img, i % W, i / W)))
        .count()
}

fn is_green(p: [u8; 4]) -> bool {
    p[1] > 100 && p[0] < 70 && p[2] < 70
}

#[test]
fn a_white_picture_leaves_the_material_alone() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.set_materials(&[mapped(None), mapped(Some(0))]);
    renderer.set_images(&[solid([255; 3])]);
    let plain = shot(&device, &queue, &mut renderer, &[on_cube(1)]);
    let white = shot(&device, &queue, &mut renderer, &[on_cube(2)]);
    assert_eq!(changed_pixels(&plain, &white), 0);
}

#[test]
fn a_picture_colours_the_object_and_layers_are_told_apart() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    // Two pictures of different sizes share one array.
    renderer.set_images(&[
        picture(3, 5, |_, _| [20, 230, 20, 255]),
        picture(64, 64, |_, _| [230, 20, 20, 255]),
    ]);
    renderer.set_materials(&[mapped(Some(0)), mapped(Some(1))]);
    let green = shot(&device, &queue, &mut renderer, &[on_cube(1)]);
    let red = shot(&device, &queue, &mut renderer, &[on_cube(2)]);
    assert!(count(&green, is_green) > 800, "{}", count(&green, is_green));
    assert_eq!(count(&green, is_red), 0);
    assert!(count(&red, is_red) > 800, "{}", count(&red, is_red));
    assert_eq!(count(&red, is_green), 0);
    // The base colour tints the picture: a black material stays black.
    renderer.set_materials(&[MaterialParams {
        base_color: [0.0; 3],
        ..mapped(Some(1))
    }]);
    let dark = shot(&device, &queue, &mut renderer, &[on_cube(1)]);
    assert_eq!(count(&dark, is_red), 0);
}

#[test]
fn a_missing_picture_reads_as_none_and_replacing_pictures_shows() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.set_materials(&[mapped(None), mapped(Some(3))]);
    renderer.set_images(&[solid([230, 20, 20])]);
    let plain = shot(&device, &queue, &mut renderer, &[on_cube(1)]);
    let lost = shot(&device, &queue, &mut renderer, &[on_cube(2)]);
    assert_eq!(changed_pixels(&plain, &lost), 0, "layer past the end");

    renderer.set_materials(&[mapped(Some(0))]);
    let red = shot(&device, &queue, &mut renderer, &[on_cube(1)]);
    assert!(count(&red, is_red) > 800);
    renderer.set_images(&[solid([20, 20, 230])]);
    let blue = shot(&device, &queue, &mut renderer, &[on_cube(1)]);
    assert!(count(&blue, is_blue) > 800 && count(&blue, is_red) == 0);
    renderer.set_images(&[]);
    let none = shot(&device, &queue, &mut renderer, &[on_cube(1)]);
    assert_eq!(changed_pixels(&plain, &none), 0, "no picture left");
}

/// The picture's top row is at the top: with `uv_scale` 0.5 a side face of the cube shows the
/// bottom half of the picture over its upper half (v from 0 to 0.5) and the top half below.
#[test]
fn the_picture_is_not_upside_down() {
    let Some((device, queue)) = setup() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.set_images(&[picture(64, 64, |_, y| {
        if y < 32 {
            [230, 20, 20, 255]
        } else {
            [20, 20, 230, 255]
        }
    })]);
    renderer.set_materials(&[MaterialParams {
        uv_scale: 0.5,
        ..mapped(Some(0))
    }]);
    let img = shot(&device, &queue, &mut renderer, &[on_cube(1)]);
    // The left side face of the cube, below its top face.
    let mean = |test: fn([u8; 4]) -> bool| {
        let ys: Vec<u32> = (38..70).filter(|&y| test(pixel(&img, 50, y))).collect();
        assert!(ys.len() > 6, "too few pixels: {}", ys.len());
        ys.iter().sum::<u32>() as f32 / ys.len() as f32
    };
    assert!(
        mean(is_blue) < mean(is_red),
        "the lower half of the picture belongs to the upper half of the face"
    );
}
