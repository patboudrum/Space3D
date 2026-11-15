//! The BVH against a brute-force search.

use glam::DMat4;
use space3d_pathtracer::{Bvh, PtObject, PtScene, Tri, triangles};

mod common;
use common::*;

/// Small deterministic generator (no external crate, same numbers everywhere).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / 16_777_216.0
    }
    fn vec(&mut self, scale: f32) -> [f32; 3] {
        [0, 1, 2].map(|_| (self.next() - 0.5) * scale)
    }
}

fn brute(tris: &[Tri], o: [f32; 3], d: [f32; 3]) -> Option<f32> {
    let v = glam::Vec3::from;
    let mut best: Option<f32> = None;
    for t in tris {
        let p = v(d).cross(v(t.e2));
        let det = v(t.e1).dot(p);
        if det.abs() < 1e-12 {
            continue;
        }
        let s = (v(o) - v(t.v0)) / det;
        let u = s.dot(p);
        let q = s.cross(v(t.e1));
        let w = v(d).dot(q);
        let dist = v(t.e2).dot(q);
        if u >= 0.0 && w >= 0.0 && u + w <= 1.0 && dist > 1e-6 && best.is_none_or(|b| dist < b) {
            best = Some(dist);
        }
    }
    best
}

#[test]
fn closest_hit_matches_brute_force() {
    let mut rng = Lcg(42);
    let tris: Vec<Tri> = (0..3000)
        .map(|_| {
            let v0 = rng.vec(20.0);
            Tri {
                v0,
                e1: rng.vec(2.0),
                e2: rng.vec(2.0),
                material: 0,
                uv: [[0.0; 2]; 3],
                normals: [0; 3],
                id: 0,
            }
        })
        .collect();
    let bvh = Bvh::build(tris.clone());
    assert_eq!(bvh.tris.len(), tris.len());
    let mut hits = 0;
    for _ in 0..2000 {
        let o = rng.vec(30.0);
        let d = rng.vec(2.0);
        let expected = brute(&tris, o, d);
        let got = bvh.closest_hit(o, d, f32::INFINITY).map(|h| h.t);
        match (expected, got) {
            (None, None) => {}
            (Some(a), Some(b)) => {
                hits += 1;
                assert!((a - b).abs() <= 1e-4 * a.max(1.0), "{a} vs {b}");
            }
            other => panic!("brute force and BVH disagree: {other:?}"),
        }
    }
    assert!(hits > 100, "the rays must hit something ({hits})");
}

#[test]
fn every_node_contains_its_children_and_leaves_cover_the_triangles_once() {
    let mut rng = Lcg(7);
    let tris: Vec<Tri> = (0..1000)
        .map(|_| Tri {
            v0: rng.vec(10.0),
            e1: rng.vec(1.0),
            e2: rng.vec(1.0),
            material: 0,
            uv: [[0.0; 2]; 3],
            normals: [0; 3],
            id: 0,
        })
        .collect();
    let bvh = Bvh::build(tris);
    let mut covered = vec![0u32; bvh.tris.len()];
    for (i, n) in bvh.nodes.iter().enumerate() {
        if n.count == 0 {
            for c in [i + 1, n.first as usize] {
                let c = &bvh.nodes[c];
                for k in 0..3 {
                    assert!(n.min[k] <= c.min[k] && n.max[k] >= c.max[k]);
                }
            }
        } else {
            for t in n.first..n.first + n.count {
                covered[t as usize] += 1;
            }
        }
    }
    assert!(covered.iter().all(|&c| c == 1));
}

#[test]
fn scene_triangles_are_camera_relative_and_degenerate_ones_dropped() {
    let scene = PtScene {
        objects: vec![PtObject::new(
            sphere(1.0),
            DMat4::from_translation(glam::DVec3::new(1e9, 0.0, 0.0)),
            0,
        )],
        ..PtScene::default()
    };
    let near = triangles(&scene, glam::DVec3::new(1e9, 0.0, 0.0));
    assert!(!near.is_empty());
    // Far from the origin, but relative to the eye the ball is still a unit ball, exactly.
    assert!(
        near.iter()
            .all(|t| t.v0.iter().all(|c| c.abs() <= 1.0 + 1e-6))
    );
    let flat_scene = PtScene {
        objects: vec![PtObject::new(
            sphere(1.0),
            DMat4::from_scale(glam::DVec3::ZERO),
            0,
        )],
        ..PtScene::default()
    };
    assert!(triangles(&flat_scene, glam::DVec3::ZERO).is_empty());
}

#[test]
fn an_empty_scene_renders_the_sky() {
    let Some(gpu) = device() else { return };
    let scene = PtScene {
        sky: [0.25, 0.5, 0.75],
        ..PtScene::default()
    };
    let image = render(&gpu, &scene, &top_camera(3.0, 40.0), &options(16, 12, 2));
    assert!(
        image
            .iter()
            .all(|p| (p[0] - 0.25).abs() < 1e-6 && (p[2] - 0.75).abs() < 1e-6)
    );
}
