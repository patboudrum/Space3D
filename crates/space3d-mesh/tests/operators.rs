//! Extrude / inset / bevel must return valid manifold meshes with the expected topology and
//! geometry, and refuse what they cannot do without panicking.

use glam::DVec3;
use space3d_mesh::{
    FaceId, HalfEdgeId, HalfEdgeMesh, MeshError, RegionMode, bevel_edges, extrude_faces,
    inset_faces, primitives, region_border,
};

fn cube() -> HalfEdgeMesh {
    primitives::cube(2.0).unwrap()
}

fn plane() -> HalfEdgeMesh {
    primitives::plane(4.0, 4.0, 4, 4).unwrap()
}

fn face_facing(m: &HalfEdgeMesh, dir: DVec3) -> FaceId {
    m.faces()
        .find(|&f| m.face_normal(f).dot(dir) > 0.99)
        .expect("a face looks that way")
}

fn assert_closed_sphere_like(m: &HalfEdgeMesh) {
    m.validate().unwrap();
    assert!(m.is_closed());
    assert_eq!(m.euler_characteristic(), 2);
    assert!(m.signed_volume() > 0.0, "faces must point outward");
}

/// `(vertices, faces)`.
fn counts(m: &HalfEdgeMesh) -> (usize, usize) {
    (m.vertex_count(), m.face_count())
}

#[test]
fn extrude_top_of_cube_adds_a_box() {
    let c = cube();
    let top = face_facing(&c, DVec3::Y);
    let r = extrude_faces(&c, &[top], 1.0, RegionMode::Region).unwrap();
    assert_closed_sphere_like(&r.mesh);
    assert_eq!(counts(&r.mesh), (12, 10));
    assert!((r.mesh.signed_volume() - 12.0).abs() < 1e-9);
    assert_eq!(r.faces, vec![top], "the moved face keeps its index");
    let (_, hi) = r.mesh.bounds().unwrap();
    assert!((hi.y - 2.0).abs() < 1e-12);
    assert!((r.mesh.face_area(top) - 4.0).abs() < 1e-12);
    assert!(r.mesh.face_normal(top).dot(DVec3::Y) > 0.999);
}

#[test]
fn extrude_inwards_digs_a_pit() {
    let c = cube();
    let top = face_facing(&c, DVec3::Y);
    let r = extrude_faces(&c, &[top], -0.5, RegionMode::Region).unwrap();
    assert_closed_sphere_like(&r.mesh);
    assert!((r.mesh.signed_volume() - 6.0).abs() < 1e-9);
}

#[test]
fn extrude_region_keeps_inner_edges_and_individual_does_not() {
    let p = plane();
    // Two faces sharing an edge.
    let two = [FaceId::from_index(0), FaceId::from_index(1)];
    let region = extrude_faces(&p, &two, 0.5, RegionMode::Region).unwrap();
    region.mesh.validate().unwrap();
    // 6 border edges -> 6 walls; the shared edge is inside the region.
    assert_eq!(region.mesh.face_count(), 16 + 6);
    assert_eq!(region.mesh.boundary_edge_count(), p.boundary_edge_count());
    let single = extrude_faces(&p, &two, 0.5, RegionMode::Individual).unwrap();
    single.mesh.validate().unwrap();
    // 2 faces x 4 walls, the two walls on the shared edge face each other.
    assert_eq!(single.mesh.face_count(), 16 + 8);
    assert_eq!(single.mesh.boundary_edge_count(), p.boundary_edge_count());
}

#[test]
fn extrude_a_whole_closed_region_has_no_normal() {
    let c = cube();
    let all: Vec<_> = c.faces().collect();
    let err = extrude_faces(&c, &all, 1.0, RegionMode::Region).unwrap_err();
    assert!(matches!(err, MeshError::InvalidSelection { .. }), "{err}");
    // Individually it is fine: six boxes glued into a valid (self-overlapping) shell.
    let r = extrude_faces(&c, &all, 0.5, RegionMode::Individual).unwrap();
    r.mesh.validate().unwrap();
}

#[test]
fn extrude_curved_region_on_a_sphere_stays_valid() {
    let s = primitives::uv_sphere(1.0, 16, 8).unwrap();
    let top = s
        .faces()
        .filter(|&f| s.face_centroid(f).y > 0.7)
        .collect::<Vec<_>>();
    assert!(top.len() >= 8);
    let r = extrude_faces(&s, &top, 0.3, RegionMode::Region).unwrap();
    assert_closed_sphere_like(&r.mesh);
    assert!(r.mesh.signed_volume() > s.signed_volume());
}

#[test]
fn inset_top_of_cube() {
    let c = cube();
    let top = face_facing(&c, DVec3::Y);
    let r = inset_faces(&c, &[top], 0.5, RegionMode::Individual).unwrap();
    assert_closed_sphere_like(&r.mesh);
    assert_eq!(counts(&r.mesh), (12, 10));
    assert!((r.mesh.signed_volume() - 8.0).abs() < 1e-9, "inset is flat");
    assert!(
        (r.mesh.face_area(top) - 1.0).abs() < 1e-12,
        "(2 - 2 * 0.5)^2"
    );
    assert_eq!(r.faces, vec![top]);
}

#[test]
fn inset_region_only_moves_the_border() {
    let p = plane();
    // The 2 x 2 block of faces in the middle of the 4 x 4 grid.
    let block: Vec<_> = p
        .faces()
        .filter(|&f| {
            let c = p.face_centroid(f);
            c.x.abs() < 1.1 && c.z.abs() < 1.1
        })
        .collect();
    assert_eq!(block.len(), 4);
    let r = inset_faces(&p, &block, 0.25, RegionMode::Region).unwrap();
    r.mesh.validate().unwrap();
    // The central vertex is shared by the four selected faces: it is kept, not duplicated.
    assert_eq!(r.mesh.vertex_count(), p.vertex_count() + 8);
    assert_eq!(r.mesh.face_count(), 16 + 8);
    let area: f64 = block.iter().map(|&f| r.mesh.face_area(f)).sum();
    assert!((area - 2.25).abs() < 1e-9, "a 1.5 x 1.5 square remains");
    let individual = inset_faces(&p, &block, 0.25, RegionMode::Individual).unwrap();
    individual.mesh.validate().unwrap();
    assert_eq!(individual.mesh.face_count(), 16 + 16);
}

#[test]
fn inset_too_deep_is_refused() {
    let c = cube();
    let top = face_facing(&c, DVec3::Y);
    for t in [1.0, 1.5, 10.0] {
        let err = inset_faces(&c, &[top], t, RegionMode::Individual).unwrap_err();
        assert!(
            matches!(err, MeshError::InvalidParameter { .. }),
            "{t}: {err}"
        );
    }
    assert!(inset_faces(&c, &[top], -0.1, RegionMode::Individual).is_err());
}

fn edge_between(m: &HalfEdgeMesh, a: DVec3, b: DVec3) -> HalfEdgeId {
    (0..m.halfedge_count())
        .map(HalfEdgeId::from_index)
        .find(|&h| {
            (m.position(m.origin(h)) - a).length() < 1e-9
                && (m.position(m.target(h)) - b).length() < 1e-9
        })
        .expect("edge exists")
}

#[test]
fn bevel_one_edge_of_a_cube_cuts_a_prism() {
    let c = cube();
    let edge = edge_between(&c, DVec3::new(1.0, 1.0, -1.0), DVec3::new(1.0, 1.0, 1.0));
    let r = bevel_edges(&c, &[edge], 0.3).unwrap();
    assert_closed_sphere_like(&r.mesh);
    // Each end vertex splits in two: 8 + 2 vertices; one strip appended.
    assert_eq!(counts(&r.mesh), (10, 7));
    assert_eq!(r.faces.len(), 1);
    // A triangular prism of leg 0.3 and length 2 is gone.
    assert!((r.mesh.signed_volume() - (8.0 - 0.3 * 0.3 / 2.0 * 2.0)).abs() < 1e-9);
    // Either half-edge of the edge selects the same edge.
    let twin = c.twin(edge).unwrap();
    assert_eq!(bevel_edges(&c, &[twin], 0.3).unwrap().mesh, r.mesh);
}

#[test]
fn bevel_all_edges_of_a_cube_makes_a_chamfered_cube() {
    let c = cube();
    let all: Vec<_> = (0..c.halfedge_count())
        .map(HalfEdgeId::from_index)
        .collect();
    let r = bevel_edges(&c, &all, 0.25).unwrap();
    assert_closed_sphere_like(&r.mesh);
    // 6 shrunk faces + 12 strips + 8 corner triangles; every face has 4 corners x 1 vertex.
    assert_eq!(counts(&r.mesh), (24, 26));
    assert_eq!(r.faces.len(), 12 + 8);
    // The big faces are squares of side 2 - 2 * 0.25.
    let top = face_facing(&c, DVec3::Y);
    assert!((r.mesh.face_area(top) - 1.5 * 1.5).abs() < 1e-12);
    assert!(r.mesh.signed_volume() < 8.0 && r.mesh.signed_volume() > 6.0);
}

#[test]
fn bevel_the_rim_of_a_cylinder() {
    let c = primitives::cylinder(1.0, 2.0, 16).unwrap();
    let cap = c.faces().max_by_key(|&f| c.face_vertices(f).len()).unwrap();
    let rim: Vec<_> = c.face_halfedges(cap);
    assert_eq!(rim.len(), 16);
    let r = bevel_edges(&c, &rim, 0.2).unwrap();
    assert_closed_sphere_like(&r.mesh);
    assert_eq!(r.faces.len(), 16, "16 strips, no corner caps");
    assert!(r.mesh.signed_volume() < c.signed_volume());
}

#[test]
fn bevel_refuses_unsupported_input_without_panicking() {
    let c = cube();
    let edge = edge_between(&c, DVec3::new(1.0, 1.0, -1.0), DVec3::new(1.0, 1.0, 1.0));
    for w in [2.0, 2.5, 50.0] {
        let err = bevel_edges(&c, &[edge], w).unwrap_err();
        assert!(
            matches!(err, MeshError::InvalidParameter { .. }),
            "{w}: {err}"
        );
    }
    // A wide but still sensible cut is accepted: prism of leg 1.5.
    let wide = bevel_edges(&c, &[edge], 1.5).unwrap();
    assert!((wide.mesh.signed_volume() - (8.0 - 1.5 * 1.5)).abs() < 1e-9);
    assert!(matches!(
        bevel_edges(&c, &[], 0.1),
        Err(MeshError::InvalidSelection { .. })
    ));

    let p = plane();
    let boundary = (0..p.halfedge_count())
        .map(HalfEdgeId::from_index)
        .find(|&h| p.twin(h).is_none())
        .unwrap();
    assert!(matches!(
        bevel_edges(&p, &[boundary], 0.1),
        Err(MeshError::InvalidSelection { .. })
    ));
    let inner = (0..p.halfedge_count())
        .map(HalfEdgeId::from_index)
        .find(|&h| p.twin(h).is_some())
        .unwrap();
    assert!(
        bevel_edges(&p, &[inner], 0.1).is_err(),
        "an edge touching the open border is not supported"
    );

    // One edge into a vertex of valence 4 (sphere pole region is valence > 3).
    let s = primitives::uv_sphere(1.0, 8, 4).unwrap();
    let equator = s
        .faces()
        .flat_map(|f| s.face_halfedges(f))
        .find(|&h| {
            s.valence(s.origin(h)) == 4 && s.valence(s.target(h)) == 4 && s.twin(h).is_some()
        })
        .unwrap();
    assert!(matches!(
        bevel_edges(&s, &[equator], 0.01),
        Err(MeshError::Unsupported { .. })
    ));
}

#[test]
fn invalid_parameters_and_selections_are_rejected() {
    let c = cube();
    let top = face_facing(&c, DVec3::Y);
    for d in [0.0, f64::NAN, f64::INFINITY] {
        assert!(
            extrude_faces(&c, &[top], d, RegionMode::Region).is_err(),
            "{d}"
        );
        assert!(
            inset_faces(&c, &[top], d, RegionMode::Region).is_err(),
            "{d}"
        );
    }
    assert!(extrude_faces(&c, &[], 1.0, RegionMode::Region).is_err());
    assert!(extrude_faces(&c, &[top, top], 1.0, RegionMode::Region).is_err());
    assert!(extrude_faces(&c, &[FaceId::from_index(99)], 1.0, RegionMode::Region).is_err());
}

#[test]
fn operators_chain_and_are_deterministic() {
    let run = || {
        let c = cube();
        let top = face_facing(&c, DVec3::Y);
        let a = inset_faces(&c, &[top], 0.4, RegionMode::Individual).unwrap();
        let b = extrude_faces(&a.mesh, &a.faces, 0.8, RegionMode::Region).unwrap();
        let edges = b.mesh.face_halfedges(b.faces[0]);
        bevel_edges(&b.mesh, &edges, 0.1).unwrap()
    };
    let (first, second) = (run(), run());
    assert_eq!(first, second);
    assert_closed_sphere_like(&first.mesh);
}

#[test]
fn region_border_lists_only_the_outline_of_the_selection() {
    let c = cube();
    let (top, front, bottom) = (
        face_facing(&c, DVec3::Y),
        face_facing(&c, DVec3::Z),
        face_facing(&c, DVec3::NEG_Y),
    );
    assert_eq!(region_border(&c, &[top]).len(), 4, "one face: its 4 edges");
    // Two faces sharing an edge: 8 edges minus the shared one, seen from both sides.
    let two = region_border(&c, &[top, front]);
    assert_eq!(two.len(), 6);
    for &h in &two {
        let twin = c.twin(h).expect("closed mesh");
        assert!(
            ![top, front].contains(&c.face_of(twin)),
            "a border edge faces an unselected face"
        );
    }
    assert_eq!(region_border(&c, &[top, bottom]).len(), 8, "apart: 4 + 4");
    let all: Vec<FaceId> = c.faces().collect();
    assert!(
        region_border(&c, &all).is_empty(),
        "closed region: no border"
    );
    assert!(region_border(&c, &[]).is_empty());
    assert_eq!(
        region_border(&c, &[top, FaceId::from_index(99)]).len(),
        4,
        "faces that do not exist are ignored"
    );
}

#[test]
fn bevelling_the_border_of_two_faces_keeps_their_shared_edge() {
    let c = cube();
    let (top, front) = (face_facing(&c, DVec3::Y), face_facing(&c, DVec3::Z));
    let border = region_border(&c, &[top, front]);
    let result = bevel_edges(&c, &border, 0.2).unwrap();
    assert_closed_sphere_like(&result.mesh);
    // The shared edge (0,1,1)-(…) still joins the top and the front face: they stay adjacent.
    let shared = result
        .mesh
        .face_halfedges(top)
        .into_iter()
        .filter_map(|h| result.mesh.twin(h))
        .any(|t| result.mesh.face_of(t) == front);
    assert!(shared, "the inner edge was not bevelled");
}
