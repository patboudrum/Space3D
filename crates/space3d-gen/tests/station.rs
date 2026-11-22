//! The station generator (extra of P4.7): three kinds, valid for every combination,
//! deterministic, bounded by `size`, labelled.

use space3d_gen::{Generated, ParamKind, ParamValue, Recipe, Surface, find};
use space3d_mesh::HalfEdgeMesh;

const KINDS: [&str; 3] = ["wheel", "spine", "hub"];

fn station(kind: &str, seed: u64) -> Recipe {
    let mut r = Recipe::new("station", seed).unwrap();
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
        for seed in 0..8 {
            let g = station(kind, seed).generate_surfaces().unwrap();
            assert!(g.mesh.signed_volume() > 0.0, "{kind} {seed}");
            assert_eq!(g.surfaces.len(), g.mesh.face_count());
            let (lo, hi) = g.mesh.bounds().unwrap();
            // Default size 200: nothing sticks out of the 200-wide box, and it is not tiny (half the size at least).
            for (a, b) in [(lo.x, hi.x), (lo.z, hi.z)] {
                assert!(a >= -100.0 - 1e-6 && b <= 100.0 + 1e-6, "{kind} {seed}");
            }
            assert!(hi.x - lo.x > 100.0 || hi.z - lo.z > 100.0, "{kind} {seed}");
            // Lit windows, docking mouths and a beacon on top.
            assert!(count(&g, Surface::Window) > 0, "{kind}");
            assert!(count(&g, Surface::Glow) > 0, "{kind}");
            assert!(count(&g, Surface::Beacon) > 0, "{kind}");
        }
    }
}

#[test]
fn the_size_parameter_scales_the_station() {
    for kind in KINDS {
        let small = station(kind, 3).generate().unwrap().bounds().unwrap();
        let big = with(station(kind, 3), "size", ParamValue::Float(2000.0))
            .generate()
            .unwrap()
            .bounds()
            .unwrap();
        let ratio = (big.1.x - big.0.x) / (small.1.x - small.0.x);
        assert!((ratio - 10.0).abs() < 1e-6, "{kind}: {ratio}");
    }
}

#[test]
fn the_wheel_and_the_hub_turn_around_y_and_the_truss_lies_along_x() {
    let (lo, hi) = station("spine", 1).generate().unwrap().bounds().unwrap();
    assert!(hi.x - lo.x > 2.0 * (hi.z - lo.z));
    for kind in ["wheel", "hub"] {
        let (lo, hi) = station(kind, 1).generate().unwrap().bounds().unwrap();
        let (dx, dz) = (hi.x - lo.x, hi.z - lo.z);
        assert!((dx - dz).abs() < 0.15 * dx, "{kind}: {dx} x {dz}");
    }
}

#[test]
fn every_combination_of_choices_is_valid_and_deterministic() {
    for kind in KINDS {
        for modules in [0, 5, 16] {
            for arms in [3, 4, 8] {
                for lights in [false, true] {
                    let r = with(station(kind, 5), "modules", ParamValue::Int(modules));
                    let r = with(r, "arms", ParamValue::Int(arms));
                    let r = with(r, "lights", ParamValue::Bool(lights));
                    let a = r.generate().unwrap();
                    assert!(a.signed_volume() > 0.0, "{kind} {modules} {arms}");
                    assert_eq!(bits(&a), bits(&r.generate().unwrap()), "{kind}");
                }
            }
        }
    }
}

#[test]
fn the_extremes_of_every_parameter_are_valid() {
    let def = find("station").unwrap();
    for kind in KINDS {
        for pick_max in [false, true] {
            let mut recipe = station(kind, 9);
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
fn the_seed_varies_the_modules_and_the_kinds_differ() {
    for kind in KINDS {
        let a = bits(&station(kind, 1).generate().unwrap());
        let b = bits(&station(kind, 2).generate().unwrap());
        assert_ne!(a, b, "{kind}: the seed changes nothing");
    }
    let wheel = bits(&station("wheel", 1).generate().unwrap());
    assert_ne!(wheel, bits(&station("hub", 1).generate().unwrap()));
}

#[test]
fn more_modules_make_a_bigger_station_and_none_is_allowed() {
    for kind in KINDS {
        let faces = |n| {
            with(station(kind, 4), "modules", ParamValue::Int(n))
                .generate()
                .unwrap()
                .face_count()
        };
        assert!(faces(12) > faces(2), "{kind}");
        assert!(faces(2) > faces(0), "{kind}");
    }
}

#[test]
fn the_lights_flag_switches_off_the_glow_and_the_navigation_lights() {
    for kind in KINDS {
        let on = station(kind, 6).generate_surfaces().unwrap();
        let off = with(station(kind, 6), "lights", ParamValue::Bool(false))
            .generate_surfaces()
            .unwrap();
        assert_eq!(
            count(&on, Surface::Window),
            count(&off, Surface::Window),
            "{kind}"
        );
        assert_eq!(
            count(&off, Surface::Port) + count(&off, Surface::Starboard),
            0
        );
        assert!(
            count(&on, Surface::Glow) > count(&off, Surface::Glow),
            "{kind}"
        );
    }
}

#[test]
fn the_truss_has_a_red_light_on_the_left_and_a_green_one_on_the_right() {
    let g = station("spine", 1).generate_surfaces().unwrap();
    let (positions, faces) = g.mesh.to_polygons();
    for (surface, side) in [(Surface::Port, -1.0), (Surface::Starboard, 1.0)] {
        let faces_of: Vec<_> = faces
            .iter()
            .zip(&g.surfaces)
            .filter(|(_, s)| **s == surface)
            .collect();
        assert!(!faces_of.is_empty(), "{surface:?}");
        for (face, _) in faces_of {
            let x: f64 =
                face.iter().map(|&i| positions[i as usize].x).sum::<f64>() / face.len() as f64;
            assert!(x * side > 0.0, "{surface:?} at {x}");
        }
    }
}
