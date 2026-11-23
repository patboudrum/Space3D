//! Level of detail of plain meshes (E9.5c): small objects are drawn with a coarser mesh.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::{FlatMesh, primitives};
use space3d_render::{Camera, DrawObject, ViewportRenderer};

const BALL: u64 = 5;

fn ball_mesh() -> FlatMesh {
    primitives::uv_sphere(1.0, 64, 32).unwrap().flat_mesh()
}

fn renderer(device: &wgpu::Device, queue: &wgpu::Queue) -> ViewportRenderer {
    let mut renderer = renderer_with_cube(device, queue);
    renderer.upload_mesh(BALL, &ball_mesh());
    renderer
}

/// A ball of radius `radius` at the camera's target.
fn ball(radius: f64) -> DrawObject {
    DrawObject::new(
        BALL,
        DMat4::from_scale_rotation_translation(
            DVec3::splat(radius),
            glam::DQuat::IDENTITY,
            Camera::default().target,
        ),
    )
}

/// The triangles of the main pass, the grid and sky counting none.
fn triangles_of(
    renderer: &mut ViewportRenderer,
    object: DrawObject,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> (u64, u32) {
    let _ = shot(device, queue, renderer, &[object]);
    let stats = renderer.frame_stats();
    (stats.triangles, stats.objects_reduced)
}

#[test]
fn a_big_object_is_whole_and_a_small_one_is_coarser() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available; skipping");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let full = ball_mesh().indices.len() as u64 / 3;
    let (near, near_reduced) = triangles_of(&mut renderer, ball(2.0), &device, &queue);
    assert_eq!((near, near_reduced), (full, 0));
    let (mid, mid_reduced) = triangles_of(&mut renderer, ball(0.5), &device, &queue);
    assert_eq!(mid_reduced, 1);
    assert!(mid < near / 2, "mid {mid} near {near}");
    let (far, _) = triangles_of(&mut renderer, ball(0.05), &device, &queue);
    assert!(far < mid, "far {far} mid {mid}");
    assert!(far >= 8);
}

#[test]
fn a_selected_object_and_an_unreduced_renderer_draw_everything() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let full = ball_mesh().indices.len() as u64 / 3;
    let selected = DrawObject {
        selected: true,
        ..ball(0.3)
    };
    let (n, reduced) = triangles_of(&mut renderer, selected, &device, &queue);
    // The outline pass draws the mesh again.
    assert_eq!((n, reduced), (full * 2, 0));
    renderer.set_lod(false);
    let (n, reduced) = triangles_of(&mut renderer, ball(0.3), &device, &queue);
    assert_eq!((n, reduced), (full, 0));
}

#[test]
fn the_coarser_picture_stays_close_to_the_whole_one() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer(&device, &queue);
    // About 30 px across in the 96 px tall target: the third of the cells of the whole mesh.
    let object = ball(0.55);
    renderer.set_lod(false);
    let whole = shot(
        &device,
        &queue,
        &mut renderer,
        std::slice::from_ref(&object),
    );
    renderer.set_lod(true);
    let coarse = shot(
        &device,
        &queue,
        &mut renderer,
        std::slice::from_ref(&object),
    );
    assert_eq!(renderer.frame_stats().objects_reduced, 1, "not reduced");
    let strongly_different = whole
        .chunks(4)
        .zip(coarse.chunks(4))
        .filter(|(a, b)| luma([a[0], a[1], a[2], 0]).abs_diff(luma([b[0], b[1], b[2], 0])) > 60)
        .count();
    // The coarser mesh does change the picture (this is not a vacuous comparison)...
    assert!(changed_pixels(&whole, &coarse) > 0);
    // ...but only along the silhouette and the facets: a few pixels out of ~700 on the ball.
    assert!(
        strongly_different <= 30,
        "{strongly_different} pixels differ a lot"
    );
}

#[test]
fn small_meshes_are_never_reduced() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let tiny = DrawObject::new(
        CUBE,
        DMat4::from_scale_rotation_translation(
            DVec3::splat(0.2),
            glam::DQuat::IDENTITY,
            Camera::default().target,
        ),
    );
    let _ = shot(&device, &queue, &mut renderer, &[tiny]);
    assert_eq!(renderer.frame_stats().objects_reduced, 0);
}
