//! Multi-segment bevels: manifold topology, profile geometry, determinism and the extremities
//! of a lone bevelled edge at vertices of valence above 3.

use glam::DVec3;
use space3d_mesh::{
    BevelShape, HalfEdgeId, HalfEdgeMesh, MAX_BEVEL_SEGMENTS, MeshError, bevel_edges,
    bevel_edges_shaped, primitives,
};

fn cube() -> HalfEdgeMesh {
    primitives::cube(2.0).unwrap()
}

fn shape(segments: u32, profile: f64) -> BevelShape {
    BevelShape { segments, profile }
}

fn all_edges(m: &HalfEdgeMesh) -> Vec<HalfEdgeId> {
    (0..m.halfedge_count())
        .map(HalfEdgeId::from_index)
        .collect()
}

fn corner_edge(m: &HalfEdgeMesh) -> HalfEdgeId {
    (0..m.halfedge_count())
        .map(HalfEdgeId::from_index)
        .find(|&h| {
            (m.position(m.origin(h)) - DVec3::new(1.0, 1.0, -1.0)).length() < 1e-9
                && (m.position(m.target(h)) - DVec3::new(1.0, 1.0, 1.0)).length() < 1e-9
        })
        .unwrap()
}

fn assert_closed_sphere_like(m: &HalfEdgeMesh) {
    m.validate().unwrap();
    assert!(m.is_closed());
    assert_eq!(m.euler_characteristic(), 2);
    assert!(m.signed_volume() > 0.0, "faces must point outward");
}

#[test]
fn one_segment_is_the_plain_chamfer() {
    let c = cube();
    let all = all_edges(&c);
    for profile in [0.0, 0.5, 1.0] {
        let shaped = bevel_edges_shaped(&c, &all, 0.25, shape(1, profile)).unwrap();
        assert_eq!(shaped, bevel_edges(&c, &all, 0.25).unwrap());
    }
}

#[test]
fn segments_add_strips_and_vertices_on_a_lone_edge() {
    let c = cube();
    let edge = corner_edge(&c);
    for n in [2u32, 3, 8] {
        let r = bevel_edges_shaped(&c, &[edge], 0.4, shape(n, 1.0)).unwrap();
        assert_closed_sphere_like(&r.mesh);
        // 8 + 2 end vertices + 2 * (n - 1) profile points; n strips.
        assert_eq!(r.mesh.vertex_count(), 10 + 2 * (n as usize - 1));
        assert_eq!(r.faces.len(), n as usize);
        assert_eq!(r.mesh.face_count(), 6 + n as usize);
    }
}

#[test]
fn the_round_profile_bulges_towards_the_original_edge() {
    let c = cube();
    let edge = corner_edge(&c);
    let w = 0.5;
    let flat = bevel_edges_shaped(&c, &[edge], w, shape(4, 0.0)).unwrap();
    let round = bevel_edges_shaped(&c, &[edge], w, shape(4, 1.0)).unwrap();
    // More material is kept with the round profile; chamfer volume is the same as one segment.
    let chamfer = bevel_edges(&c, &[edge], w).unwrap();
    assert!((flat.mesh.signed_volume() - chamfer.mesh.signed_volume()).abs() < 1e-9);
    assert!(round.mesh.signed_volume() > flat.mesh.signed_volume());
    // The quarter circle of radius w leaves w² (1 - π/4) out of the 2-long corner.
    let exact = 8.0 - w * w * (1.0 - std::f64::consts::FRAC_PI_4) * 2.0;
    // The 4-segment polygon is inscribed in the arc: slightly less material, within 0.02.
    let got = round.mesh.signed_volume();
    assert!(got < exact + 1e-9 && exact - got < 0.02, "{got} vs {exact}");
    // Every profile point sits at distance w from the circle centre (w, w) of the cross-section.
    let centre = DVec3::new(1.0 - w, 1.0 - w, 0.0);
    let on_arc = (0..round.mesh.vertex_count())
        .map(|i| round.mesh.position(space3d_mesh::VertexId::from_index(i)))
        .filter(|p| p.x > 1.0 - w - 1e-9 && p.y > 1.0 - w - 1e-9)
        .filter(|p| p.x < 1.0 - 1e-9 || p.y < 1.0 - 1e-9)
        .collect::<Vec<_>>();
    assert_eq!(on_arc.len(), 5 * 2);
    for p in on_arc {
        let d = ((p.x - centre.x).powi(2) + (p.y - centre.y).powi(2)).sqrt();
        assert!((d - w).abs() < 1e-9, "{p:?} is {d} from the centre");
    }
}

#[test]
fn every_edge_of_a_cube_with_round_corners() {
    let c = cube();
    let all = all_edges(&c);
    for (n, profile) in [(2u32, 1.0), (3, 1.0), (4, 0.5), (3, 0.0)] {
        let r = bevel_edges_shaped(&c, &all, 0.3, shape(n, profile)).unwrap();
        assert_closed_sphere_like(&r.mesh);
        let n = n as usize;
        // 6 faces + 12 * n strip quads + 8 corners: one polygon, a fan of 3 * n triangles, or
        // (even n) three grids of (n / 2)² quads.
        let corners = match (n > 1 && profile > 0.0, n % 2) {
            (false, _) => 1,
            (true, 0) => 3 * (n / 2) * (n / 2),
            (true, _) => 3 * n,
        };
        assert_eq!(
            r.mesh.face_count(),
            6 + 12 * n + 8 * corners,
            "n={n} p={profile}"
        );
        // Nothing sticks out of the original cube and the volume shrinks.
        let (lo, hi) = r.mesh.bounds().unwrap();
        assert!(lo.min_element() >= -1.0 - 1e-9 && hi.max_element() <= 1.0 + 1e-9);
        assert!(r.mesh.signed_volume() < 8.0 && r.mesh.signed_volume() > 6.0);
    }
}

#[test]
fn rounder_corners_keep_more_volume() {
    let c = cube();
    let all = all_edges(&c);
    let volume = |n, p| {
        bevel_edges_shaped(&c, &all, 0.4, shape(n, p))
            .unwrap()
            .mesh
            .signed_volume()
    };
    assert!(volume(4, 1.0) > volume(4, 0.5));
    assert!(volume(4, 0.5) > volume(4, 0.0));
    assert!(volume(8, 1.0) > volume(2, 1.0) - 1e-9);
}

#[test]
fn two_bevelled_edges_sharing_a_corner_weld() {
    // Two edges meeting at a cube corner: the vertex has two sectors, both strips end on the
    // same profile.
    let c = cube();
    let a = corner_edge(&c);
    let at = DVec3::new(1.0, 1.0, 1.0);
    let b = (0..c.halfedge_count())
        .map(HalfEdgeId::from_index)
        .find(|&h| {
            (c.position(c.origin(h)) - at).length() < 1e-9
                && (c.position(c.target(h)) - DVec3::new(-1.0, 1.0, 1.0)).length() < 1e-9
        })
        .unwrap();
    for n in [1u32, 2, 5] {
        let r = bevel_edges_shaped(&c, &[a, b], 0.3, shape(n, 1.0)).unwrap();
        assert_closed_sphere_like(&r.mesh);
        assert_eq!(r.faces.len(), 2 * n as usize);
    }
}

#[test]
fn a_lone_edge_may_end_at_a_vertex_of_higher_valence() {
    let s = primitives::uv_sphere(1.0, 8, 4).unwrap();
    let edge = s
        .faces()
        .flat_map(|f| s.face_halfedges(f))
        .find(|&h| {
            s.valence(s.origin(h)) == 4 && s.valence(s.target(h)) == 4 && s.twin(h).is_some()
        })
        .unwrap();
    for n in [1u32, 3] {
        let r = bevel_edges_shaped(&s, &[edge], 0.02, shape(n, 1.0)).unwrap();
        r.mesh.validate().unwrap();
        assert!(r.mesh.is_closed());
        assert_eq!(r.mesh.euler_characteristic(), 2);
        // The original vertices stay (valence 4), plus a fill polygon at each end.
        assert_eq!(r.faces.len(), n as usize + 2);
    }
}

#[test]
fn invalid_shapes_are_refused() {
    let c = cube();
    let edge = corner_edge(&c);
    for bad in [
        shape(0, 1.0),
        shape(MAX_BEVEL_SEGMENTS + 1, 1.0),
        shape(2, -0.1),
        shape(2, 1.5),
        shape(2, f64::NAN),
    ] {
        assert!(matches!(
            bevel_edges_shaped(&c, &[edge], 0.2, bad),
            Err(MeshError::InvalidParameter { .. })
        ));
    }
    assert!(bevel_edges_shaped(&c, &[edge], 0.2, shape(MAX_BEVEL_SEGMENTS, 1.0)).is_ok());
}

#[test]
fn results_are_deterministic() {
    let c = cube();
    let all = all_edges(&c);
    let run = || bevel_edges_shaped(&c, &all, 0.3, shape(4, 0.8)).unwrap();
    assert_eq!(run(), run());
}

#[test]
fn the_corner_pole_lies_close_to_a_sphere_patch() {
    // Box corner at (1, 1, 1), radius w: the pole of the sphere patch is at
    // 1 - w (1 - 1/√3) on every axis, i.e. about 0.423 w away from the corner along each axis.
    let c = cube();
    let w = 0.3;
    let r = bevel_edges_shaped(&c, &all_edges(&c), w, shape(2, 1.0)).unwrap();
    let corner = DVec3::ONE;
    let pole = (0..r.mesh.vertex_count())
        .map(|i| r.mesh.position(space3d_mesh::VertexId::from_index(i)))
        .min_by(|a, b| a.distance(corner).total_cmp(&b.distance(corner)))
        .unwrap();
    let expected = 1.0 - w * (1.0 - 1.0 / 3f64.sqrt());
    for axis in [pole.x, pole.y, pole.z] {
        assert!((axis - expected).abs() < 0.02, "{pole:?} vs {expected}");
    }
}
