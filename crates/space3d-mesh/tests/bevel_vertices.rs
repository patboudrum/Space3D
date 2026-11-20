//! Vertex bevels, bevels that reach an open boundary, and the quad grid of rounded corners.

use glam::{DVec3, Vec3Swizzles};
use space3d_mesh::{
    BevelShape, FaceId, HalfEdgeId, HalfEdgeMesh, MeshError, UnsupportedCase, VertexId,
    bevel_edges_shaped, bevel_vertices, primitives,
};

fn shape(segments: u32, profile: f64) -> BevelShape {
    BevelShape { segments, profile }
}

fn cube() -> HalfEdgeMesh {
    primitives::cube(2.0).unwrap()
}

fn vertex_at(m: &HalfEdgeMesh, p: DVec3) -> VertexId {
    (0..m.vertex_count())
        .map(VertexId::from_index)
        .find(|&v| (m.position(v) - p).length() < 1e-9)
        .unwrap_or_else(|| panic!("no vertex at {p:?}"))
}

fn edge_between(m: &HalfEdgeMesh, a: DVec3, b: DVec3) -> HalfEdgeId {
    (0..m.halfedge_count())
        .map(HalfEdgeId::from_index)
        .find(|&h| {
            (m.position(m.origin(h)) - a).length() < 1e-9
                && (m.position(m.target(h)) - b).length() < 1e-9
        })
        .unwrap()
}

fn all_vertices(m: &HalfEdgeMesh) -> Vec<VertexId> {
    (0..m.vertex_count()).map(VertexId::from_index).collect()
}

fn faces(m: &HalfEdgeMesh) -> impl Iterator<Item = FaceId> {
    (0..m.face_count()).map(FaceId::from_index)
}

fn total_area(m: &HalfEdgeMesh) -> f64 {
    faces(m).map(|f| m.face_area(f)).sum()
}

fn assert_closed_sphere_like(m: &HalfEdgeMesh) {
    m.validate().unwrap();
    assert!(m.is_closed());
    assert_eq!(m.euler_characteristic(), 2);
    assert!(m.signed_volume() > 0.0, "faces must point outward");
}

/// Every face of a convex shape centred on the origin looks away from it.
fn assert_all_outward(m: &HalfEdgeMesh) {
    for f in faces(m) {
        let centre: DVec3 = m
            .face_halfedges(f)
            .into_iter()
            .map(|h| m.position(m.origin(h)))
            .sum::<DVec3>()
            / m.face_halfedges(f).len() as f64;
        assert!(
            m.face_area_vector(f).dot(centre) > 0.0,
            "face {f:?} looks inwards"
        );
    }
}

// --- vertex bevel -------------------------------------------------------------------------

#[test]
fn one_cube_corner_becomes_a_triangle() {
    let c = cube();
    let v = vertex_at(&c, DVec3::ONE);
    let w = 0.3;
    let r = bevel_vertices(&c, &[v], w, shape(1, 1.0)).unwrap();
    assert_closed_sphere_like(&r.mesh);
    assert_eq!(r.mesh.vertex_count(), 8 - 1 + 3);
    assert_eq!(r.mesh.face_count(), 7);
    assert_eq!(r.faces, vec![FaceId::from_index(6)]);
    // The corner tetrahedron with three orthogonal legs of length w is cut off.
    let expected = 8.0 - w * w * w / 6.0;
    assert!((r.mesh.signed_volume() - expected).abs() < 1e-9);
    // The new vertices lie on the three edges, `w` from the corner.
    for d in [DVec3::NEG_X, DVec3::NEG_Y, DVec3::NEG_Z] {
        let p = DVec3::ONE + d * w;
        assert!(
            (0..r.mesh.vertex_count())
                .any(|i| { (r.mesh.position(VertexId::from_index(i)) - p).length() < 1e-12 })
        );
    }
}

#[test]
fn every_corner_of_a_cube_at_once() {
    let c = cube();
    let r = bevel_vertices(&c, &all_vertices(&c), 0.4, shape(1, 1.0)).unwrap();
    assert_closed_sphere_like(&r.mesh);
    assert_eq!(r.mesh.face_count(), 14);
    assert_eq!(r.mesh.vertex_count(), 24);
    assert!((r.mesh.signed_volume() - (8.0 - 8.0 * 0.4f64.powi(3) / 6.0)).abs() < 1e-9);
    assert_eq!(r.faces.len(), 8);
    assert_all_outward(&r.mesh);
}

#[test]
fn rounded_vertex_bevels_follow_the_profile() {
    let c = cube();
    let v = vertex_at(&c, DVec3::ONE);
    let volume = |n, p| {
        bevel_vertices(&c, &[v], 0.8, shape(n, p))
            .unwrap()
            .mesh
            .signed_volume()
    };
    // A profile of 0 is the flat cut whatever the segments; round keeps more material.
    assert!((volume(4, 0.0) - volume(1, 1.0)).abs() < 1e-9);
    assert!(volume(2, 1.0) > volume(1, 1.0));
    assert!(volume(4, 1.0) > volume(4, 0.5));
    assert!(volume(4, 0.5) > volume(4, 0.0));
    for (n, cap) in [(2u32, 3usize), (4, 12), (3, 9)] {
        let r = bevel_vertices(&c, &[v], 0.8, shape(n, 1.0)).unwrap();
        assert_closed_sphere_like(&r.mesh);
        assert_eq!(r.faces.len(), cap, "n={n}");
        assert_all_outward(&r.mesh);
    }
}

#[test]
fn vertex_bevel_wide_enough_to_meet_is_refused() {
    let c = cube();
    let one = vertex_at(&c, DVec3::ONE);
    let next = vertex_at(&c, DVec3::new(1.0, 1.0, -1.0));
    // An edge is 2 long: two bevelled ends take 2 w.
    assert!(bevel_vertices(&c, &[one, next], 1.0, shape(1, 1.0)).is_err());
    assert!(bevel_vertices(&c, &[one, next], 0.9, shape(1, 1.0)).is_ok());
    assert!(bevel_vertices(&c, &[one], 2.0, shape(1, 1.0)).is_err());
    assert!(bevel_vertices(&c, &[one], 1.9, shape(1, 1.0)).is_ok());
}

#[test]
fn vertex_bevel_rejects_bad_input() {
    let c = cube();
    let v = vertex_at(&c, DVec3::ONE);
    let s = shape(1, 1.0);
    for width in [0.0, -0.1, f64::NAN, f64::INFINITY] {
        assert!(bevel_vertices(&c, &[v], width, s).is_err(), "{width}");
    }
    assert!(matches!(
        bevel_vertices(&c, &[], 0.1, s),
        Err(MeshError::InvalidSelection { .. })
    ));
    assert!(matches!(
        bevel_vertices(&c, &[VertexId::from_index(99)], 0.1, s),
        Err(MeshError::InvalidSelection { .. })
    ));
    assert!(bevel_vertices(&c, &[v], 0.1, shape(0, 1.0)).is_err());
    assert!(bevel_vertices(&c, &[v], 0.1, shape(2, 1.5)).is_err());
}

#[test]
fn vertex_bevel_is_deterministic_and_ignores_duplicates() {
    let c = cube();
    let v = vertex_at(&c, DVec3::ONE);
    let a = bevel_vertices(&c, &[v], 0.3, shape(4, 0.7)).unwrap();
    assert_eq!(a, bevel_vertices(&c, &[v, v], 0.3, shape(4, 0.7)).unwrap());
}

#[test]
fn vertex_bevel_on_a_flat_grid_keeps_its_area() {
    let p = primitives::plane(2.0, 2.0, 2, 2).unwrap();
    let w = 0.3;
    // The middle vertex: its four faces are cut and a square cap fills the hole.
    let middle = vertex_at(&p, DVec3::ZERO);
    let r = bevel_vertices(&p, &[middle], w, shape(1, 1.0)).unwrap();
    r.mesh.validate().unwrap();
    assert_eq!(r.mesh.face_count(), 5);
    assert!((total_area(&r.mesh) - 4.0).abs() < 1e-9);
    assert_eq!(r.mesh.boundary_edge_count(), 8);
    // A vertex on the border: a triangle fills what the two faces lose.
    let side = vertex_at(&p, DVec3::new(0.0, 0.0, -1.0));
    let r = bevel_vertices(&p, &[side], w, shape(1, 1.0)).unwrap();
    r.mesh.validate().unwrap();
    assert_eq!(r.mesh.face_count(), 5);
    assert!((total_area(&r.mesh) - 4.0).abs() < 1e-9);
    assert_eq!(r.mesh.boundary_edge_count(), 9);
    let up = r.mesh.face_area_vector(FaceId::from_index(0));
    for f in faces(&r.mesh) {
        assert!(r.mesh.face_area_vector(f).dot(up) > 0.0, "{f:?} is flipped");
    }
    // A corner of the grid: the corner is simply cut off, nothing to close.
    let corner = vertex_at(&p, DVec3::new(-1.0, 0.0, -1.0));
    let r = bevel_vertices(&p, &[corner], w, shape(3, 1.0)).unwrap();
    r.mesh.validate().unwrap();
    assert_eq!(r.mesh.face_count(), 4);
    assert!(r.faces.is_empty());
}

// --- the grid at the corners of an edge bevel -----------------------------------------------

#[test]
fn rounded_corners_are_quad_grids_for_even_segments() {
    let c = cube();
    let edges: Vec<HalfEdgeId> = (0..c.halfedge_count())
        .map(HalfEdgeId::from_index)
        .collect();
    for n in [2u32, 4, 6] {
        let r = bevel_edges_shaped(&c, &edges, 0.3, shape(n, 1.0)).unwrap();
        assert_closed_sphere_like(&r.mesh);
        assert!(
            faces(&r.mesh).all(|f| r.mesh.face_halfedges(f).len() == 4),
            "n={n}: only quads expected"
        );
        assert_all_outward(&r.mesh);
        // 6 faces + 12 n strip quads + 8 corners of 3 (n / 2)² quads.
        let n = n as usize;
        assert_eq!(r.mesh.face_count(), 6 + 12 * n + 8 * 3 * (n / 2) * (n / 2));
    }
    // An odd ring cannot be cut in quads only: the fan stays.
    let r = bevel_edges_shaped(&c, &edges, 0.3, shape(3, 1.0)).unwrap();
    assert_closed_sphere_like(&r.mesh);
    assert!(faces(&r.mesh).any(|f| r.mesh.face_halfedges(f).len() == 3));
    assert_all_outward(&r.mesh);
}

#[test]
fn the_grid_corner_stays_close_to_a_sphere_patch() {
    let c = cube();
    let edges: Vec<HalfEdgeId> = (0..c.halfedge_count())
        .map(HalfEdgeId::from_index)
        .collect();
    let w = 0.5;
    let r = bevel_edges_shaped(&c, &edges, w, shape(6, 1.0)).unwrap();
    // The corner patch approximates a sphere of radius w centred at (1 - w, 1 - w, 1 - w): the
    // pole is only a rough estimate, hence the generous tolerance.
    let centre = DVec3::splat(1.0 - w);
    for i in 0..r.mesh.vertex_count() {
        let p = r.mesh.position(VertexId::from_index(i));
        if p.min_element() > 1.0 - w - 1e-9 {
            let d = (p - centre).length();
            assert!((d - w).abs() < 0.12 * w, "{p:?} is {d} from the centre");
        }
    }
}

// --- edges that reach a boundary --------------------------------------------------------------

/// A cube without its top face: the four rim vertices are boundary vertices of valence 3.
fn open_box() -> HalfEdgeMesh {
    let c = cube();
    let top = (0..c.face_count())
        .map(FaceId::from_index)
        .find(|&f| c.face_normal(f).y > 0.9)
        .unwrap();
    let (positions, mut polygons) = c.to_polygons();
    polygons.remove(top.index());
    HalfEdgeMesh::from_polygons(&positions, &polygons).unwrap()
}

#[test]
fn a_vertical_edge_of_an_open_box_can_be_bevelled_up_to_the_rim() {
    let b = open_box();
    assert_eq!(b.boundary_edge_count(), 4);
    let edge = edge_between(&b, DVec3::new(1.0, -1.0, 1.0), DVec3::new(1.0, 1.0, 1.0));
    for (n, p) in [(1u32, 1.0), (4, 1.0), (3, 0.5)] {
        let r = bevel_edges_shaped(&b, &[edge], 0.3, shape(n, p)).unwrap();
        r.mesh.validate().unwrap();
        assert_eq!(r.faces.len(), n as usize);
        // The rim gains the cross-section of the strip: one edge per segment.
        assert_eq!(r.mesh.boundary_edge_count(), 4 + n as usize, "n={n}");
        // The new rim points slide along the old rim edges, `w` from the edge (x or z = 1).
        let rim: Vec<DVec3> = (0..r.mesh.vertex_count())
            .map(|i| r.mesh.position(VertexId::from_index(i)))
            .filter(|p| (p.y - 1.0).abs() < 1e-9)
            .collect();
        assert!(
            rim.iter()
                .any(|p| (*p - DVec3::new(0.7, 1.0, 1.0)).length() < 1e-9)
        );
        assert!(
            rim.iter()
                .any(|p| (*p - DVec3::new(1.0, 1.0, 0.7)).length() < 1e-9)
        );
        assert!(
            !rim.iter()
                .any(|p| (*p - DVec3::new(1.0, 1.0, 1.0)).length() < 1e-9)
        );
        assert!(r.mesh.signed_volume().is_finite());
    }
}

#[test]
fn all_vertical_edges_of_an_open_box_with_a_round_profile() {
    let b = open_box();
    let mut edges = Vec::new();
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        edges.push(edge_between(
            &b,
            DVec3::new(x, -1.0, z),
            DVec3::new(x, 1.0, z),
        ));
    }
    let r = bevel_edges_shaped(&b, &edges, 0.25, shape(4, 1.0)).unwrap();
    r.mesh.validate().unwrap();
    assert_eq!(r.mesh.boundary_edge_count(), 4 + 4 * 4);
    // The rim stays on the plane y = 1.
    for i in 0..r.mesh.vertex_count() {
        let p = r.mesh.position(VertexId::from_index(i));
        assert!(p.max_element() <= 1.0 + 1e-9 && p.min_element() >= -1.0 - 1e-9);
    }
    assert_eq!(
        r,
        bevel_edges_shaped(&b, &edges, 0.25, shape(4, 1.0)).unwrap()
    );
}

/// Three unit squares around the origin of the XZ plane (an L): the origin is a boundary vertex
/// where two interior edges meet.
fn l_shape() -> HalfEdgeMesh {
    let mut positions = Vec::new();
    let mut at = |i: i32, j: i32| {
        let p = DVec3::new(f64::from(i), 0.0, f64::from(j));
        positions.iter().position(|q| *q == p).unwrap_or_else(|| {
            positions.push(p);
            positions.len() - 1
        }) as u32
    };
    let mut quads = Vec::new();
    for (i, j) in [(0, 0), (-1, 0), (-1, -1)] {
        quads.push(vec![at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]);
    }
    HalfEdgeMesh::from_polygons(&positions, &quads).unwrap()
}

#[test]
fn two_bevelled_edges_meeting_on_the_boundary() {
    let m = l_shape();
    let o = DVec3::ZERO;
    let edges = [
        edge_between(&m, o, DVec3::new(0.0, 0.0, 1.0)),
        edge_between(&m, o, DVec3::new(-1.0, 0.0, 0.0)),
    ];
    let w = 0.2;
    for n in [1u32, 3] {
        let r = bevel_edges_shaped(&m, &edges, w, shape(n, 1.0)).unwrap();
        r.mesh.validate().unwrap();
        // A flat surface stays flat. The boundary now goes round the strips and loses the
        // quadrilateral origin, a, b, c (w² for a flat chamfer); nothing closes the corner.
        if n == 1 {
            assert!((total_area(&r.mesh) - (3.0 - w * w)).abs() < 1e-9);
        }
        assert_eq!(r.faces.len(), 2 * n as usize);
        let up = r.mesh.face_area_vector(FaceId::from_index(0));
        for f in faces(&r.mesh) {
            assert!(r.mesh.face_area_vector(f).dot(up) > 0.0, "{f:?} is flipped");
        }
    }
}

#[test]
fn a_bevel_on_the_boundary_is_deterministic_and_checks_the_width() {
    let b = open_box();
    let edge = edge_between(&b, DVec3::new(1.0, -1.0, 1.0), DVec3::new(1.0, 1.0, 1.0));
    assert_eq!(
        bevel_edges_shaped(&b, &[edge], 0.3, shape(2, 1.0)).unwrap(),
        bevel_edges_shaped(&b, &[edge], 0.3, shape(2, 1.0)).unwrap()
    );
    assert!(bevel_edges_shaped(&b, &[edge], 5.0, shape(1, 1.0)).is_err());
}

#[test]
fn an_edge_that_continues_a_boundary_edge_in_a_line_is_refused() {
    // The edge towards +Z leaves the origin in line with the boundary edge towards -Z: the new
    // vertex could never leave the bevel's own line.
    let m = l_shape();
    let edge = edge_between(&m, DVec3::ZERO, DVec3::new(0.0, 0.0, 1.0));
    assert!(matches!(
        bevel_edges_shaped(&m, &[edge], 0.2, shape(1, 1.0)),
        Err(MeshError::Unsupported {
            case: UnsupportedCase::BevelGrazesBoundary
        })
    ));
}

#[test]
fn the_grid_corner_has_the_symmetry_of_the_cube() {
    let c = cube();
    let edges: Vec<HalfEdgeId> = (0..c.halfedge_count())
        .map(HalfEdgeId::from_index)
        .collect();
    for n in [2u32, 4, 6] {
        let r = bevel_edges_shaped(&c, &edges, 0.4, shape(n, 1.0))
            .unwrap()
            .mesh;
        let points: Vec<DVec3> = (0..r.vertex_count())
            .map(|i| r.position(VertexId::from_index(i)))
            .collect();
        // Swapping two axes maps the rounded cube onto itself: every point has an image.
        for swap in [|p: DVec3| p.yxz(), |p: DVec3| p.xzy(), |p: DVec3| p.zyx()] {
            for &p in &points {
                let image = swap(p);
                assert!(
                    points.iter().any(|q| (*q - image).length() < 1e-9),
                    "n={n}: no image of {p:?}"
                );
            }
        }
    }
}
