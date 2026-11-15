//! Light tree: a binary hierarchy over the glowing triangles, walked at random by the shader.
//!
//! At a shading point the shader goes down from the root, at every node choosing a child with
//! a probability proportional to its *importance* there (flux, distance to its box, and a bound
//! on the cosine at the receiver), so many small sources cost one shadow ray and the near,
//! bright ones are drawn the most (Conty & Kulla 2018, written from the paper's idea: this
//! tree bounds the cosine at the source with a *double* cone of orientations, as the emission
//! is two-sided). The same importance, evaluated
//! from the previous vertex of a path, gives the probability of a glowing triangle that a
//! bounce finds, for the multiple importance sampling.
//!
//! Layout of the nodes: the `n - 1` inner nodes first (root = node 0), then the `n` leaves in
//! the order of the emitter list, so the leaf of entry `k` is node `n - 1 + k`. A node holds
//! its box, its flux, its parent and its orientation cone (an axis line and the cosine of the
//! half-angle around it); an inner node its two children (`a`, `b`), a leaf its instance (`a`),
//! its triangle (`b`) and its world area.

use glam::{Quat, Vec3};

/// The parent of the root.
pub(crate) const NO_PARENT: u32 = u32::MAX;

/// Bytes per node: four `vec4`.
pub(crate) const NODE_BYTES: usize = 64;

/// Bins of the split search.
const BINS: usize = 12;

/// Below this depth the cost-guided splits are trusted; deeper ones halve the range.
const MAX_GUIDED_DEPTH: u32 = 48;

/// One glowing triangle as the tree sees it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Leaf {
    /// World box.
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// Summed emission times world area.
    pub flux: f32,
    /// The instance that places the triangle, the triangle (global index), its world area.
    pub inst: u32,
    pub tri: u32,
    pub area: f32,
    /// Unit normal of the triangle in the world.
    pub axis: [f32; 3],
    /// Cosine of the half-angle of the cone (both ways) around `axis` that holds the leaf's
    /// emission normals: 1 for a flat emitter, 0 for one that shines everywhere.
    pub cos_o: f32,
}

/// A node of the tree (see the module documentation for what `a` and `b` mean).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Node {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    pub flux: f32,
    pub parent: u32,
    pub a: u32,
    pub b: u32,
    pub area: f32,
    /// Axis of the orientation cone and the cosine of its half-angle (`<= 0`: every direction).
    pub axis: [f32; 3],
    pub cos_o: f32,
}

#[derive(Clone, Copy)]
struct Bounds {
    lo: [f32; 3],
    hi: [f32; 3],
}

impl Bounds {
    const EMPTY: Self = Self {
        lo: [f32::INFINITY; 3],
        hi: [f32::NEG_INFINITY; 3],
    };

    fn grow(&mut self, lo: [f32; 3], hi: [f32; 3]) {
        for k in 0..3 {
            self.lo[k] = self.lo[k].min(lo[k]);
            self.hi[k] = self.hi[k].max(hi[k]);
        }
    }

    fn extent(&self, axis: usize) -> f32 {
        self.hi[axis] - self.lo[axis]
    }

    fn diagonal(&self) -> f32 {
        (0..3).map(|k| self.extent(k).powi(2)).sum::<f32>().sqrt()
    }

    fn area(&self) -> f32 {
        let [x, y, z] = [0, 1, 2].map(|k| self.extent(k));
        x * y + y * z + z * x
    }
}

/// Smallest double cone (axis line, cosine of the half-angle) holding both given ones.
fn merge_cones(a: ([f32; 3], f32), b: ([f32; 3], f32)) -> ([f32; 3], f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (aa, mut bb) = (Vec3::from(a.0), Vec3::from(b.0));
    if aa.dot(bb) < 0.0 {
        bb = -bb;
    }
    let (ta, tb) = (a.1.clamp(-1.0, 1.0).acos(), b.1.clamp(-1.0, 1.0).acos());
    let td = aa.dot(bb).clamp(-1.0, 1.0).acos();
    if (td + tb).min(PI) <= ta {
        return a;
    }
    if (td + ta).min(PI) <= tb {
        return (bb.to_array(), b.1);
    }
    let to = 0.5 * (ta + td + tb);
    if to >= FRAC_PI_2 {
        return (a.0, 0.0);
    }
    let turn = aa.cross(bb).normalize_or_zero();
    let axis = Quat::from_axis_angle(turn, to - ta) * aa;
    // A hair wider: the rotated axis is not exact.
    (axis.to_array(), (to + 1e-4).min(FRAC_PI_2).cos())
}

fn centre(l: &Leaf, axis: usize) -> f32 {
    0.5 * (l.lo[axis] + l.hi[axis])
}

/// Cost of one side of a split: its flux times its box's area, times how long the box is
/// compared with its extent along the split axis (long thin groups are bad to keep together).
fn side_cost(flux: f32, b: &Bounds, axis: usize) -> f32 {
    let long = b.diagonal() / b.extent(axis).max(1e-6 * b.diagonal()).max(1e-30);
    flux * b.area() * long
}

/// Reorders `items` and returns where the second child starts (`1..items.len()`).
fn split(leaves: &[Leaf], items: &mut [u32], depth: u32) -> usize {
    let mut cb = Bounds::EMPTY;
    for &i in items.iter() {
        let l = &leaves[i as usize];
        let c = [0, 1, 2].map(|k| centre(l, k));
        cb.grow(c, c);
    }
    let mut best: Option<(f32, usize, usize)> = None; // cost, axis, last bin of the left side
    for axis in 0..3 {
        let extent = cb.extent(axis);
        if depth >= MAX_GUIDED_DEPTH || !extent.is_finite() || extent <= 0.0 {
            continue;
        }
        let bin = |l: &Leaf| {
            (((centre(l, axis) - cb.lo[axis]) / extent * BINS as f32) as usize).min(BINS - 1)
        };
        let mut bins = [(Bounds::EMPTY, 0.0f32, 0usize); BINS];
        for &i in items.iter() {
            let l = &leaves[i as usize];
            let e = &mut bins[bin(l)];
            e.0.grow(l.lo, l.hi);
            e.1 += l.flux;
            e.2 += 1;
        }
        // Cost of every left side (bins 0..=k), then of every right side (bins k+1..).
        let mut left = [(0.0f32, 0usize); BINS];
        let (mut b, mut f, mut c) = (Bounds::EMPTY, 0.0, 0);
        for (k, e) in bins.iter().enumerate() {
            if e.2 > 0 {
                b.grow(e.0.lo, e.0.hi);
            }
            f += e.1;
            c += e.2;
            left[k] = (if c > 0 { side_cost(f, &b, axis) } else { 0.0 }, c);
        }
        let (mut b, mut f, mut c) = (Bounds::EMPTY, 0.0, 0);
        for k in (1..BINS).rev() {
            let e = &bins[k];
            if e.2 > 0 {
                b.grow(e.0.lo, e.0.hi);
            }
            f += e.1;
            c += e.2;
            let (lc, ln) = left[k - 1];
            let cost = lc + side_cost(f, &b, axis);
            if ln > 0 && c > 0 && cost.is_finite() && best.is_none_or(|x| cost < x.0) {
                best = Some((cost, axis, k - 1));
            }
        }
    }
    if let Some((_, axis, last)) = best {
        let extent = cb.extent(axis);
        let mut at = 0;
        for j in 0..items.len() {
            let l = &leaves[items[j] as usize];
            let bin =
                (((centre(l, axis) - cb.lo[axis]) / extent * BINS as f32) as usize).min(BINS - 1);
            if bin <= last {
                items.swap(at, j);
                at += 1;
            }
        }
        if at > 0 && at < items.len() {
            return at;
        }
    }
    // Nothing to separate (same place, or too deep): halve along the widest axis, ties by index.
    let axis = (0..3)
        .max_by(|&a, &b| cb.extent(a).total_cmp(&cb.extent(b)))
        .unwrap_or(0);
    items.sort_unstable_by(|&a, &b| {
        centre(&leaves[a as usize], axis)
            .total_cmp(&centre(&leaves[b as usize], axis))
            .then(a.cmp(&b))
    });
    items.len() / 2
}

/// Builds the tree over `leaves` (the leaves keep their order, see the module documentation).
/// Empty input gives no nodes; one leaf is its own root.
pub(crate) fn build(leaves: &[Leaf]) -> Vec<Node> {
    let n = leaves.len();
    if n == 0 {
        return Vec::new();
    }
    let inner = n - 1;
    let mut nodes = vec![Node::default(); inner + n];
    for (i, l) in leaves.iter().enumerate() {
        nodes[inner + i] = Node {
            lo: l.lo,
            hi: l.hi,
            flux: l.flux,
            parent: NO_PARENT,
            a: l.inst,
            b: l.tri,
            area: l.area,
            axis: l.axis,
            cos_o: l.cos_o,
        };
    }
    nodes[0].parent = NO_PARENT; // the root (an inner node, or the only leaf)
    let mut order: Vec<u32> = (0..n as u32).collect();
    let mut next = 0usize;
    // Ranges still to cut: (start, end, parent, which child of it, depth).
    let mut stack = vec![(0usize, n, NO_PARENT, 0u8, 0u32)];
    while let Some((start, end, parent, side, depth)) = stack.pop() {
        let id = if end - start == 1 {
            inner + order[start] as usize
        } else {
            next += 1;
            next - 1
        };
        if parent != NO_PARENT {
            nodes[id].parent = parent;
            let p = &mut nodes[parent as usize];
            *(if side == 0 { &mut p.a } else { &mut p.b }) = id as u32;
        }
        if end - start == 1 {
            continue;
        }
        let mut b = Bounds::EMPTY;
        let mut flux = 0.0;
        for &i in &order[start..end] {
            let l = &leaves[i as usize];
            b.grow(l.lo, l.hi);
            flux += l.flux;
        }
        nodes[id].lo = b.lo;
        nodes[id].hi = b.hi;
        nodes[id].flux = flux;
        let mid = start + split(leaves, &mut order[start..end], depth);
        stack.push((mid, end, id as u32, 1, depth + 1));
        stack.push((start, mid, id as u32, 0, depth + 1));
    }
    // Children have larger numbers than their parent: merging from the last inner node up
    // finds both children's cones ready.
    for id in (0..inner).rev() {
        let [a, b] = [nodes[id].a, nodes[id].b].map(|c| nodes[c as usize]);
        let (axis, cos_o) = merge_cones((a.axis, a.cos_o), (b.axis, b.cos_o));
        nodes[id].axis = axis;
        nodes[id].cos_o = cos_o;
    }
    nodes
}

/// The nodes as the shader reads them.
pub(crate) fn bytes(nodes: &[Node]) -> Vec<u8> {
    let mut out = Vec::with_capacity(nodes.len() * NODE_BYTES);
    for n in nodes {
        let words = [
            n.lo[0].to_bits(),
            n.lo[1].to_bits(),
            n.lo[2].to_bits(),
            n.flux.to_bits(),
            n.hi[0].to_bits(),
            n.hi[1].to_bits(),
            n.hi[2].to_bits(),
            n.parent,
            n.a,
            n.b,
            n.area.to_bits(),
            n.cos_o.to_bits(),
            n.axis[0].to_bits(),
            n.axis[1].to_bits(),
            n.axis[2].to_bits(),
            0,
        ];
        words.iter().for_each(|w| out.extend(w.to_le_bytes()));
    }
    out
}

#[cfg(test)]
mod tests;
