//! The debris generator (extra of P4.7): three kinds, valid for every combination,
//! deterministic, bounded by `size` on every axis, labelled.

use space3d_gen::{Generated, ParamKind, ParamValue, Recipe, Surface, find};
use space3d_mesh::HalfEdgeMesh;

const KINDS: [&str; 3] = ["scrap", "wreck", "satellite"];

fn debris(kind: &str, seed: u64) -> Recipe {
    let mut r = Recipe::new("debris", seed).unwrap();
    r.params.set("kind", ParamValue::Choice(kind.into()));
    r
}

fn with(mut r: Recipe, id: &str, value: ParamValue) -> Recipe {
    r.params.set(id, value);
    r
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

#[test]
fn every_kind_is_valid_labelled_and_within_its_size() {
    for kind in KINDS {
        for seed in 0..12 {
            for damage in [0.0, 0.5, 1.0] {
                let r = with(debris(kind, seed), "damage", ParamValue::Float(damage));
                let g = r.generate_surfaces().unwrap();
                assert!(g.mesh.signed_volume() > 0.0, "{kind} {seed}");
                assert_eq!(g.surfaces.len(), g.mesh.face_count());
                let (lo, hi) = g.mesh.bounds().unwrap();
                // Default size 40: nothing sticks out of the 40-wide box.
                for (a, b) in [(lo.x, hi.x), (lo.y, hi.y), (lo.z, hi.z)] {
                    assert!(
                        a >= -20.0 - 1e-6 && b <= 20.0 + 1e-6,
                        "{kind} {seed} {damage}"
                    );
                }
                assert!(hi.x - lo.x > 8.0, "{kind} {seed}: too small");
            }
        }
    }
}

#[test]
fn the_size_parameter_scales_the_debris() {
    for kind in KINDS {
        let small = debris(kind, 3).generate().unwrap().bounds().unwrap();
        let big = with(debris(kind, 3), "size", ParamValue::Float(2000.0))
            .generate()
            .unwrap()
            .bounds()
            .unwrap();
        let ratio = (big.1.x - big.0.x) / (small.1.x - small.0.x);
        assert!((ratio - 50.0).abs() < 1e-6, "{kind}: {ratio}");
    }
}

#[test]
fn the_wreck_has_windows_and_the_satellite_a_beacon() {
    for seed in 0..6 {
        let wreck = debris("wreck", seed).generate_surfaces().unwrap();
        assert!(count(&wreck, Surface::Window) > 0);
        assert!(count(&wreck, Surface::Glow) > 0);
        assert!(count(&wreck, Surface::Port) > 0, "emergency light");
        let sat = debris("satellite", seed).generate_surfaces().unwrap();
        assert!(count(&sat, Surface::Beacon) > 0);
    }
}

#[test]
fn every_combination_of_choices_is_valid_and_deterministic() {
    for kind in KINDS {
        for pieces in [0, 1, 16, 80] {
            for lights in [false, true] {
                let r = with(debris(kind, 5), "pieces", ParamValue::Int(pieces));
                let r = with(r, "lights", ParamValue::Bool(lights));
                let a = r.generate().unwrap();
                assert!(a.signed_volume() > 0.0, "{kind} {pieces}");
                assert_eq!(bits(&a), bits(&r.generate().unwrap()), "{kind}");
            }
        }
    }
}

#[test]
fn the_extremes_of_every_parameter_are_valid() {
    let def = find("debris").unwrap();
    for kind in KINDS {
        for pick_max in [false, true] {
            let mut recipe = debris(kind, 9);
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
fn the_seed_and_the_kind_change_the_result() {
    for kind in KINDS {
        let a = bits(&debris(kind, 1).generate().unwrap());
        let b = bits(&debris(kind, 2).generate().unwrap());
        assert_ne!(a, b, "{kind}: the seed changes nothing");
    }
    let scrap = bits(&debris("scrap", 1).generate().unwrap());
    assert_ne!(scrap, bits(&debris("wreck", 1).generate().unwrap()));
}

#[test]
fn more_pieces_make_more_faces_and_the_damage_reshapes_the_object() {
    for kind in KINDS {
        let faces = |n| {
            with(debris(kind, 4), "pieces", ParamValue::Int(n))
                .generate()
                .unwrap()
                .face_count()
        };
        assert!(faces(60) > faces(4), "{kind}");
    }
    // Damage tears hull plates and stringers off the wreck: fewer faces than the intact ship.
    let hull = |d| {
        let r = with(debris("wreck", 4), "pieces", ParamValue::Int(0));
        with(r, "damage", ParamValue::Float(d)).generate().unwrap()
    };
    assert!(hull(0.0).face_count() > hull(1.0).face_count());
    // …and bends the satellite's array: same faces, other positions.
    let sat = |d| {
        let r = with(debris("satellite", 4), "pieces", ParamValue::Int(0));
        with(r, "damage", ParamValue::Float(d)).generate().unwrap()
    };
    assert_eq!(sat(0.0).face_count(), sat(1.0).face_count());
    assert_ne!(bits(&sat(0.0)), bits(&sat(1.0)));
}

#[test]
fn the_lights_flag_switches_off_the_emergency_lights_and_the_beacon() {
    for kind in KINDS {
        let on = debris(kind, 6).generate_surfaces().unwrap();
        let off = with(debris(kind, 6), "lights", ParamValue::Bool(false))
            .generate_surfaces()
            .unwrap();
        for surface in [Surface::Port, Surface::Starboard, Surface::Beacon] {
            assert_eq!(count(&off, surface), 0, "{kind} {surface:?}");
        }
        assert!(on.surfaces.len() >= off.surfaces.len(), "{kind}");
    }
    let on = debris("wreck", 6).generate_surfaces().unwrap();
    let off = with(debris("wreck", 6), "lights", ParamValue::Bool(false))
        .generate_surfaces()
        .unwrap();
    assert_eq!(count(&on, Surface::Window), count(&off, Surface::Window));
    assert!(count(&on, Surface::Glow) > count(&off, Surface::Glow));
}
