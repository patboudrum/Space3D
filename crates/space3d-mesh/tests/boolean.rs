//! Boolean operators: exact volumes on the classic hard cases, polygon regrouping, refusals.

use glam::{DMat4, DVec3};
use space3d_mesh::{
    ArrayParams, BooleanError, BooleanOp, HalfEdgeMesh, MeshError, Modifier, ModifierKind, boolean,
    evaluate, primitives,
};

const OPS: [BooleanOp; 3] = BooleanOp::ALL;

fn shift(x: f64, y: f64, z: f64) -> DMat4 {
    DMat4::from_translation(DVec3::new(x, y, z))
}

fn cube(size: f64) -> HalfEdgeMesh {
    primitives::cube(size).unwrap()
}

/// Volume of `a op b`, 0 when the result is reported empty.
fn volume(a: &HalfEdgeMesh, b: &HalfEdgeMesh, m: DMat4, op: BooleanOp) -> f64 {
    match boolean(a, b, m, op) {
        Ok(mesh) => {
            mesh.validate().unwrap();
            assert!(mesh.is_closed(), "{op:?} left an open border");
            assert_convex_planar(&mesh);
            mesh.signed_volume()
        }
        Err(MeshError::Boolean(BooleanError::EmptyResult)) => 0.0,
        Err(err) => panic!("{op:?} failed: {err}"),
    }
}

/// Every face must be flat and convex, or the fan triangulation used for drawing would be wrong.
fn assert_convex_planar(mesh: &HalfEdgeMesh) {
    for f in mesh.faces() {
        let n = mesh.face_normal(f);
        let ps: Vec<DVec3> = mesh
            .face_vertices(f)
            .iter()
            .map(|&v| mesh.position(v))
            .collect();
        for i in 0..ps.len() {
            let (a, b, c) = (ps[i], ps[(i + 1) % ps.len()], ps[(i + 2) % ps.len()]);
            assert!((a - ps[0]).dot(n).abs() < 1e-7, "face {f:?} is not flat");
            assert!(
                (b - a).cross(c - b).dot(n) > -1e-7,
                "face {f:?} is not convex"
            );
        }
    }
}

#[test]
fn cube_pairs_have_exact_volumes() {
    let a = cube(2.0);
    // (offset of the second cube, its size, [union, difference, intersection])
    let cases = [
        ((1.0, 1.0, 1.0), 2.0, [15.0, 7.0, 1.0]), // corner overlap
        (
            (0.37, 0.61, 1.13),
            2.0,
            [16.0 - 1.971159, 8.0 - 1.971159, 1.971159],
        ),
        ((1.0, 0.0, 0.0), 2.0, [12.0, 4.0, 4.0]), // four coplanar side faces
        ((2.0, 0.0, 0.0), 2.0, [16.0, 8.0, 0.0]), // touching on a whole face
        ((2.0, 2.0, 0.0), 2.0, [16.0, 8.0, 0.0]), // touching on an edge
        ((0.0, 0.0, 0.0), 2.0, [8.0, 0.0, 8.0]),  // identical
        ((5.0, 0.0, 0.0), 2.0, [16.0, 8.0, 0.0]), // disjoint
        ((0.0, 0.0, 0.0), 1.0, [8.0, 7.0, 1.0]),  // nested
        ((0.5, 0.0, 0.0), 1.0, [8.0, 7.0, 1.0]),  // flush with a face from inside
        ((0.0, 1.5, 0.0), 1.0, [9.0, 8.0, 0.0]),  // sitting on top
    ];
    for ((x, y, z), size, expected) in cases {
        for (op, want) in OPS.into_iter().zip(expected) {
            let got = volume(&a, &cube(size), shift(x, y, z), op);
            assert!(
                (got - want).abs() < 1e-9,
                "offset ({x}, {y}, {z}) size {size} {op:?}: volume {got}, expected {want}"
            );
        }
    }
}

#[test]
fn topology_of_the_results() {
    let a = cube(2.0);
    // A nested difference is a solid with a cavity: two shells.
    let hollow = boolean(&a, &cube(1.0), DMat4::IDENTITY, BooleanOp::Difference).unwrap();
    assert_eq!(hollow.component_count(), 2);
    // Two cubes glued on a face are one box: six faces again, not twenty triangles.
    let glued = boolean(&a, &a, shift(2.0, 0.0, 0.0), BooleanOp::Union).unwrap();
    assert_eq!((glued.component_count(), glued.face_count()), (1, 6));
    assert_eq!(glued.bounds().unwrap().1, DVec3::new(3.0, 1.0, 1.0));
    // Drilling a cylinder through a cube makes a handle (genus 1).
    let cyl = primitives::cylinder(0.5, 4.0, 32).unwrap();
    let drilled = boolean(&a, &cyl, DMat4::IDENTITY, BooleanOp::Difference).unwrap();
    assert_eq!(drilled.genus(), Some(1));
    let removed = cyl.signed_volume() / 2.0;
    assert!((drilled.signed_volume() - (8.0 - removed)).abs() < 1e-9);
    assert_convex_planar(&drilled);
}

#[test]
fn faces_with_several_holes_are_regrouped_through_bridges() {
    // Two off-centre drills through a cube: each of the two faces along the drills is a square with two holes. The
    // plain greedy merge left 121 faces (66 triangles); the bridged regions give 113 (ADR-0155).
    let cube = cube(2.0);
    let drill = primitives::cylinder(0.4, 4.0, 24).unwrap();
    let once = boolean(&cube, &drill, shift(0.3, 0.0, 0.2), BooleanOp::Difference).unwrap();
    let twice = boolean(&once, &drill, shift(-0.5, 0.0, -0.5), BooleanOp::Difference).unwrap();
    twice.validate().unwrap();
    assert_eq!((twice.genus(), twice.component_count()), (Some(2), 1));
    assert!(twice.face_count() <= 139, "{} faces", twice.face_count());
    assert_convex_planar(&twice);
    let removed = drill.signed_volume() / 2.0;
    assert!((twice.signed_volume() - (8.0 - 2.0 * removed)).abs() < 1e-9);
}

#[test]
fn coplanar_triangles_are_merged_into_polygons() {
    let a = cube(2.0);
    let cut = boolean(&a, &a, shift(1.0, 1.0, 1.0), BooleanOp::Difference).unwrap();
    // 24 triangles from the engine: 3 untouched squares, 3 inner squares and 3 L shapes. An L
    // needs two convex pieces at best: 12 quads in all, which the region merge reaches (the
    // plain greedy merge left one L in three pieces: 14 faces, two of them triangles).
    let squares = |m: &HalfEdgeMesh| m.faces().filter(|&f| m.face_vertices(f).len() == 4).count();
    assert_eq!((cut.face_count(), squares(&cut)), (12, 12));
    assert_convex_planar(&cut);

    let sphere = primitives::uv_sphere(1.0, 32, 16).unwrap();
    let lens = boolean(
        &sphere,
        &sphere,
        shift(0.7, 0.0, 0.0),
        BooleanOp::Intersection,
    )
    .unwrap();
    let quads = lens
        .faces()
        .filter(|&f| lens.face_vertices(f).len() == 4)
        .count();
    assert!(
        quads * 2 > lens.face_count(),
        "quads of the spheres are kept"
    );
    assert_convex_planar(&lens);
}

#[test]
fn second_operand_is_moved_by_the_transform() {
    let a = cube(2.0);
    let b = primitives::cuboid(DVec3::new(1.0, 2.0, 4.0)).unwrap();
    // Rotated a quarter turn about X the 1 x 2 x 4 box becomes 1 x 4 x 2: 1 x 2 x 2 is shared.
    let turn = DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2);
    assert!((volume(&a, &b, turn, BooleanOp::Intersection) - 4.0).abs() < 1e-9);
    assert!((volume(&a, &b, turn, BooleanOp::Union) - 12.0).abs() < 1e-9);
    // A mirroring transform turns the operand inside out; the result must not change.
    let mirror = shift(1.0, 1.0, 1.0) * DMat4::from_scale(DVec3::new(-1.0, 1.0, 1.0));
    assert!((volume(&a, &a, mirror, BooleanOp::Difference) - 7.0).abs() < 1e-9);
    assert!((volume(&a, &a, mirror, BooleanOp::Union) - 15.0).abs() < 1e-9);
}

#[test]
fn self_overlapping_operand_is_resolved() {
    // Two half-overlapping copies of a cube (array modifier, copies are not welded): 12 units of
    // matter, not 16.
    let array = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 2,
        relative: DVec3::new(0.5, 0.0, 0.0),
        constant: DVec3::ZERO,
        ..ArrayParams::default()
    }));
    let pair = evaluate(&cube(2.0), &[array]).mesh;
    assert!((pair.signed_volume() - 16.0).abs() < 1e-9);
    let far = shift(0.0, 10.0, 0.0);
    assert!((volume(&pair, &cube(1.0), far, BooleanOp::Union) - 13.0).abs() < 1e-9);
    let through = shift(0.5, 0.0, 0.0);
    assert!((volume(&pair, &cube(1.0), through, BooleanOp::Difference) - 11.0).abs() < 1e-9);
}

#[test]
fn invalid_input_is_refused_without_panicking() {
    let a = cube(2.0);
    let open = primitives::plane(2.0, 2.0, 1, 1).unwrap();
    for (x, y) in [(&a, &open), (&open, &a)] {
        let err = boolean(x, y, DMat4::IDENTITY, BooleanOp::Union).unwrap_err();
        assert_eq!(err, BooleanError::OpenMesh.into());
    }
    for bad in [
        DMat4::from_scale(DVec3::new(1.0, 0.0, 1.0)),
        DMat4::from_translation(DVec3::new(f64::NAN, 0.0, 0.0)),
        DMat4::from_translation(DVec3::new(f64::INFINITY, 0.0, 0.0)),
    ] {
        let err = boolean(&a, &a, bad, BooleanOp::Union).unwrap_err();
        assert_eq!(err, BooleanError::BadTransform.into());
    }
    // Nothing left: reported, not returned as an empty mesh.
    let err = boolean(&a, &a, DMat4::IDENTITY, BooleanOp::Difference).unwrap_err();
    assert_eq!(err, BooleanError::EmptyResult.into());
    let err = boolean(&a, &a, shift(5.0, 0.0, 0.0), BooleanOp::Intersection).unwrap_err();
    assert_eq!(err, BooleanError::EmptyResult.into());
}

#[test]
fn results_are_deterministic_and_chain() {
    let (a, torus) = (cube(2.0), primitives::torus(1.0, 0.3, 32, 16).unwrap());
    let once = boolean(&torus, &a, shift(1.0, 0.0, 0.0), BooleanOp::Difference).unwrap();
    let twice = boolean(&torus, &a, shift(1.0, 0.0, 0.0), BooleanOp::Difference).unwrap();
    assert_eq!(once, twice);
    // The result of a boolean is a valid operand for the next one.
    let again = boolean(&once, &cube(0.5), shift(-1.0, 0.0, 0.0), BooleanOp::Union).unwrap();
    assert!(again.signed_volume() > once.signed_volume());
    assert_convex_planar(&again);
}
