//! Modeling symmetry: an edit of a face, edge or vertex also edits its mirror image (ADR-0134).

use glam::{DMat4, DVec3};
use space3d_core::{
    AddNode, Axis, Element, ElementSelection, History, MeshOp, NodeId, NodeKind, PrimitiveKind,
    Scene, SetMesh, SharedMesh, edge_key, edit_faces, mirrored_elements, mirrored_faces,
    transform_elements_symmetric, transform_faces, transform_faces_symmetric,
};
use space3d_mesh::{HalfEdgeMesh, RegionMode, primitives};

fn scene_with(mesh: Option<HalfEdgeMesh>) -> (Scene, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(id, "Obj", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    if let Some(mesh) = mesh {
        history
            .execute(&mut scene, SetMesh::new(id, SharedMesh::new(mesh)))
            .unwrap();
    }
    (scene, id)
}

fn mesh_of(scene: &Scene, id: NodeId) -> &HalfEdgeMesh {
    scene.node(id).unwrap().base_mesh().unwrap()
}

/// The face of the node whose centre is at `centre`.
fn face_at(scene: &Scene, id: NodeId, centre: DVec3) -> u32 {
    let n = mesh_of(scene, id).face_count() as u32;
    (0..n)
        .find(|&f| {
            scene
                .node(id)
                .unwrap()
                .face_centroid(f)
                .is_some_and(|c| c.distance(centre) < 1e-9)
        })
        .expect("a face there")
}

/// The vertex of the node at `p`.
fn vertex_at(mesh: &HalfEdgeMesh, p: DVec3) -> u32 {
    mesh.vertices()
        .find(|&v| mesh.position(v).distance(p) < 1e-9)
        .expect("a vertex there")
        .index() as u32
}

fn positions(mesh: &HalfEdgeMesh) -> Vec<DVec3> {
    mesh.positions().to_vec()
}

#[test]
fn no_axis_changes_nothing() {
    let (scene, id) = scene_with(None);
    let right = face_at(&scene, id, DVec3::X);
    assert_eq!(mirrored_faces(&scene, id, &[right], None).unwrap(), [right]);
    let delta = DMat4::from_translation(DVec3::new(0.5, 0.0, 0.0));
    let plain = transform_faces(&scene, id, &[right], delta).unwrap();
    let same = transform_faces_symmetric(&scene, id, &[right], delta, None).unwrap();
    assert_eq!(positions(plain.mesh()), positions(same.mesh()));
}

#[test]
fn a_face_gets_its_mirror_image_after_itself() {
    let (scene, id) = scene_with(None);
    let right = face_at(&scene, id, DVec3::X);
    let left = face_at(&scene, id, -DVec3::X);
    assert_eq!(
        mirrored_faces(&scene, id, &[right], Some(Axis::X)).unwrap(),
        [right, left]
    );
    assert_eq!(
        mirrored_faces(&scene, id, &[left], Some(Axis::X)).unwrap(),
        [left, right]
    );
}

#[test]
fn both_sides_selected_stay_two_and_a_face_on_the_plane_is_its_own_image() {
    let (scene, id) = scene_with(None);
    let right = face_at(&scene, id, DVec3::X);
    let left = face_at(&scene, id, -DVec3::X);
    let top = face_at(&scene, id, DVec3::Y);
    assert_eq!(
        mirrored_faces(&scene, id, &[right, left], Some(Axis::X)).unwrap(),
        [right, left]
    );
    assert_eq!(
        mirrored_faces(&scene, id, &[top], Some(Axis::X)).unwrap(),
        [top]
    );
    // Along another axis the right face is its own image.
    assert_eq!(
        mirrored_faces(&scene, id, &[right], Some(Axis::Y)).unwrap(),
        [right]
    );
}

#[test]
fn moving_a_face_moves_its_mirror_image_the_other_way() {
    let (scene, id) = scene_with(None);
    let right = face_at(&scene, id, DVec3::X);
    let delta = DMat4::from_translation(DVec3::new(0.5, 0.25, 0.0));
    let out = transform_faces_symmetric(&scene, id, &[right], delta, Some(Axis::X)).unwrap();
    let before = mesh_of(&scene, id);
    for (v, p) in before.vertices().zip(before.positions()) {
        let moved = out.mesh().position(v);
        let expected = if p.x > 0.0 {
            *p + DVec3::new(0.5, 0.25, 0.0)
        } else {
            *p + DVec3::new(-0.5, 0.25, 0.0)
        };
        assert!(moved.distance(expected) < 1e-12, "{p:?} -> {moved:?}");
    }
    // The result is symmetric again.
    let mirrored: Vec<DVec3> = out
        .mesh()
        .positions()
        .iter()
        .map(|p| DVec3::new(-p.x, p.y, p.z))
        .collect();
    for m in mirrored {
        assert!(out.mesh().positions().iter().any(|p| p.distance(m) < 1e-12));
    }
}

#[test]
fn a_rotation_is_mirrored_too() {
    let (scene, id) = scene_with(None);
    let right = face_at(&scene, id, DVec3::X);
    let delta = DMat4::from_rotation_z(0.3);
    let out = transform_faces_symmetric(&scene, id, &[right], delta, Some(Axis::X)).unwrap();
    let positions = out.mesh().positions();
    for p in positions {
        let m = DVec3::new(-p.x, p.y, p.z);
        assert!(positions.iter().any(|q| q.distance(m) < 1e-9), "{p:?}");
    }
}

#[test]
fn both_sides_selected_each_move_by_the_transform_given() {
    let (scene, id) = scene_with(None);
    let right = face_at(&scene, id, DVec3::X);
    let left = face_at(&scene, id, -DVec3::X);
    let delta = DMat4::from_translation(DVec3::new(0.0, 0.5, 0.0));
    let plain = transform_faces(&scene, id, &[right, left], delta).unwrap();
    let out = transform_faces_symmetric(&scene, id, &[right, left], delta, Some(Axis::X)).unwrap();
    assert_eq!(positions(plain.mesh()), positions(out.mesh()));
}

#[test]
fn a_vertex_on_the_plane_stays_on_it() {
    // Cylinder of 8 sides: two ring vertices per ring lie on the plane z = 0.
    let (scene, id) = scene_with(Some(primitives::cylinder(1.0, 2.0, 8).unwrap()));
    let mesh = mesh_of(&scene, id);
    let on_plane = vertex_at(mesh, DVec3::new(1.0, 1.0, 0.0));
    let off_plane = mesh
        .vertices()
        .find(|&v| mesh.position(v).distance(DVec3::new(1.0, 1.0, 0.0)) > 0.1)
        .unwrap();
    let mut sel = ElementSelection::default();
    sel.set(id, Element::Vertex(on_plane));
    let delta = DMat4::from_translation(DVec3::new(0.0, 0.5, 0.75));
    let out = transform_elements_symmetric(&scene, id, &sel, delta, Some(Axis::Z)).unwrap();
    let moved = out
        .mesh()
        .position(space3d_mesh::VertexId::from_index(on_plane as usize));
    assert!(
        moved.distance(DVec3::new(1.0, 1.5, 0.0)) < 1e-12,
        "{moved:?}"
    );
    // An unrelated vertex did not move.
    assert_eq!(out.mesh().position(off_plane), mesh.position(off_plane));
}

#[test]
fn a_vertex_and_an_edge_get_their_counterparts() {
    let (scene, id) = scene_with(None);
    let mesh = mesh_of(&scene, id);
    let a = vertex_at(mesh, DVec3::new(1.0, 1.0, 1.0));
    let b = vertex_at(mesh, DVec3::new(1.0, 1.0, -1.0));
    let (ma, mb) = (
        vertex_at(mesh, DVec3::new(-1.0, 1.0, 1.0)),
        vertex_at(mesh, DVec3::new(-1.0, 1.0, -1.0)),
    );
    let mut sel = ElementSelection::default();
    sel.set(id, Element::Edge(edge_key(a, b)));
    let both = mirrored_elements(&scene, id, &sel, Some(Axis::X)).unwrap();
    assert_eq!(both.edges, [edge_key(a, b), edge_key(ma, mb)]);
    let mut sel = ElementSelection::default();
    sel.set(id, Element::Vertex(a));
    let both = mirrored_elements(&scene, id, &sel, Some(Axis::X)).unwrap();
    assert_eq!(both.vertices, [a, ma]);
    // Moving the vertex moves its image by the mirrored delta.
    let delta = DMat4::from_translation(DVec3::new(0.25, 0.5, 0.0));
    let out = transform_elements_symmetric(&scene, id, &sel, delta, Some(Axis::X)).unwrap();
    let at = |v: u32| {
        out.mesh()
            .position(space3d_mesh::VertexId::from_index(v as usize))
    };
    assert!(at(a).distance(DVec3::new(1.25, 1.5, 1.0)) < 1e-12);
    assert!(at(ma).distance(DVec3::new(-1.25, 1.5, 1.0)) < 1e-12);
}

#[test]
fn a_mesh_that_is_not_symmetric_edits_as_usual() {
    let mut cuboid = primitives::cuboid(DVec3::new(2.0, 2.0, 2.0)).unwrap();
    // Shift the whole mesh off the plane: no vertex has a reflection any more.
    let all: Vec<_> = cuboid.vertices().collect();
    cuboid = cuboid
        .with_moved_vertices(&all, |p| p + DVec3::new(5.0, 0.0, 0.0))
        .unwrap();
    let (scene, id) = scene_with(Some(cuboid));
    let right = face_at(&scene, id, DVec3::new(6.0, 0.0, 0.0));
    assert_eq!(
        mirrored_faces(&scene, id, &[right], Some(Axis::X)).unwrap(),
        [right]
    );
    let delta = DMat4::from_translation(DVec3::new(0.5, 0.0, 0.0));
    let plain = transform_faces(&scene, id, &[right], delta).unwrap();
    let out = transform_faces_symmetric(&scene, id, &[right], delta, Some(Axis::X)).unwrap();
    assert_eq!(positions(plain.mesh()), positions(out.mesh()));
}

#[test]
fn an_extrusion_of_the_expanded_selection_is_symmetric() {
    let (scene, id) = scene_with(None);
    let right = face_at(&scene, id, DVec3::X);
    let faces = mirrored_faces(&scene, id, &[right], Some(Axis::X)).unwrap();
    let edit = edit_faces(
        &scene,
        id,
        &faces,
        MeshOp::Extrude,
        0.5,
        RegionMode::Individual,
    )
    .unwrap();
    let positions = edit.mesh.mesh().positions();
    assert!(
        positions
            .iter()
            .any(|p| p.distance(DVec3::new(1.5, 1.0, 1.0)) < 1e-9)
    );
    assert!(
        positions
            .iter()
            .any(|p| p.distance(DVec3::new(-1.5, 1.0, 1.0)) < 1e-9)
    );
    assert_eq!(edit.faces.len(), 2);
}

#[test]
fn counterparts_are_found_by_position_whatever_the_vertex_order() {
    let (points, polygons) = primitives::cube(2.0).unwrap().to_polygons();
    let n = points.len() as u32;
    let shuffled: Vec<DVec3> = points.iter().rev().copied().collect();
    let faces: Vec<Vec<u32>> = polygons
        .iter()
        .map(|f| f.iter().map(|&v| n - 1 - v).collect())
        .collect();
    let mesh = HalfEdgeMesh::from_polygons(&shuffled, &faces).unwrap();
    let (scene, id) = scene_with(Some(mesh));
    let right = face_at(&scene, id, DVec3::X);
    let left = face_at(&scene, id, -DVec3::X);
    assert_eq!(
        mirrored_faces(&scene, id, &[right], Some(Axis::X)).unwrap(),
        [right, left]
    );
}

#[test]
fn errors_are_reported_like_the_plain_operators() {
    let (scene, id) = scene_with(None);
    assert!(mirrored_faces(&scene, id, &[999], Some(Axis::X)).is_err());
    assert!(mirrored_faces(&scene, id, &[], Some(Axis::X)).is_err());
    let delta = DMat4::IDENTITY;
    assert!(transform_faces_symmetric(&scene, id, &[999], delta, Some(Axis::X)).is_err());
}

#[test]
fn rounding_noise_is_tolerated_but_a_real_gap_is_not() {
    let nudged = |dx: f64| {
        let cube = primitives::cube(2.0).unwrap();
        let v = cube
            .vertices()
            .find(|&v| cube.position(v).distance(DVec3::new(-1.0, 1.0, 1.0)) < 1e-9)
            .unwrap();
        cube.with_moved_vertices(&[v], |p| p + DVec3::new(dx, 0.0, 0.0))
            .unwrap()
    };
    // The image of the right face is found when a corner of the left one is 1e-9 off ...
    let (scene, id) = scene_with(Some(nudged(1e-9)));
    let right = face_at(&scene, id, DVec3::X);
    assert_eq!(
        mirrored_faces(&scene, id, &[right], Some(Axis::X))
            .unwrap()
            .len(),
        2
    );
    // ... and is not when it is 1e-3 off (the mesh is no longer symmetric there).
    let (scene, id) = scene_with(Some(nudged(1e-3)));
    let right = face_at(&scene, id, DVec3::X);
    assert_eq!(
        mirrored_faces(&scene, id, &[right], Some(Axis::X)).unwrap(),
        [right]
    );
}

#[test]
fn an_edge_whose_image_does_not_exist_is_not_invented() {
    // A square cut along different diagonals on its two halves of the plane: the vertices have
    // counterparts, the diagonal does not.
    let points = [
        DVec3::new(-1.0, 0.0, 0.0),
        DVec3::new(1.0, 0.0, 0.0),
        DVec3::new(1.0, 1.0, 0.0),
        DVec3::new(-1.0, 1.0, 0.0),
    ];
    let mesh = HalfEdgeMesh::from_polygons(&points, &[vec![0, 1, 2], vec![0, 2, 3]]).unwrap();
    let (scene, id) = scene_with(Some(mesh));
    let mut sel = ElementSelection::default();
    sel.set(id, Element::Edge(edge_key(0, 2)));
    let out = mirrored_elements(&scene, id, &sel, Some(Axis::X)).unwrap();
    assert_eq!(out.edges, [edge_key(0, 2)]);
}
