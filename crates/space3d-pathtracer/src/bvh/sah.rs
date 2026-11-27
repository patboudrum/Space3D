//! The binned surface-area-heuristic build of the tree: the order of the primitives and the nodes.

use super::*;

/// The order of the primitives of `boxes` and the tree over them (leaves of up to `leaf`).
pub(super) fn build_tree(boxes: &[Aabb], leaf: usize) -> (Vec<u32>, Vec<Node>) {
    if boxes.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let centers: Vec<[f32; 3]> = boxes
        .iter()
        .map(|b| [0, 1, 2].map(|k| 0.5 * (b.min[k] + b.max[k])))
        .collect();
    let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
    let mut nodes = Vec::with_capacity(boxes.len() / 2 + 1);
    let ctx = Ctx {
        boxes,
        centers: &centers,
        leaf,
    };
    ctx.split(&mut order, 0, &mut nodes);
    (order, nodes)
}

struct Ctx<'a> {
    boxes: &'a [Aabb],
    centers: &'a [[f32; 3]],
    leaf: usize,
}

impl Ctx<'_> {
    /// Appends the node of `order[..]` (whose triangles start at `base` in the final order) and
    /// its subtree; returns the node's index.
    fn split(&self, order: &mut [u32], base: u32, nodes: &mut Vec<Node>) -> u32 {
        let me = nodes.len() as u32;
        let mut bx = Aabb::EMPTY;
        let mut cb = Aabb::EMPTY;
        for &i in order.iter() {
            bx.union(&self.boxes[i as usize]);
            cb.grow(self.centers[i as usize]);
        }
        nodes.push(Node {
            min: bx.min,
            first: base,
            max: bx.max,
            count: order.len() as u32,
        });
        if order.len() <= self.leaf {
            return me;
        }
        let Some(mid) = self.partition(order, &bx, &cb) else {
            return me;
        };
        let (left, right) = order.split_at_mut(mid);
        self.split(left, base, nodes);
        let r = self.split(right, base + mid as u32, nodes);
        nodes[me as usize].first = r;
        nodes[me as usize].count = 0;
        me
    }

    /// Reorders `order` around the cheapest binned split; returns the size of the left part,
    /// or `None` when a leaf is better (or the centres coincide).
    fn partition(&self, order: &mut [u32], bx: &Aabb, cb: &Aabb) -> Option<usize> {
        let extent = [0, 1, 2].map(|k| cb.max[k] - cb.min[k]);
        let mut best: Option<(f32, usize, usize)> = None; // cost, axis, first bin of the right side
        for axis in (0..3).filter(|&k| extent[k] > 0.0) {
            let bin = |c: f32| {
                (((c - cb.min[axis]) / extent[axis]) * BINS as f32).min(BINS as f32 - 1.0) as usize
            };
            let mut count = [0u32; BINS];
            let mut area = [Aabb::EMPTY; BINS];
            for &i in order.iter() {
                let b = bin(self.centers[i as usize][axis]);
                count[b] += 1;
                area[b].union(&self.boxes[i as usize]);
            }
            for split in 1..BINS {
                let (mut l, mut r) = (Aabb::EMPTY, Aabb::EMPTY);
                let (mut nl, mut nr) = (0, 0);
                for b in 0..BINS {
                    if b < split {
                        l.union(&area[b]);
                        nl += count[b];
                    } else {
                        r.union(&area[b]);
                        nr += count[b];
                    }
                }
                if nl == 0 || nr == 0 {
                    continue;
                }
                let cost = l.area() * nl as f32 + r.area() * nr as f32;
                if best.is_none_or(|(c, _, _)| cost < c) {
                    best = Some((cost, axis, split));
                }
            }
        }
        let (cost, axis, split) = best?;
        // A leaf costs one box-area per triangle; splitting must beat it (a node visit ~ 1 tri).
        if order.len() <= 2 * self.leaf && cost >= bx.area() * order.len() as f32 {
            return None;
        }
        let bin = |c: f32| {
            (((c - cb.min[axis]) / extent[axis]) * BINS as f32).min(BINS as f32 - 1.0) as usize
        };
        let mut mid = 0;
        for k in 0..order.len() {
            if bin(self.centers[order[k] as usize][axis]) < split {
                order.swap(k, mid);
                mid += 1;
            }
        }
        (mid > 0 && mid < order.len()).then_some(mid)
    }
}
