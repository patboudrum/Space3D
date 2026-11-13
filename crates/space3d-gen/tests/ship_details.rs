//! Ship v2 (P3.4): details are valid, deterministic, symmetric and correctly labelled.

use glam::DVec3;
use space3d_gen::{Generated, ParamValue, Recipe, Surface};

fn recipe(seed: u64) -> Recipe {
    Recipe::new("ship", seed).unwrap()
}

fn with(mut r: Recipe, id: &str, value: ParamValue) -> Recipe {
    r.params.set(id, value);
    r
}

fn bare(seed: u64) -> Recipe {
    let r = with(recipe(seed), "panels", ParamValue::Float(0.0));
    let r = with(r, "windows", ParamValue::Float(0.0));
    let r = with(r, "antennas", ParamValue::Int(0));
    with(r, "lights", ParamValue::Bool(false))
}

fn centroids(g: &Generated, surface: Surface) -> Vec<DVec3> {
    let (positions, faces) = g.mesh.to_polygons();
    g.surfaces
        .iter()
        .zip(&faces)
        .filter(|&(&s, _)| s == surface)
        .map(|(_, f)| f.iter().map(|&i| positions[i as usize]).sum::<DVec3>() / f.len() as f64)
        .collect()
}

fn count(g: &Generated, surface: Surface) -> usize {
    g.surfaces.iter().filter(|&&s| s == surface).count()
}

#[test]
fn every_face_is_labelled_and_every_surface_shows_up_by_default() {
    let g = recipe(7).generate_surfaces().unwrap();
    assert_eq!(g.surfaces.len(), g.mesh.face_count());
    for s in Surface::ALL {
        assert!(count(&g, s) > 0, "no {s:?} face");
    }
}

#[test]
fn the_labels_are_deterministic() {
    for seed in [0, 3, 99] {
        let a = recipe(seed).generate_surfaces().unwrap();
        let b = recipe(seed).generate_surfaces().unwrap();
        assert_eq!(a.surfaces, b.surfaces);
        assert_eq!(a.mesh.to_polygons().1, b.mesh.to_polygons().1);
    }
}

#[test]
fn navigation_lights_are_red_to_port_and_green_to_starboard() {
    for seed in 0..30 {
        let g = recipe(seed).generate_surfaces().unwrap();
        let (port, starboard) = (
            centroids(&g, Surface::Port),
            centroids(&g, Surface::Starboard),
        );
        assert_eq!(port.len(), starboard.len(), "seed {seed}");
        assert!(port.iter().all(|c| c.x > 0.0), "seed {seed}");
        assert!(starboard.iter().all(|c| c.x < 0.0), "seed {seed}");
    }
}

#[test]
fn the_engine_glow_is_behind_the_hull() {
    let g = recipe(1).generate_surfaces().unwrap();
    let (lo, _) = g.mesh.bounds().unwrap();
    let glow = centroids(&g, Surface::Glow);
    assert_eq!(glow.len() % 2, 0, "two engines by default, mirrored");
    // The nozzle ends the ship at the back: the glow sits in the last tenth of the length.
    assert!(glow.iter().all(|c| c.z < lo.z * 0.8));
}

#[test]
fn details_can_be_switched_off() {
    let full = recipe(5).generate_surfaces().unwrap();
    let bare = bare(5).generate_surfaces().unwrap();
    assert!(bare.mesh.face_count() < full.mesh.face_count());
    for s in [Surface::Port, Surface::Starboard, Surface::Beacon] {
        assert_eq!(count(&bare, s), 0, "{s:?}");
    }
    // Only the bridge strip is left as a window.
    assert_eq!(count(&bare, Surface::Window), 6);
    assert!(count(&full, Surface::Window) > 6);
}

#[test]
fn details_do_not_move_the_hull() {
    // The hull is built first: its vertices are the same whatever the details.
    let bits = |g: &Generated| {
        g.mesh.to_polygons().0[..7 * 8]
            .iter()
            .map(|p| p.to_array().map(f64::to_bits))
            .collect::<Vec<_>>()
    };
    for seed in [2, 8, 21] {
        let (a, b) = (
            recipe(seed).generate_surfaces().unwrap(),
            bare(seed).generate_surfaces().unwrap(),
        );
        assert_eq!(bits(&a), bits(&b), "seed {seed}");
    }
}

#[test]
fn maximal_details_stay_valid_on_every_hull() {
    for hull in ["dart", "wedge", "brick", "hammer", "cigar"] {
        for wings in ["none", "delta"] {
            let r = with(recipe(11), "hull", ParamValue::Choice(hull.into()));
            let r = with(r, "wings", ParamValue::Choice(wings.into()));
            let r = with(r, "panels", ParamValue::Float(1.0));
            let r = with(r, "windows", ParamValue::Float(1.0));
            let r = with(r, "antennas", ParamValue::Int(4));
            let g = r.generate_surfaces().unwrap();
            assert!(g.mesh.signed_volume() > 0.0, "{hull}/{wings}");
            assert!(count(&g, Surface::Beacon) > 0 && count(&g, Surface::Port) > 0);
            assert!(centroids(&g, Surface::Port).iter().all(|c| c.x > 0.0));
        }
    }
}

#[test]
fn the_pylon_has_no_labels_but_hull() {
    let g = Recipe::new("pylon", 4)
        .unwrap()
        .generate_surfaces()
        .unwrap();
    assert!(g.surfaces.iter().all(|&s| s == Surface::Hull));
}
