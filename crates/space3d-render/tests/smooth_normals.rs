//! A mesh that carries its own shading normals is shaded smooth in the viewport.

mod common;

use common::*;
use glam::Vec3;
use space3d_mesh::primitives;
use space3d_render::DrawObject;

/// Spread of the brightness over the pixels the cube covers (compared with an empty frame).
fn spread(img: &[u8], empty: &[u8]) -> (usize, u32) {
    let lit: Vec<u32> = (0..W * H)
        .filter(|&i| pixel(img, i % W, i / W) != pixel(empty, i % W, i / W))
        .map(|i| luma(pixel(img, i % W, i / W)))
        .collect();
    let (lo, hi) = (lit.iter().min().unwrap(), lit.iter().max().unwrap());
    (lit.len(), hi - lo)
}

#[test]
fn stored_normals_shade_a_cube_like_a_ball() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    let plain = primitives::cube(2.0).unwrap();
    let mut smooth = plain.clone();
    let normals = plain
        .flat_mesh()
        .positions
        .iter()
        .map(|p| Vec3::from(*p).normalize().to_array())
        .collect();
    assert!(smooth.set_corner_normals(normals));
    const SMOOTH: u64 = 2;
    renderer.upload_mesh(SMOOTH, &smooth.flat_mesh());

    let empty = shot(&device, &queue, &mut renderer, &[]);
    let flat_img = shot(&device, &queue, &mut renderer, &[cube_at(1.0, false, None)]);
    let smooth_object = DrawObject {
        mesh: SMOOTH,
        ..cube_at(1.0, false, None)
    };
    let smooth_img = shot(&device, &queue, &mut renderer, &[smooth_object]);

    let (flat_px, flat_spread) = spread(&flat_img, &empty);
    let (smooth_px, smooth_spread) = spread(&smooth_img, &empty);
    assert_eq!(flat_px, smooth_px, "same silhouette");
    // A flat face is one brightness; with sphere normals it is a gradient across each face.
    assert!(
        smooth_spread > flat_spread + 30,
        "flat spread {flat_spread}, smooth {smooth_spread}"
    );
    assert!(changed_pixels(&flat_img, &smooth_img) > 300);
}
