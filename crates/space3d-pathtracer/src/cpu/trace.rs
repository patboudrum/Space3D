//! Ray queries on the BVH for the CPU tracer: a fixed-size stack, no allocation per ray.

use glam::Vec3;

use crate::bvh::{Bvh, Hit, hit_triangle, hits_box};

/// Deepest stack a traversal needs (the tree is built a few levels per decade of triangles).
const STACK: usize = 64;

/// The nearest hit of `o + t d` with `0 < t < t_max` (`any`: the first one found, for shadow
/// rays). `d` is a unit vector, so `t` is a distance.
pub(super) fn trace(bvh: &Bvh, o: Vec3, d: Vec3, t_max: f32, any: bool) -> Option<Hit> {
    if bvh.nodes.is_empty() {
        return None;
    }
    // Keep components off zero so the slab test never multiplies 0 by infinity.
    let safe = d.to_array().map(|c| {
        if c.abs() < 1e-20 {
            1e-20f32.copysign(c)
        } else {
            c
        }
    });
    let inv = safe.map(|c| 1.0 / c);
    let (o, d) = (o.to_array(), d.to_array());
    let mut best = t_max;
    let mut found = None;
    let mut stack = [0u32; STACK];
    let mut top = 1;
    while top > 0 {
        top -= 1;
        let i = stack[top];
        let n = &bvh.nodes[i as usize];
        if !hits_box(n, o, inv, best) {
            continue;
        }
        if n.count == 0 {
            if top + 2 > STACK {
                continue; // cannot happen with a tree of this size; never overflow
            }
            stack[top] = n.first;
            stack[top + 1] = i + 1;
            top += 2;
            continue;
        }
        for k in n.first..n.first + n.count {
            if let Some(t) = hit_triangle(&bvh.tris[k as usize], o, d)
                && t < best
            {
                best = t;
                found = Some(Hit { t, tri: k });
                if any {
                    return found;
                }
            }
        }
    }
    found
}
