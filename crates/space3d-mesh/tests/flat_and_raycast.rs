//! Flat triangle export and ray casting.

use glam::{DVec3, Vec3};
use space3d_mesh::primitives;

#[test]
fn flat_mesh_has_one_corner_per_face_vertex_and_outward_normals() {
    let cube = primitives::cube(2.0).unwrap();
    let flat = cube.flat_mesh();
    assert_eq!(flat.positions.len(), 24, "6 quads x 4 corners");
    assert_eq!(flat.triangle_count(), 12);
    assert_eq!(flat.normals.len(), 24);
    assert_eq!(flat.hull_dirs.len(), 24);
    assert_eq!(flat.face_ids.len(), 24);
    for tri in flat.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|k| flat.position(tri[k] as usize));
        let n = (b - a).cross(c - a).normalize();
        let centre = (a + b + c) / 3.0;
        assert!(n.dot(centre) > 0.5, "triangle winds inward");
        let stored = Vec3::from(flat.normals[tri[0] as usize]);
        assert!(n.dot(stored) > 0.99, "stored normal disagrees with winding");
    }
    // Hull directions are shared per mesh vertex: the cube corner points diagonally outward.
    for (p, h) in flat.positions.iter().zip(&flat.hull_dirs) {
        let (p, h) = (Vec3::from(*p), Vec3::from(*h));
        assert!(h.dot(p.normalize()) > 0.99, "{p:?} vs {h:?}");
    }
}

#[test]
fn flat_mesh_is_deterministic() {
    let a = primitives::uv_sphere(1.0, 16, 8).unwrap().flat_mesh();
    let b = primitives::uv_sphere(1.0, 16, 8).unwrap().flat_mesh();
    assert_eq!(a, b);
}

#[test]
fn ray_hits_the_nearest_face_of_a_cube() {
    let cube = primitives::cube(2.0).unwrap();
    let hit = cube
        .raycast(DVec3::new(0.2, 0.3, 10.0), DVec3::new(0.0, 0.0, -1.0))
        .expect("hit");
    assert!((hit.t - 9.0).abs() < 1e-9, "t = {}", hit.t);
    assert!(
        cube.face_normal(hit.face).dot(DVec3::Z) > 0.99,
        "front face"
    );
}

#[test]
fn ray_misses_and_ignores_what_is_behind_the_origin() {
    let cube = primitives::cube(2.0).unwrap();
    assert!(
        cube.raycast(DVec3::new(5.0, 0.0, 10.0), DVec3::NEG_Z)
            .is_none()
    );
    assert!(cube.raycast(DVec3::new(0.0, 0.0, 10.0), DVec3::Z).is_none());
    // From inside, the first hit is the wall we are looking at.
    let inside = cube
        .raycast(DVec3::ZERO, DVec3::X)
        .expect("hit from inside");
    assert!((inside.t - 1.0).abs() < 1e-9);
}

#[test]
fn ray_hits_an_open_plane_from_both_sides() {
    let plane = primitives::plane(4.0, 4.0, 2, 2).unwrap();
    assert!(
        plane
            .raycast(DVec3::new(0.5, 3.0, 0.5), DVec3::NEG_Y)
            .is_some()
    );
    assert!(
        plane
            .raycast(DVec3::new(0.5, -3.0, 0.5), DVec3::Y)
            .is_some()
    );
    assert!(
        plane
            .raycast(DVec3::new(9.0, 3.0, 0.5), DVec3::NEG_Y)
            .is_none()
    );
}
