//! The robot generator (P3.8): three kinds from one part library, valid for every combination,
//! deterministic, standing on the ground, symmetric unless asked otherwise, labelled.

use std::collections::HashSet;

use glam::DVec3;
use space3d_gen::{Generated, ParamKind, ParamValue, Recipe, Surface, find};
use space3d_mesh::HalfEdgeMesh;

const KINDS: [&str; 3] = ["humanoid", "mech", "drone"];
const HEADS: [&str; 4] = ["dome", "box", "visor", "cyclops"];
const HANDS: [&str; 3] = ["fists", "claws", "cannons"];

fn robot(kind: &str, seed: u64) -> Recipe {
    let mut r = Recipe::new("robot", seed).unwrap();
    r.params.set("kind", ParamValue::Choice(kind.into()));
    r
}

fn with(mut r: Recipe, id: &str, value: ParamValue) -> Recipe {
    r.params.set(id, value);
    r
}

fn float(r: Recipe, id: &str, v: f64) -> Recipe {
    with(r, id, ParamValue::Float(v))
}

/// No extras, no asymmetry: the bare body (the height is then exact).
fn bare(kind: &str, seed: u64) -> Recipe {
    float(float(robot(kind, seed), "details", 0.0), "asymmetry", 0.0)
}

fn count(g: &Generated, surface: Surface) -> usize {
    g.surfaces.iter().filter(|&&s| s == surface).count()
}

fn bits(mesh: &HalfEdgeMesh) -> (Vec<[u64; 3]>, Vec<Vec<u32>>) {
    let (positions, faces) = mesh.to_polygons();
    (
        positions
            .iter()
            .map(|p| p.to_array().map(f64::to_bits))
            .collect(),
        faces,
    )
}

/// Largest distance from a vertex to the nearest vertex of the mesh mirrored left/right.
fn asymmetry(mesh: &HalfEdgeMesh) -> f64 {
    let (positions, _) = mesh.to_polygons();
    positions
        .iter()
        .map(|p| {
            let mirrored = DVec3::new(-p.x, p.y, p.z);
            positions
                .iter()
                .map(|q| q.distance(mirrored))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

#[test]
fn every_kind_stands_on_the_ground_up_to_its_height() {
    for kind in KINDS {
        for seed in 0..10 {
            let g = bare(kind, seed).generate_surfaces().unwrap();
            assert!(g.mesh.signed_volume() > 0.0, "{kind}");
            let (lo, hi) = g.mesh.bounds().unwrap();
            assert!(lo.y.abs() < 1e-9, "{kind} {seed}: feet at {}", lo.y);
            assert!((hi.y - 4.0).abs() < 1e-9, "{kind} {seed}: top at {}", hi.y);
            assert_eq!(g.surfaces.len(), g.mesh.face_count());
        }
    }
}

#[test]
fn the_height_parameter_scales_the_robot() {
    for kind in KINDS {
        let tall = float(bare(kind, 3), "height", 12.0).generate().unwrap();
        let (lo, hi) = tall.bounds().unwrap();
        assert!(lo.y.abs() < 1e-9 && (hi.y - 12.0).abs() < 1e-9, "{kind}");
    }
}

#[test]
fn every_combination_of_choices_is_valid_and_deterministic() {
    for kind in KINDS {
        for head in HEADS {
            for hands in HANDS {
                for lights in [false, true] {
                    let r = with(robot(kind, 5), "head", ParamValue::Choice(head.into()));
                    let r = with(r, "hands", ParamValue::Choice(hands.into()));
                    let r = float(
                        with(r, "lights", ParamValue::Bool(lights)),
                        "asymmetry",
                        1.0,
                    );
                    let a = r.generate().unwrap();
                    assert!(a.signed_volume() > 0.0, "{kind} {head} {hands}");
                    assert_eq!(bits(&a), bits(&r.generate().unwrap()), "{kind} {head}");
                }
            }
        }
    }
}

#[test]
fn the_extremes_of_every_parameter_are_valid() {
    let def = find("robot").unwrap();
    for kind in KINDS {
        for pick_max in [false, true] {
            let mut recipe = robot(kind, 9);
            for p in def.schema().iter().filter(|p| p.id != "kind") {
                let value = match p.kind {
                    ParamKind::Float { min, max, .. } => {
                        ParamValue::Float(if pick_max { max } else { min })
                    }
                    ParamKind::Int { min, max, .. } => {
                        ParamValue::Int(if pick_max { max } else { min })
                    }
                    ParamKind::Bool { .. } => ParamValue::Bool(pick_max),
                    ParamKind::Choice { options, .. } => ParamValue::Choice(
                        options[if pick_max { options.len() - 1 } else { 0 }].into(),
                    ),
                };
                recipe.params.set(p.id, value);
            }
            let m = recipe.generate().unwrap();
            assert!(m.signed_volume() > 0.0, "{kind} max={pick_max}");
        }
    }
}

#[test]
fn leg_and_rotor_counts_are_valid() {
    for kind in ["mech", "drone"] {
        for limbs in 2..=8 {
            let r = with(robot(kind, 2), "limbs", ParamValue::Int(limbs));
            assert!(
                r.generate().unwrap().signed_volume() > 0.0,
                "{kind} {limbs}"
            );
        }
    }
}

#[test]
fn robots_are_left_right_symmetric_without_asymmetry() {
    for kind in KINDS {
        for limbs in [2, 3, 4, 5, 6] {
            for hands in HANDS {
                let r = with(bare(kind, 7), "limbs", ParamValue::Int(limbs));
                let r = with(r, "hands", ParamValue::Choice(hands.into()));
                let r = float(float(r, "armor", 1.0), "bulk", 0.8);
                let d = asymmetry(&r.generate().unwrap());
                assert!(d < 1e-9, "{kind} limbs {limbs} {hands}: {d}");
            }
        }
    }
}

#[test]
fn asymmetry_breaks_the_symmetry_for_some_seeds() {
    let broken = (0..20)
        .filter(|&seed| {
            let r = float(
                float(robot("humanoid", seed), "details", 0.0),
                "asymmetry",
                1.0,
            );
            let r = float(r, "armor", 1.0);
            asymmetry(&r.generate().unwrap()) > 1e-3
        })
        .count();
    assert!(broken >= 15, "{broken}/20");
}

#[test]
fn the_three_kinds_and_many_seeds_give_different_robots() {
    let shapes: HashSet<_> = KINDS
        .iter()
        .map(|k| bits(&robot(k, 1).generate().unwrap()))
        .collect();
    assert_eq!(shapes.len(), 3);
    for kind in KINDS {
        let shapes: HashSet<_> = (0..20)
            .map(|seed| bits(&robot(kind, seed).generate().unwrap()))
            .collect();
        assert!(shapes.len() >= 18, "{kind}: {}", shapes.len());
    }
}

#[test]
fn the_mech_is_wider_than_the_humanoid_and_spider_legs_spread() {
    let width = |r: Recipe| {
        let (lo, hi) = r.generate().unwrap().bounds().unwrap();
        hi.x - lo.x
    };
    assert!(width(bare("mech", 4)) > width(bare("humanoid", 4)));
    let biped = with(bare("mech", 4), "limbs", ParamValue::Int(2));
    let spider = with(bare("mech", 4), "limbs", ParamValue::Int(6));
    let depth = |r: Recipe| {
        let (lo, hi) = r.generate().unwrap().bounds().unwrap();
        hi.z - lo.z
    };
    assert!(depth(spider) > depth(biped));
}

#[test]
fn lights_make_glowing_surfaces_and_switching_them_off_removes_them() {
    for kind in KINDS {
        let on = bare(kind, 6).generate_surfaces().unwrap();
        assert!(count(&on, Surface::Glow) > 0, "{kind}: no glow");
        let off = with(bare(kind, 6), "lights", ParamValue::Bool(false));
        let off = off.generate_surfaces().unwrap();
        for s in [Surface::Glow, Surface::Beacon, Surface::Window] {
            assert_eq!(count(&off, s), 0, "{kind} {s:?}");
        }
    }
    let mech = bare("mech", 6).generate_surfaces().unwrap();
    assert!(count(&mech, Surface::Window) > 0, "cockpit");
    let drone = bare("drone", 6).generate_surfaces().unwrap();
    assert!(count(&drone, Surface::Port) > 0 && count(&drone, Surface::Starboard) > 0);
}

#[test]
fn armor_and_details_add_parts() {
    for kind in KINDS {
        let faces = |armor: f64, details: f64| {
            let r = float(float(robot(kind, 8), "armor", armor), "details", details);
            r.generate().unwrap().face_count()
        };
        assert!(faces(1.0, 0.0) > faces(0.0, 0.0), "{kind} armor");
        assert!(faces(0.0, 1.0) > faces(0.0, 0.0), "{kind} details");
    }
}

#[test]
fn rerolling_with_the_kind_locked_keeps_the_kind() {
    let mut r = robot("drone", 1);
    r.locked.insert("kind".into());
    for _ in 0..30 {
        r = r.reroll().unwrap();
        assert_eq!(r.params.choice("kind"), "drone");
        assert!(r.generate().unwrap().signed_volume() > 0.0);
    }
}
