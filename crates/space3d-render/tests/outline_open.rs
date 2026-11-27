//! The selection outline of an open mesh (a plane) must stay outside the silhouette.

mod common;

use common::*;
use glam::{DMat4, DVec3};
use space3d_mesh::primitives;
use space3d_render::{Camera, DrawObject};

const PLANE: u64 = 7;

/// Renders a 2 x 2 plane from the default camera (looking down at it obliquely) and from a
/// grazing one, selected or not, and counts the orange pixels that lie on the plane itself.
#[test]
fn the_outline_of_an_open_plane_does_not_cover_it() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = renderer_with_cube(&device, &queue);
    renderer.upload_mesh(
        PLANE,
        &primitives::plane(2.0, 2.0, 1, 1).unwrap().flat_mesh(),
    );
    let object = |selected| DrawObject {
        selected,
        ..DrawObject::new(PLANE, DMat4::from_translation(DVec3::new(0.0, 1.0, 0.0)))
    };
    for (name, camera) in [
        ("default", Camera::default()),
        (
            "grazing",
            Camera {
                pitch: 0.25,
                yaw: 0.8,
                ..Camera::default()
            },
        ),
        (
            "steep",
            Camera {
                pitch: 1.2,
                yaw: -2.0,
                ..Camera::default()
            },
        ),
    ] {
        let read = |renderer: &mut space3d_render::ViewportRenderer, selected: bool| {
            renderer.render(&camera, &[object(selected)]);
            read_rgba(&device, &queue, renderer.color_texture().expect("target"))
        };
        renderer.render(&camera, &[]);
        let empty = read_rgba(&device, &queue, renderer.color_texture().expect("target"));
        let plain = read(&mut renderer, false);
        let selected = read(&mut renderer, true);
        let mut footprint = 0;
        let mut covered = 0;
        let mut outside = 0;
        for i in 0..W * H {
            let (x, y) = (i % W, i / W);
            let on_plane = pixel(&plain, x, y) != pixel(&empty, x, y);
            let orange = is_orange(pixel(&selected, x, y));
            footprint += usize::from(on_plane);
            covered += usize::from(on_plane && orange);
            outside += usize::from(!on_plane && orange);
        }
        assert!(
            footprint > 150,
            "{name}: the plane should be visible ({footprint} px)"
        );
        assert!(
            covered * 20 < footprint,
            "{name}: the outline covers the plane ({covered} of {footprint} px)"
        );
        assert!(
            outside > 20,
            "{name}: no outline around the plane ({outside} px)"
        );
    }
}
