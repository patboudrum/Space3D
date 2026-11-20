//! Every refusal of a primitive, an operator or a modifier names the **exact** parameter and
//! reason (E2.5q): an interface translates these variants, so a wrong one is a wrong sentence.

use glam::DVec3;
use space3d_mesh::{
    ArrayParams, BevelShape, HalfEdgeId, HalfEdgeMesh, MeshError, MirrorParams, Modifier,
    ModifierKind, Param, ParamProblem, RegionMode, SelectionProblem, VertexId, bevel_edges,
    bevel_edges_shaped, bevel_vertices, extrude_faces, inset_faces, primitives,
};

fn cube() -> HalfEdgeMesh {
    primitives::cube(2.0).unwrap()
}

fn param(param: Param, problem: ParamProblem) -> MeshError {
    MeshError::InvalidParameter { param, problem }
}

fn selection(problem: SelectionProblem) -> MeshError {
    MeshError::InvalidSelection { problem }
}

fn shape(segments: u32, profile: f64) -> BevelShape {
    BevelShape { segments, profile }
}

fn top_face(m: &HalfEdgeMesh) -> space3d_mesh::FaceId {
    m.faces()
        .find(|&f| m.face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap()
}

fn cube_edge(m: &HalfEdgeMesh) -> HalfEdgeId {
    (0..m.halfedge_count())
        .map(HalfEdgeId::from_index)
        .find(|&h| {
            let (a, b) = (m.position(m.origin(h)), m.position(m.target(h)));
            a.distance(DVec3::new(1.0, 1.0, -1.0)) < 1e-9
                && b.distance(DVec3::new(1.0, 1.0, 1.0)) < 1e-9
        })
        .unwrap()
}

#[test]
fn primitives_name_the_parameter() {
    let positive = ParamProblem::NotPositive;
    assert_eq!(
        primitives::cube(0.0).unwrap_err(),
        param(Param::SizeX, positive)
    );
    assert_eq!(
        primitives::cuboid(DVec3::new(1.0, f64::INFINITY, 1.0)).unwrap_err(),
        param(Param::SizeY, positive)
    );
    assert_eq!(
        primitives::cuboid(DVec3::new(1.0, 1.0, -1.0)).unwrap_err(),
        param(Param::SizeZ, positive)
    );
    assert_eq!(
        primitives::plane(1.0, f64::NAN, 1, 1).unwrap_err(),
        param(Param::Depth, positive)
    );
    assert_eq!(
        primitives::cylinder(0.0, 1.0, 8).unwrap_err(),
        param(Param::Radius, positive)
    );
    assert_eq!(
        primitives::cylinder(1.0, 0.0, 8).unwrap_err(),
        param(Param::Height, positive)
    );
    let range = |min| ParamProblem::OutOfRange {
        min,
        max: i64::from(primitives::MAX_SEGMENTS),
    };
    assert_eq!(
        primitives::cylinder(1.0, 1.0, 2).unwrap_err(),
        param(Param::Segments, range(3))
    );
    assert_eq!(
        primitives::uv_sphere(1.0, 8, 1).unwrap_err(),
        param(Param::Rings, range(2))
    );
    assert_eq!(
        primitives::plane(1.0, 1.0, 0, 1).unwrap_err(),
        param(Param::XSegments, range(1))
    );
    assert_eq!(
        primitives::plane(1.0, 1.0, 1, 0).unwrap_err(),
        param(Param::ZSegments, range(1))
    );
    assert_eq!(
        primitives::torus(1.0, 1.0, 8, 8).unwrap_err(),
        param(Param::MinorRadius, ParamProblem::NotSmallerThanMajor)
    );
    assert_eq!(
        primitives::torus(1.0, 0.5, 2, 8).unwrap_err(),
        param(Param::MajorSegments, range(3))
    );
    assert_eq!(
        primitives::torus(1.0, 0.5, 8, 2).unwrap_err(),
        param(Param::MinorSegments, range(3))
    );
}

#[test]
fn operators_name_the_selection_and_the_amount() {
    let c = cube();
    let top = top_face(&c);
    let all: Vec<_> = c.faces().collect();
    assert_eq!(
        extrude_faces(&c, &all, 1.0, RegionMode::Region).unwrap_err(),
        selection(SelectionProblem::NoNormal)
    );
    assert_eq!(
        extrude_faces(&c, &[], 1.0, RegionMode::Region).unwrap_err(),
        selection(SelectionProblem::NoFace)
    );
    assert_eq!(
        extrude_faces(&c, &[top, top], 1.0, RegionMode::Region).unwrap_err(),
        selection(SelectionProblem::FaceTwice)
    );
    assert_eq!(
        extrude_faces(
            &c,
            &[space3d_mesh::FaceId::from_index(99)],
            1.0,
            RegionMode::Region
        )
        .unwrap_err(),
        selection(SelectionProblem::FaceMissing)
    );
    assert_eq!(
        extrude_faces(&c, &[top], f64::NAN, RegionMode::Region).unwrap_err(),
        param(Param::Distance, ParamProblem::NotFinite)
    );
    assert_eq!(
        extrude_faces(&c, &[top], 0.0, RegionMode::Region).unwrap_err(),
        param(Param::Distance, ParamProblem::Zero)
    );
    assert_eq!(
        inset_faces(&c, &[top], f64::NAN, RegionMode::Individual).unwrap_err(),
        param(Param::Thickness, ParamProblem::NotFinite)
    );
    assert_eq!(
        inset_faces(&c, &[top], 1.5, RegionMode::Individual).unwrap_err(),
        param(Param::Thickness, ParamProblem::CollapsesOrFlipsFace)
    );
    assert_eq!(
        inset_faces(&c, &[top], -0.1, RegionMode::Individual).unwrap_err(),
        param(Param::Thickness, ParamProblem::NotPositive)
    );
}

#[test]
fn bevels_name_the_selection_and_the_width() {
    let c = cube();
    let edge = cube_edge(&c);
    assert_eq!(
        bevel_edges(&c, &[], 0.1).unwrap_err(),
        selection(SelectionProblem::NoEdge)
    );
    assert_eq!(
        bevel_edges(&c, &[HalfEdgeId::from_index(999)], 0.1).unwrap_err(),
        selection(SelectionProblem::EdgeMissing)
    );
    assert_eq!(
        bevel_edges(&c, &[edge], 2.5).unwrap_err(),
        param(Param::Width, ParamProblem::CollapsesOrFlipsFace)
    );
    assert_eq!(
        bevel_edges(&c, &[edge], -0.1).unwrap_err(),
        param(Param::Width, ParamProblem::NotPositive)
    );
    assert_eq!(
        bevel_edges_shaped(&c, &[edge], 0.2, shape(0, 1.0)).unwrap_err(),
        param(
            Param::Segments,
            ParamProblem::OutOfRange { min: 1, max: 32 }
        )
    );
    assert_eq!(
        bevel_edges_shaped(&c, &[edge], 0.2, shape(2, 1.5)).unwrap_err(),
        param(Param::Profile, ParamProblem::OutOfRange { min: 0, max: 1 })
    );
    let plane = primitives::plane(4.0, 4.0, 4, 4).unwrap();
    let boundary = (0..plane.halfedge_count())
        .map(HalfEdgeId::from_index)
        .find(|&h| plane.twin(h).is_none())
        .unwrap();
    assert_eq!(
        bevel_edges(&plane, &[boundary], 0.1).unwrap_err(),
        selection(SelectionProblem::BoundaryEdge)
    );

    let v = VertexId::from_index(0);
    let s = shape(1, 1.0);
    assert_eq!(
        bevel_vertices(&c, &[], 0.1, s).unwrap_err(),
        selection(SelectionProblem::NoVertex)
    );
    assert_eq!(
        bevel_vertices(&c, &[VertexId::from_index(99)], 0.1, s).unwrap_err(),
        selection(SelectionProblem::VertexMissing)
    );
    assert_eq!(
        bevel_vertices(&c, &[v], 0.0, s).unwrap_err(),
        param(Param::Width, ParamProblem::Zero)
    );
    assert_eq!(
        bevel_vertices(&c, &[v], -0.1, s).unwrap_err(),
        param(Param::Width, ParamProblem::NotPositive)
    );
    assert_eq!(
        bevel_vertices(&c, &[v], 5.0, s).unwrap_err(),
        param(Param::Width, ParamProblem::ExceedsEdge)
    );
}

fn modifier(kind: ModifierKind) -> Modifier {
    Modifier::new(kind)
}

#[test]
fn modifiers_name_the_parameter() {
    let c = cube();
    let array = |edit: fn(&mut ArrayParams)| {
        let mut p = ArrayParams::default();
        edit(&mut p);
        modifier(ModifierKind::Array(p)).apply(&c).unwrap_err()
    };
    let range = |min, max| ParamProblem::OutOfRange { min, max };
    assert_eq!(array(|p| p.count = 0), param(Param::Count, range(1, 256)));
    assert_eq!(
        array(|p| p.angle = 400.0),
        param(Param::Angle, range(-360, 360))
    );
    assert_eq!(
        array(|p| p.merge_distance = -1.0),
        param(Param::MergeDistance, ParamProblem::Negative)
    );
    assert_eq!(
        array(|p| p.relative = DVec3::new(f64::NAN, 0.0, 0.0)),
        param(Param::Relative, ParamProblem::NotFinite)
    );
    assert_eq!(
        array(|p| p.constant = DVec3::new(0.0, f64::INFINITY, 0.0)),
        param(Param::Constant, ParamProblem::NotFinite)
    );
    assert_eq!(
        array(|p| p.pivot = DVec3::new(0.0, 0.0, f64::NAN)),
        param(Param::Pivot, ParamProblem::NotFinite)
    );

    let mirror = |edit: fn(&mut MirrorParams)| {
        let mut p = MirrorParams::default();
        edit(&mut p);
        modifier(ModifierKind::Mirror(p)).apply(&c).unwrap_err()
    };
    assert_eq!(
        mirror(|p| p.normal = Some(DVec3::ZERO)),
        param(Param::Normal, ParamProblem::NoDirection)
    );
    assert_eq!(
        mirror(|p| p.offset = f64::NAN),
        param(Param::Offset, ParamProblem::NotFinite)
    );
    assert_eq!(
        mirror(|p| p.merge_distance = f64::NAN),
        param(Param::MergeDistance, ParamProblem::Negative)
    );
}
