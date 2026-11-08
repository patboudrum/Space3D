//! Primitives must be valid manifold meshes with the expected topology, volume and orientation.

use std::f64::consts::{PI, TAU};

use glam::DVec3;
use space3d_mesh::{HalfEdgeMesh, MeshError, primitives};

/// `(vertices, edges, faces)`.
fn counts(m: &HalfEdgeMesh) -> (usize, usize, usize) {
    (m.vertex_count(), m.edge_count(), m.face_count())
}

fn assert_closed_sphere_like(m: &HalfEdgeMesh) {
    m.validate().unwrap();
    assert!(m.is_closed());
    assert_eq!(m.component_count(), 1);
    assert_eq!(m.euler_characteristic(), 2);
    assert_eq!(m.genus(), Some(0));
    assert!(m.signed_volume() > 0.0, "faces must point outward");
}

/// Every face normal of a convex shape points away from an interior point.
fn assert_normals_outward(m: &HalfEdgeMesh, inside: DVec3) {
    for f in m.faces() {
        let outward = m.face_centroid(f) - inside;
        assert!(
            m.face_normal(f).dot(outward) > 0.0,
            "face {} points inward",
            f.index()
        );
    }
}

#[test]
fn cuboid_has_exact_topology_and_volume() {
    let m = primitives::cuboid(DVec3::new(2.0, 3.0, 4.0)).unwrap();
    assert_closed_sphere_like(&m);
    assert_eq!(counts(&m), (8, 12, 6));
    assert!((m.signed_volume() - 24.0).abs() < 1e-12);
    assert!((m.surface_area() - 2.0 * (6.0 + 8.0 + 12.0)).abs() < 1e-12);
    assert_normals_outward(&m, DVec3::ZERO);
    let (lo, hi) = m.bounds().unwrap();
    assert_eq!(
        (lo, hi),
        (DVec3::new(-1.0, -1.5, -2.0), DVec3::new(1.0, 1.5, 2.0))
    );
    for v in m.vertices() {
        assert_eq!(m.valence(v), 3);
        assert_eq!(m.vertex_faces(v).len(), 3);
        assert!(!m.is_boundary_vertex(v));
    }
}

#[test]
fn cube_face_normals_are_the_six_axes() {
    let m = primitives::cube(1.0).unwrap();
    let mut normals: Vec<[i32; 3]> = m
        .faces()
        .map(|f| m.face_normal(f).to_array().map(|c| c.round() as i32))
        .collect();
    normals.sort_unstable();
    let mut expected = vec![
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    expected.sort_unstable();
    assert_eq!(normals, expected);
}

#[test]
fn cylinder_is_valid_for_several_resolutions() {
    for n in [3, 4, 8, 32] {
        let (r, h) = (1.5, 2.0);
        let m = primitives::cylinder(r, h, n).unwrap();
        assert_closed_sphere_like(&m);
        let n_us = n as usize;
        assert_eq!(counts(&m), (2 * n_us, 3 * n_us, n_us + 2));
        let expected = 0.5 * f64::from(n) * r * r * (TAU / f64::from(n)).sin() * h;
        assert!((m.signed_volume() - expected).abs() < 1e-9, "n = {n}");
        assert_normals_outward(&m, DVec3::ZERO);
    }
}

#[test]
fn cone_is_valid_for_several_resolutions() {
    for n in [3, 5, 16] {
        let (r, h) = (1.0, 3.0);
        let m = primitives::cone(r, h, n).unwrap();
        assert_closed_sphere_like(&m);
        let n_us = n as usize;
        assert_eq!(counts(&m), (n_us + 1, 2 * n_us, n_us + 1));
        let base = 0.5 * f64::from(n) * r * r * (TAU / f64::from(n)).sin();
        assert!((m.signed_volume() - base * h / 3.0).abs() < 1e-9, "n = {n}");
        assert_normals_outward(&m, DVec3::new(0.0, -0.25 * h, 0.0));
    }
}

#[test]
fn uv_sphere_is_valid_and_close_to_the_true_volume() {
    let m = primitives::uv_sphere(1.0, 8, 4).unwrap();
    assert_closed_sphere_like(&m);
    assert_eq!(counts(&m), (26, 56, 32));
    for (segments, rings) in [(3, 2), (3, 3), (16, 8), (64, 32)] {
        let m = primitives::uv_sphere(2.0, segments, rings).unwrap();
        assert_closed_sphere_like(&m);
        assert_normals_outward(&m, DVec3::ZERO);
    }
    let fine = primitives::uv_sphere(1.0, 64, 32).unwrap();
    let ratio = fine.signed_volume() / (4.0 / 3.0 * PI);
    assert!((0.98..1.0).contains(&ratio), "ratio = {ratio}");
    let (lo, hi) = fine.bounds().unwrap();
    assert!(
        (hi.y - 1.0).abs() < 1e-12 && (lo.y + 1.0).abs() < 1e-12,
        "poles on the Y axis"
    );
}

#[test]
fn torus_is_a_closed_genus_one_surface() {
    let (big, small) = (3.0, 1.0);
    let m = primitives::torus(big, small, 48, 24).unwrap();
    m.validate().unwrap();
    assert!(m.is_closed());
    assert_eq!(m.euler_characteristic(), 0);
    assert_eq!(m.genus(), Some(1));
    assert_eq!(counts(&m), (48 * 24, 2 * 48 * 24, 48 * 24));
    let ratio = m.signed_volume() / (2.0 * PI * PI * big * small * small);
    assert!((0.97..1.0).contains(&ratio), "ratio = {ratio}");
    for f in m.faces() {
        let c = m.face_centroid(f);
        let tube_centre = DVec3::new(c.x, 0.0, c.z).normalize() * big;
        assert!(
            m.face_normal(f).dot(c - tube_centre) > 0.0,
            "face {} points inward",
            f.index()
        );
    }
}

#[test]
fn plane_is_an_open_disc_facing_up() {
    let m = primitives::plane(4.0, 2.0, 4, 2).unwrap();
    m.validate().unwrap();
    assert!(!m.is_closed());
    assert_eq!(m.boundary_edge_count(), 2 * (4 + 2));
    assert_eq!(counts(&m), (15, 22, 8));
    assert_eq!(m.euler_characteristic(), 1);
    assert_eq!(m.genus(), None);
    assert!((m.surface_area() - 8.0).abs() < 1e-12);
    for f in m.faces() {
        assert_eq!(m.face_normal(f), DVec3::Y);
    }
    let boundary = m.vertices().filter(|&v| m.is_boundary_vertex(v)).count();
    assert_eq!(boundary, 12);
    // Corner, edge and interior vertices see 1, 2 and 4 faces.
    let mut seen: Vec<usize> = m.vertices().map(|v| m.vertex_faces(v).len()).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, [1, 2, 4]);
    let corner = m
        .vertices()
        .find(|&v| m.vertex_faces(v).len() == 1)
        .unwrap();
    assert_eq!(m.valence(corner), 2);
}

#[test]
fn primitives_are_deterministic() {
    let build = || {
        vec![
            primitives::plane(3.0, 2.0, 5, 3).unwrap(),
            primitives::cube(2.0).unwrap(),
            primitives::cylinder(1.0, 2.0, 24).unwrap(),
            primitives::cone(1.0, 2.0, 24).unwrap(),
            primitives::uv_sphere(1.0, 24, 12).unwrap(),
            primitives::torus(2.0, 0.5, 24, 12).unwrap(),
        ]
    };
    assert_eq!(build(), build());
}

#[test]
fn polygons_round_trip() {
    let m = primitives::uv_sphere(1.5, 12, 6).unwrap();
    let (positions, faces) = m.to_polygons();
    assert_eq!(HalfEdgeMesh::from_polygons(&positions, &faces).unwrap(), m);
}

#[test]
fn triangulation_covers_every_face_with_its_winding() {
    let m = primitives::cylinder(1.0, 1.0, 6).unwrap();
    let triangles = m.triangulate();
    // 6 quads -> 12 triangles, 2 hexagonal caps -> 8 triangles.
    assert_eq!(triangles.len(), 20);
    let area: f64 = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|v| m.position(v));
            0.5 * (b - a).cross(c - a).length()
        })
        .sum();
    assert!((area - m.surface_area()).abs() < 1e-9);
}

#[test]
fn invalid_parameters_are_rejected() {
    let bad = |r: Result<HalfEdgeMesh, MeshError>| {
        assert!(
            matches!(r, Err(MeshError::InvalidParameter { .. })),
            "{r:?}"
        )
    };
    bad(primitives::cube(0.0));
    bad(primitives::cube(-1.0));
    bad(primitives::cube(f64::NAN));
    bad(primitives::cuboid(DVec3::new(1.0, f64::INFINITY, 1.0)));
    bad(primitives::plane(1.0, 1.0, 0, 1));
    bad(primitives::cylinder(1.0, 1.0, 2));
    bad(primitives::cylinder(1.0, 1.0, primitives::MAX_SEGMENTS + 1));
    bad(primitives::cone(0.0, 1.0, 8));
    bad(primitives::uv_sphere(1.0, 8, 1));
    bad(primitives::uv_sphere(1.0, 2, 4));
    bad(primitives::torus(1.0, 1.0, 8, 8));
    bad(primitives::torus(1.0, 2.0, 8, 8));
}

#[test]
fn from_polygons_rejects_non_manifold_input() {
    let p = |n: usize| -> Vec<DVec3> {
        (0..n)
            .map(|i| DVec3::new(i as f64, (i * i) as f64, 0.5 * i as f64))
            .collect()
    };
    let tri = |r: Result<HalfEdgeMesh, MeshError>| r.unwrap_err();

    assert!(matches!(
        tri(HalfEdgeMesh::from_polygons(&p(3), &[[0u32, 1]])),
        MeshError::FaceTooSmall { .. }
    ));
    assert!(matches!(
        tri(HalfEdgeMesh::from_polygons(&p(3), &[[0u32, 1, 7]])),
        MeshError::VertexOutOfRange { vertex: 7, .. }
    ));
    assert!(matches!(
        tri(HalfEdgeMesh::from_polygons(&p(3), &[[0u32, 1, 1]])),
        MeshError::RepeatedVertex { vertex: 1, .. }
    ));
    // Same orientation across a shared edge: flipped neighbour.
    assert!(matches!(
        tri(HalfEdgeMesh::from_polygons(
            &p(4),
            &[[0u32, 1, 2], [1, 2, 3]]
        )),
        MeshError::DuplicateEdge { from: 1, to: 2, .. }
    ));
    // Two triangles meeting only at vertex 0 (bow-tie).
    assert!(matches!(
        tri(HalfEdgeMesh::from_polygons(
            &p(5),
            &[[0u32, 1, 2], [0, 3, 4]]
        )),
        MeshError::PinchedVertex { vertex: 0 }
    ));
    // Vertex 3 belongs to nothing.
    assert!(matches!(
        tri(HalfEdgeMesh::from_polygons(&p(4), &[[0u32, 1, 2]])),
        MeshError::UnusedVertex { vertex: 3 }
    ));
    let mut nan = p(3);
    nan[1].y = f64::NAN;
    assert!(matches!(
        tri(HalfEdgeMesh::from_polygons(&nan, &[[0u32, 1, 2]])),
        MeshError::NonFinitePosition { vertex: 1 }
    ));
}

#[test]
fn consistently_oriented_open_meshes_are_accepted() {
    let p = vec![
        DVec3::ZERO,
        DVec3::X,
        DVec3::new(0.0, 0.0, -1.0),
        DVec3::new(1.0, 0.0, -1.0),
    ];
    let m = HalfEdgeMesh::from_polygons(&p, &[[0u32, 1, 2], [2, 1, 3]]).unwrap();
    m.validate().unwrap();
    assert_eq!((m.edge_count(), m.boundary_edge_count()), (5, 4));
    assert_eq!(
        HalfEdgeMesh::from_polygons(&[] as &[DVec3], &[] as &[[u32; 3]])
            .unwrap()
            .face_count(),
        0
    );
}
