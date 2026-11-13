use glam::DVec3;
use space3d_mesh::primitives::{cube, plane};
use space3d_mesh::{FaceId, HalfEdgeMesh};

use super::*;

fn params() -> ScatterParams {
    ScatterParams {
        density: 20.0,
        ..ScatterParams::default()
    }
}

/// The face of the unit-ish cube whose normal is `dir`.
fn face_towards(mesh: &HalfEdgeMesh, dir: DVec3) -> usize {
    mesh.faces()
        .find(|&f| mesh.face_normal(f).dot(dir) > 0.99)
        .unwrap()
        .index()
}

fn bits(mesh: &HalfEdgeMesh) -> Vec<[u64; 3]> {
    mesh.positions()
        .iter()
        .map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
        .collect()
}

#[test]
fn same_inputs_give_the_same_mesh_and_another_seed_another_one() {
    let base = cube(2.0).unwrap();
    let a = scatter(&base, &[0, 1], &params()).unwrap();
    let b = scatter(&base, &[1, 0, 1], &params()).unwrap();
    assert_eq!(
        bits(&a.mesh),
        bits(&b.mesh),
        "face order and repeats must not matter"
    );
    assert_eq!(a.parts, b.parts);
    let other = ScatterParams {
        seed: 2,
        ..params()
    };
    let c = scatter(&base, &[0, 1], &other).unwrap();
    assert_ne!(bits(&a.mesh), bits(&c.mesh));
}

#[test]
fn the_result_is_a_valid_mesh_that_keeps_the_original_faces_first() {
    let base = cube(2.0).unwrap();
    let out = scatter(&base, &[2], &params()).unwrap();
    out.mesh.validate().unwrap();
    assert!(out.parts > 0 && out.mesh.face_count() > base.face_count());
    for f in base.faces() {
        let (before, after) = (base.face_vertices(f), out.mesh.face_vertices(f));
        let pos = |m: &HalfEdgeMesh, vs: &[space3d_mesh::VertexId]| {
            vs.iter().map(|&v| m.position(v)).collect::<Vec<_>>()
        };
        assert_eq!(
            pos(&base, &before),
            pos(&out.mesh, &after),
            "face {f:?} moved"
        );
    }
}

#[test]
fn parts_stand_on_the_chosen_face_only_and_inside_its_outline() {
    let base = cube(2.0).unwrap();
    let top = face_towards(&base, DVec3::Y);
    let out = scatter(&base, &[top], &params()).unwrap();
    for p in &out.mesh.positions()[base.vertex_count()..] {
        assert!(p.y >= 1.0 - 0.01, "part vertex below the top face: {p:?}");
        assert!(
            p.x.abs() <= 1.0 + 1e-9 && p.z.abs() <= 1.0 + 1e-9,
            "overhangs: {p:?}"
        );
    }
}

#[test]
fn density_controls_the_number_of_parts() {
    let base = plane(4.0, 4.0, 1, 1).unwrap();
    let all: Vec<usize> = base.faces().map(FaceId::index).collect();
    let few = scatter(
        &base,
        &all,
        &ScatterParams {
            density: 1.0,
            ..params()
        },
    )
    .unwrap();
    let many = scatter(
        &base,
        &all,
        &ScatterParams {
            density: 8.0,
            ..params()
        },
    )
    .unwrap();
    assert!(
        many.parts > few.parts * 2,
        "{} vs {}",
        many.parts,
        few.parts
    );
}

#[test]
fn one_face_gets_the_same_parts_whatever_else_is_selected() {
    let base = cube(2.0).unwrap();
    let alone = scatter(&base, &[3], &params()).unwrap();
    let with_more = scatter(&base, &[3, 5], &params()).unwrap();
    let extra = &with_more.mesh.positions()[base.vertex_count()..];
    let mine = &alone.mesh.positions()[base.vertex_count()..];
    // Faces are scattered in index order, so face 3's parts come first.
    let (alone_bits, more_bits) = (bits_of(mine), bits_of(&extra[..mine.len()]));
    assert_eq!(alone_bits, more_bits);
    assert!(with_more.parts > alone.parts);
}

fn bits_of(points: &[DVec3]) -> Vec<[u64; 3]> {
    points
        .iter()
        .map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
        .collect()
}

#[test]
fn every_style_builds_valid_geometry() {
    let base = cube(2.0).unwrap();
    for style in GreebleStyle::ALL {
        let out = scatter(&base, &[0, 1, 2], &ScatterParams { style, ..params() }).unwrap();
        out.mesh.validate().unwrap();
        assert!(out.parts > 0, "{style:?} placed nothing");
        assert_eq!(GreebleStyle::from_id(style.id()), Some(style));
    }
}

#[test]
fn parts_too_big_for_the_face_are_skipped_not_forced() {
    let base = cube(1.0).unwrap();
    let huge = ScatterParams {
        min_size: 50.0,
        max_size: 60.0,
        density: 1.0,
        ..params()
    };
    assert_eq!(scatter(&base, &[0], &huge).unwrap().parts, 0);
}

#[test]
fn impossible_requests_are_refused_with_a_reason() {
    let base = cube(2.0).unwrap();
    assert!(matches!(
        scatter(&base, &[], &params()),
        Err(GenError::Scatter(_))
    ));
    assert!(matches!(
        scatter(&base, &[99], &params()),
        Err(GenError::Scatter(_))
    ));
    for bad in [
        ScatterParams {
            density: f64::NAN,
            ..params()
        },
        ScatterParams {
            density: 0.0,
            ..params()
        },
        ScatterParams {
            min_size: 0.5,
            max_size: 0.1,
            ..params()
        },
        ScatterParams {
            max_size: f64::INFINITY,
            ..params()
        },
    ] {
        assert!(
            matches!(scatter(&base, &[0], &bad), Err(GenError::Scatter(_))),
            "{bad:?}"
        );
    }
    let flood = ScatterParams {
        density: 100.0,
        ..params()
    };
    let big = cube(100.0).unwrap();
    assert!(matches!(
        scatter(&big, &[0], &flood),
        Err(GenError::TooManyParts { .. })
    ));
}
