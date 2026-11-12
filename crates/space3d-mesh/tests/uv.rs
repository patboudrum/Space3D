//! Triplanar UVs of the flat (render) mesh.

use glam::{Vec2, Vec3};
use space3d_mesh::{FlatMesh, HalfEdgeMesh, primitives};

fn shapes() -> Vec<(&'static str, HalfEdgeMesh)> {
    vec![
        ("cube", primitives::cube(2.0).unwrap()),
        (
            "cuboid",
            primitives::cuboid(glam::DVec3::new(3.0, 1.0, 0.5)).unwrap(),
        ),
        ("sphere", primitives::uv_sphere(1.0, 24, 12).unwrap()),
        ("torus", primitives::torus(1.0, 0.3, 24, 12).unwrap()),
    ]
}

fn uv(flat: &FlatMesh, corner: u32) -> Vec2 {
    Vec2::from(flat.uvs[corner as usize])
}

#[test]
fn every_corner_has_a_finite_uv() {
    for (name, mesh) in shapes() {
        let flat = mesh.flat_mesh();
        assert_eq!(flat.uvs.len(), flat.positions.len(), "{name}");
        assert!(flat.uvs.iter().flatten().all(|c| c.is_finite()), "{name}");
    }
}

#[test]
fn uvs_are_never_mirrored() {
    // Seen from outside, the UV triangle must wind the same way as the 3D one.
    for (name, mesh) in shapes() {
        let flat = mesh.flat_mesh();
        let mut checked = 0;
        for tri in flat.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| uv(&flat, tri[k]));
            let signed = (b - a).perp_dot(c - a);
            if signed.abs() > 1e-6 {
                assert!(signed > 0.0, "{name}: mirrored UV triangle {tri:?}");
                checked += 1;
            }
        }
        assert!(checked > 0, "{name}: nothing was checked");
    }
}

#[test]
fn a_cube_face_covers_its_size_in_uv_units() {
    let flat = primitives::cube(2.0).unwrap().flat_mesh();
    // Corners 4k..4k+4 are one face; each spans exactly 2 x 2 UV units (the cube's side).
    for face in flat.uvs.chunks(4) {
        let (min, max) = face.iter().fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(lo, hi), p| (lo.min(Vec2::from(*p)), hi.max(Vec2::from(*p))),
        );
        assert_eq!(max - min, Vec2::splat(2.0), "{face:?}");
    }
}

#[test]
fn uv_area_is_the_area_projected_on_the_plane() {
    // The projection keeps lengths along the plane: a triangle's UV area is its 3D area times
    // the absolute normal component along the projection axis (1 on a cube).
    let flat = primitives::cube(2.0).unwrap().flat_mesh();
    for tri in flat.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|k| flat.position(tri[k] as usize));
        let area3 = (b - a).cross(c - a).length() / 2.0;
        let [ua, ub, uc] = [0, 1, 2].map(|k| uv(&flat, tri[k]));
        let area2 = (ub - ua).perp_dot(uc - ua).abs() / 2.0;
        assert!((area3 - area2).abs() < 1e-5, "{area3} vs {area2}");
    }
}

#[test]
fn neighbouring_cube_sides_project_on_different_planes() {
    // The top and the front of a cube meet along an edge: that 3D point has different UVs on
    // each side, so a texture is not smeared across the edge.
    let flat = primitives::cube(2.0).unwrap().flat_mesh();
    let corners = 0..flat.positions.len();
    let uv_on = |corner: usize, normal: Vec3| {
        corners
            .clone()
            .find(|&i| {
                flat.positions[i] == flat.positions[corner] && Vec3::from(flat.normals[i]) == normal
            })
            .map(|i| flat.uvs[i])
    };
    let mut shared = 0;
    for i in corners
        .clone()
        .filter(|&i| Vec3::from(flat.normals[i]) == Vec3::Y)
    {
        if let Some(front) = uv_on(i, Vec3::Z) {
            assert_ne!(flat.uvs[i], front);
            shared += 1;
        }
    }
    assert_eq!(shared, 2, "an edge has two corners");
}

#[test]
fn uvs_are_deterministic() {
    let a = primitives::torus(1.0, 0.3, 24, 12).unwrap().flat_mesh();
    let b = primitives::torus(1.0, 0.3, 24, 12).unwrap().flat_mesh();
    assert_eq!(a.uvs, b.uvs);
}
