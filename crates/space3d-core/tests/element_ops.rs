//! Edge and vertex selection and the operators that use it.

use glam::{DMat4, DVec3};
use space3d_core::{
    AddNode, BevelShape, Element, ElementSelection, History, MeshOp, NodeId, NodeKind,
    PrimitiveKind, RegionMode, Scene, bevel_selected_edges, bevel_selected_vertices, edge_key,
    edit_faces, edit_faces_shaped, elements_centroid, find_halfedge, halfedge_key,
    transform_elements,
};

fn scene_with_cube() -> (Scene, NodeId) {
    let mut scene = Scene::new();
    let id = scene.allocate_id();
    History::default()
        .execute(
            &mut scene,
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    (scene, id)
}

fn vertex_at(p: DVec3) -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.vertices()
        .find(|&v| (cube.position(v) - p).length() < 1e-9)
        .unwrap()
        .index() as u32
}

/// The edge of the cube along +X at the top front (y = 1, z = 1).
fn top_front() -> (u32, u32) {
    edge_key(
        vertex_at(DVec3::new(-1.0, 1.0, 1.0)),
        vertex_at(DVec3::new(1.0, 1.0, 1.0)),
    )
}

#[test]
fn an_edge_is_found_from_either_end_and_keeps_its_name() {
    let cube = PrimitiveKind::Cube.mesh();
    let (a, b) = top_front();
    assert_eq!(edge_key(b, a), (a, b), "order does not matter");
    let h = find_halfedge(cube, (a, b)).expect("the cube has this edge");
    assert_eq!(halfedge_key(cube, h), (a, b));
    // Two opposite corners of a cube are not joined; nor is a vertex with itself or a missing one.
    assert!(
        find_halfedge(
            cube,
            edge_key(vertex_at(DVec3::ONE), vertex_at(DVec3::NEG_ONE))
        )
        .is_none()
    );
    assert!(find_halfedge(cube, (a, a)).is_none());
    assert!(find_halfedge(cube, (a, 99)).is_none());
    // Every half-edge of the mesh gives back an edge that is found.
    for i in 0..cube.halfedge_count() {
        let h = space3d_core::HalfEdgeId::from_index(i);
        assert!(find_halfedge(cube, halfedge_key(cube, h)).is_some());
    }
}

#[test]
fn toggling_elements_keeps_one_kind_on_one_node() {
    let mut sel = ElementSelection::default();
    let mut scene = Scene::new();
    let (n0, n1) = (scene.allocate_id(), scene.allocate_id());
    assert!(sel.is_empty() && sel.of(Some(n0)).is_none());
    sel.toggle(n0, Element::Vertex(3));
    sel.toggle(n0, Element::Vertex(5));
    assert_eq!(sel.vertices, [3, 5]);
    sel.toggle(n0, Element::Vertex(3));
    assert_eq!(sel.vertices, [5], "toggling twice removes");
    assert!(sel.of(Some(n0)).is_some() && sel.of(Some(n1)).is_none() && sel.of(None).is_none());
    // The other kind starts afresh, and so does another node.
    sel.toggle(n0, Element::Edge((1, 2)));
    assert!(sel.vertices.is_empty() && sel.edges == [(1, 2)]);
    sel.toggle(n1, Element::Edge((3, 4)));
    assert!((sel.node, sel.edges.as_slice()) == (Some(n1), [(3, 4)].as_slice()));
    sel.set(n1, Element::Edge((5, 6)));
    assert_eq!(sel.edges, [(5, 6)], "set replaces");
    sel.toggle(n1, Element::Edge((5, 6)));
    assert!(
        sel.is_empty() && sel.node.is_none(),
        "emptied: no node either"
    );
}

#[test]
fn elements_that_do_not_exist_are_dropped() {
    let cube = PrimitiveKind::Cube.mesh();
    let mut sel = ElementSelection::default();
    let n = Scene::new().allocate_id();
    sel.toggle(n, Element::Edge(top_front()));
    sel.toggle(n, Element::Edge((0, 99)));
    sel.retain_existing(cube);
    assert_eq!(sel.edges, [top_front()]);
    let mut sel = ElementSelection::default();
    sel.toggle(n, Element::Vertex(2));
    sel.toggle(n, Element::Vertex(99));
    sel.retain_existing(cube);
    assert_eq!(sel.vertices, [2]);
    sel.vertices.clear();
    sel.retain_existing(cube);
    assert!(sel.node.is_none());
}

#[test]
fn moving_vertices_moves_only_those_and_edges_move_their_two_ends() {
    let (scene, id) = scene_with_cube();
    let cube = PrimitiveKind::Cube.mesh();
    let up = DMat4::from_translation(DVec3::Y);
    let mut sel = ElementSelection::default();
    sel.toggle(id, Element::Vertex(vertex_at(DVec3::ONE)));
    let moved = transform_elements(&scene, id, &sel, up).unwrap();
    moved.validate().unwrap();
    for v in cube.vertices() {
        let was = cube.position(v);
        let expected = if was == DVec3::ONE {
            was + DVec3::Y
        } else {
            was
        };
        assert_eq!(moved.position(v), expected);
    }

    let mut sel = ElementSelection::default();
    sel.toggle(id, Element::Edge(top_front()));
    let moved = transform_elements(&scene, id, &sel, up).unwrap();
    let displaced = cube
        .vertices()
        .filter(|&v| moved.position(v) != cube.position(v))
        .count();
    assert_eq!(displaced, 2);
    // Two edges sharing a corner move that corner once.
    let (a, b) = top_front();
    let c = vertex_at(DVec3::new(1.0, 1.0, -1.0));
    sel.toggle(id, Element::Edge(edge_key(b, c)));
    let moved = transform_elements(&scene, id, &sel, up).unwrap();
    for v in [a, b, c] {
        let v = space3d_core::VertexId::from_index(v as usize);
        assert_eq!(moved.position(v), cube.position(v) + DVec3::Y);
    }
}

#[test]
fn the_pivot_is_the_average_of_the_distinct_vertices() {
    let (scene, id) = scene_with_cube();
    let mut sel = ElementSelection::default();
    assert!(
        elements_centroid(&scene, id, &sel).is_none(),
        "nothing selected"
    );
    sel.toggle(id, Element::Edge(top_front()));
    let c = elements_centroid(&scene, id, &sel).unwrap();
    assert!((c - DVec3::new(0.0, 1.0, 1.0)).length() < 1e-12, "{c:?}");
    // A second edge sharing a vertex: three distinct vertices, not four.
    let (_, b) = top_front();
    sel.toggle(
        id,
        Element::Edge(edge_key(b, vertex_at(DVec3::new(1.0, 1.0, -1.0)))),
    );
    let c = elements_centroid(&scene, id, &sel).unwrap();
    assert!(
        (c - DVec3::new(1.0 / 3.0, 1.0, 1.0 / 3.0)).length() < 1e-12,
        "{c:?}"
    );
    let mut bad = ElementSelection::default();
    bad.toggle(id, Element::Vertex(99));
    assert!(elements_centroid(&scene, id, &bad).is_none());
    assert!(transform_elements(&scene, id, &bad, DMat4::IDENTITY).is_err());
}

#[test]
fn bevelling_chosen_edges_adds_faces_and_refuses_bad_input() {
    let (mut scene, id) = scene_with_cube();
    let unused = scene.allocate_id();
    let cube = PrimitiveKind::Cube.mesh();
    let one = bevel_selected_edges(&scene, id, &[top_front()], 0.2, BevelShape::default()).unwrap();
    one.validate().unwrap();
    assert!(one.face_count() > cube.face_count());
    // All twelve edges: the whole cube is bevelled and gets more faces than one edge does.
    let all: Vec<_> = (0..cube.halfedge_count())
        .map(|i| halfedge_key(cube, space3d_core::HalfEdgeId::from_index(i)))
        .collect();
    let every = bevel_selected_edges(&scene, id, &all, 0.2, BevelShape::default()).unwrap();
    every.validate().unwrap();
    assert!(every.face_count() > one.face_count());
    // Refused: nothing selected, a missing edge, a zero or negative width.
    assert!(bevel_selected_edges(&scene, id, &[], 0.2, BevelShape::default()).is_err());
    assert!(bevel_selected_edges(&scene, id, &[(0, 99)], 0.2, BevelShape::default()).is_err());
    assert!(bevel_selected_edges(&scene, id, &[top_front()], 0.0, BevelShape::default()).is_err());
    assert!(bevel_selected_edges(&scene, id, &[top_front()], -0.1, BevelShape::default()).is_err());
    assert!(
        bevel_selected_edges(&scene, unused, &[top_front()], 0.1, BevelShape::default()).is_err()
    );
}

#[test]
fn bevelling_chosen_vertices_cuts_the_corners_and_refuses_bad_input() {
    let (mut scene, id) = scene_with_cube();
    let unused = scene.allocate_id();
    let cube = PrimitiveKind::Cube.mesh();
    let shape = BevelShape::default();
    let one = bevel_selected_vertices(&scene, id, &[0], 0.2, shape).unwrap();
    one.validate().unwrap();
    // One corner: a triangle cap, and its three faces gain a side.
    assert_eq!(one.face_count(), cube.face_count() + 1);
    let all: Vec<u32> = (0..cube.vertex_count() as u32).collect();
    let every = bevel_selected_vertices(&scene, id, &all, 0.2, shape).unwrap();
    assert_eq!(every.face_count(), cube.face_count() + 8);
    // Round corners and a different shape are passed on.
    let round = BevelShape {
        segments: 4,
        profile: 1.0,
    };
    let r = bevel_selected_vertices(&scene, id, &[0], 0.2, round).unwrap();
    assert!(r.face_count() > one.face_count());
    // Refused: nothing selected, a missing vertex, zero / negative width, unknown node.
    assert!(bevel_selected_vertices(&scene, id, &[], 0.2, shape).is_err());
    assert!(bevel_selected_vertices(&scene, id, &[99], 0.2, shape).is_err());
    assert!(bevel_selected_vertices(&scene, id, &[0], 0.0, shape).is_err());
    assert!(bevel_selected_vertices(&scene, id, &[0], -0.1, shape).is_err());
    assert!(bevel_selected_vertices(&scene, unused, &[0], 0.1, shape).is_err());
}

#[test]
fn a_boundary_edge_is_found_whichever_way_its_only_half_edge_runs() {
    use space3d_core::HalfEdgeMesh;
    let quad = HalfEdgeMesh::from_polygons(
        &[DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y],
        &[[0u32, 1, 2, 3]],
    )
    .unwrap();
    // The half-edges run 0>1, 1>2, 2>3 and 3>0: the names (0, 3) and (0, 1) need both searches.
    for key in [(0, 1), (1, 2), (2, 3), (0, 3)] {
        let h = find_halfedge(&quad, key).unwrap_or_else(|| panic!("{key:?}"));
        assert_eq!(halfedge_key(&quad, h), key);
    }
    assert!(
        find_halfedge(&quad, (0, 2)).is_none(),
        "a diagonal is not an edge"
    );
    // A boundary edge cannot be bevelled, and the selection can still hold it.
    let mut sel = ElementSelection::default();
    sel.toggle(Scene::new().allocate_id(), Element::Edge((0, 3)));
    sel.retain_existing(&quad);
    assert_eq!(sel.edges, [(0, 3)]);
}

#[test]
fn segments_and_profile_reach_the_bevel_of_edges_and_faces() {
    let (scene, id) = scene_with_cube();
    let shape = BevelShape {
        segments: 3,
        profile: 1.0,
    };
    let one = bevel_selected_edges(&scene, id, &[top_front()], 0.2, shape).unwrap();
    let flat =
        bevel_selected_edges(&scene, id, &[top_front()], 0.2, BevelShape::default()).unwrap();
    // Three strips instead of one, and two more profile points at each end.
    assert_eq!(one.face_count(), flat.face_count() + 2);
    assert_eq!(one.vertex_count(), flat.vertex_count() + 4);
    assert!(
        bevel_selected_edges(
            &scene,
            id,
            &[top_front()],
            0.2,
            BevelShape {
                segments: 0,
                profile: 1.0
            }
        )
        .is_err()
    );

    let top = scene
        .node(id)
        .unwrap()
        .base_mesh()
        .unwrap()
        .faces()
        .next()
        .unwrap()
        .index() as u32;
    let by_faces = edit_faces_shaped(
        &scene,
        id,
        &[top],
        MeshOp::Bevel,
        0.1,
        RegionMode::Region,
        shape,
    )
    .unwrap();
    let plain = edit_faces(&scene, id, &[top], MeshOp::Bevel, 0.1, RegionMode::Region).unwrap();
    assert!(by_faces.mesh.face_count() > plain.mesh.face_count());
    assert_eq!(
        by_faces.faces, plain.faces,
        "the shrunk face stays selected"
    );
}
