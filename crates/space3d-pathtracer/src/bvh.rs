//! The scene as camera-relative triangles and a bounding volume hierarchy over them.
//!
//! Positions are subtracted from the eye in `f64` before they become `f32` (large-scale scenes
//! stay precise near the camera). The tree is built with a binned surface-area heuristic and
//! laid out depth first: the left child of an inner node is the next node, the right child's
//! index is stored. The same layout is walked by the GPU shader and by [`Bvh::closest_hit`].

use glam::{DMat4, DVec3};

use crate::bodies::ID_MASK;
use crate::normals::packed_normals;
use crate::scene::{PtObject, PtScene};

/// Most triangles in a leaf.
const LEAF_SIZE: usize = 4;
/// Candidate split planes per axis.
const BINS: usize = 16;

/// A triangle: first corner, two edges, material palette index, UV and normals of the corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tri {
    /// First corner (relative to the camera).
    pub v0: [f32; 3],
    /// `v1 - v0`.
    pub e1: [f32; 3],
    /// `v2 - v0`.
    pub e2: [f32; 3],
    /// Palette index (0 = default).
    pub material: u32,
    /// Triplanar UV of the three corners (object-local units), for procedural patterns.
    pub uv: [[f32; 2]; 3],
    /// Smooth normals of the three corners, packed (see `normals::encode`) in the triangle's own
    /// space (the mesh's, for an instanced tree); all zero = flat shading.
    pub normals: [u32; 3],
    /// Identifier of the object it belongs to (the ID pass; not part of [`Bvh::tri_bytes`]).
    pub id: u32,
}

/// A node as the shader reads it (32 bytes): a leaf has `count > 0` triangles from `first`;
/// an inner node has `count == 0` and its right child at `first`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    /// Box minimum.
    pub min: [f32; 3],
    /// Leaf: first triangle. Inner: right child.
    pub first: u32,
    /// Box maximum.
    pub max: [f32; 3],
    /// Leaf: triangle count. Inner: 0.
    pub count: u32,
}

/// Nearest intersection found by [`Bvh::closest_hit`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Distance along the ray.
    pub t: f32,
    /// Index into [`Bvh::tris`].
    pub tri: u32,
}

/// Triangles (in leaf order) and the tree over them.
#[derive(Debug, Clone, Default)]
pub struct Bvh {
    /// The triangles, reordered so that each leaf is a contiguous run.
    pub tris: Vec<Tri>,
    /// The nodes; the root is node 0 (empty when there are no triangles).
    pub nodes: Vec<Node>,
}

/// Flattens the objects of `scene` into world-space triangles relative to `eye`; degenerate or
/// non-finite triangles are dropped.
pub fn triangles(scene: &PtScene, eye: DVec3) -> Vec<Tri> {
    let mut out = Vec::new();
    for object in &scene.objects {
        push_object(&mut out, object, object.world, eye, scene.smooth_angle);
    }
    out
}

/// Appends the triangles of `object` placed by `m` (instead of its own matrix), minus `eye`,
/// with smooth normals across edges flatter than `smooth_angle` degrees (0 = flat shading).
pub(crate) fn push_object(
    out: &mut Vec<Tri>,
    object: &PtObject,
    m: DMat4,
    eye: DVec3,
    smooth_angle: f32,
) {
    let mesh = &*object.mesh;
    let smooth = packed_normals(mesh, smooth_angle, m);
    let place = |i: u32| {
        let p = mesh.positions[i as usize];
        m.transform_point3(DVec3::new(p[0].into(), p[1].into(), p[2].into())) - eye
    };
    for (k, t) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let (a, b, c) = (place(t[0]), place(t[1]), place(t[2]));
        let n = (b - a).cross(c - a);
        if !(n.is_finite() && n.length_squared() > 0.0) {
            continue;
        }
        let face = mesh.face_ids.get(t[0] as usize).copied().unwrap_or(0) as usize;
        let material = object
            .face_materials
            .as_ref()
            .and_then(|f| f.get(face).copied())
            .unwrap_or(object.material);
        out.push(Tri {
            v0: a.as_vec3().to_array(),
            e1: (b - a).as_vec3().to_array(),
            e2: (c - a).as_vec3().to_array(),
            material,
            uv: t.map(|i| mesh.uvs.get(i as usize).copied().unwrap_or([0.0; 2])),
            normals: smooth.get(k).copied().unwrap_or([0; 3]),
            id: object.id & ID_MASK,
        });
    }
}

#[derive(Clone, Copy)]
struct Aabb {
    min: [f32; 3],
    max: [f32; 3],
}

impl Aabb {
    const EMPTY: Aabb = Aabb {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };

    fn grow(&mut self, p: [f32; 3]) {
        for (k, &v) in p.iter().enumerate() {
            self.min[k] = self.min[k].min(v);
            self.max[k] = self.max[k].max(v);
        }
    }

    fn union(&mut self, o: &Aabb) {
        self.grow(o.min);
        self.grow(o.max);
    }

    fn area(&self) -> f32 {
        let d = [0, 1, 2].map(|k| (self.max[k] - self.min[k]).max(0.0));
        2.0 * (d[0] * d[1] + d[1] * d[2] + d[2] * d[0])
    }
}

fn bounds(t: &Tri) -> Aabb {
    let mut b = Aabb::EMPTY;
    for p in [[0.0; 3], t.e1, t.e2] {
        b.grow([t.v0[0] + p[0], t.v0[1] + p[1], t.v0[2] + p[2]]);
    }
    b
}

impl Bvh {
    /// Builds the tree over `tris`.
    pub fn build(tris: Vec<Tri>) -> Self {
        let boxes: Vec<Aabb> = tris.iter().map(bounds).collect();
        let (order, nodes) = build_tree(&boxes, LEAF_SIZE);
        let tris = order.iter().map(|&i| tris[i as usize]).collect();
        Self { tris, nodes }
    }

    /// Appends `other` (its nodes after this tree's, its triangles after this one's) and
    /// returns the index of its root and of its first triangle.
    pub(crate) fn append(&mut self, other: Bvh) -> (u32, u32) {
        let (node_at, tri_at) = (self.nodes.len() as u32, self.tris.len() as u32);
        for mut n in other.nodes {
            n.first += if n.count == 0 { node_at } else { tri_at };
            self.nodes.push(n);
        }
        self.tris.extend(other.tris);
        (node_at, tri_at)
    }

    /// A tree over boxes (`(min, max)` each), one box per leaf where it pays: returns the
    /// order of the boxes (the leaf at `first` holds `order[first..first + count]`) and the
    /// nodes, laid out like the triangle trees.
    pub(crate) fn over_boxes(boxes: &[([f32; 3], [f32; 3])]) -> (Vec<u32>, Vec<Node>) {
        let boxes: Vec<Aabb> = boxes.iter().map(|&(min, max)| Aabb { min, max }).collect();
        build_tree(&boxes, 1)
    }

    /// The nearest hit of the ray `origin + t * dir` with `0 < t < t_max` (`dir` need not be
    /// unit length; `t` is in units of `dir`), or `None`.
    pub fn closest_hit(&self, origin: [f32; 3], dir: [f32; 3], t_max: f32) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = dir.map(|d| 1.0 / d);
        let mut best = t_max;
        let mut found = None;
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i as usize];
            if !hits_box(n, origin, inv, best) {
                continue;
            }
            if n.count == 0 {
                stack.push(n.first);
                stack.push(i + 1);
                continue;
            }
            for k in n.first..n.first + n.count {
                if let Some(t) = hit_triangle(&self.tris[k as usize], origin, dir)
                    && t < best
                {
                    best = t;
                    found = Some(Hit { t, tri: k });
                }
            }
        }
        found
    }

    /// The nodes as the shader reads them (little-endian, 32 bytes each).
    pub fn node_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.nodes.len() * 32);
        for n in &self.nodes {
            n.min.iter().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(n.first.to_le_bytes());
            n.max.iter().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(n.count.to_le_bytes());
        }
        out
    }

    /// The triangles as the shader reads them (five 16-byte slots, 80 bytes each; the material
    /// index rides in the `w` of the first, the packed normals in the free words of the last two).
    pub fn tri_bytes(&self) -> Vec<u8> {
        self.tri_bytes_tagged(&[])
    }

    /// Like [`Self::tri_bytes`], with a per-triangle number (missing = 0) in the `w` of the
    /// second `vec4`, as a float: the shader's emissive-list position of the triangle.
    pub fn tri_bytes_tagged(&self, tags: &[u32]) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.tris.len() * 80);
        for (i, t) in self.tris.iter().enumerate() {
            t.v0.iter().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend((t.material as f32).to_le_bytes());
            t.e1.iter().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend((tags.get(i).copied().unwrap_or(0) as f32).to_le_bytes());
            // `e2` and the packed normal of the third corner share a 16-byte slot.
            t.e2.iter().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(t.normals[2].to_le_bytes());
            // `vec4(u0, v0, u1, v1)`, `vec4(u2, v2, normal 0, normal 1)`.
            t.uv.iter()
                .flatten()
                .for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(t.normals[0].to_le_bytes());
            out.extend(t.normals[1].to_le_bytes());
        }
        out
    }

    /// The identifier of each triangle, in tree order, as the shader reads it (at least one
    /// word: a storage binding may not be empty).
    pub fn id_bytes(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self.tris.iter().flat_map(|t| t.id.to_le_bytes()).collect();
        if out.is_empty() {
            out.extend(0u32.to_le_bytes());
        }
        out
    }
}

/// The order of the primitives of `boxes` and the tree over them (leaves of up to `leaf`).
fn build_tree(boxes: &[Aabb], leaf: usize) -> (Vec<u32>, Vec<Node>) {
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

pub(crate) fn hits_box(n: &Node, o: [f32; 3], inv: [f32; 3], t_max: f32) -> bool {
    let (mut t0, mut t1) = (0.0f32, t_max);
    for k in 0..3 {
        let a = (n.min[k] - o[k]) * inv[k];
        let b = (n.max[k] - o[k]) * inv[k];
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    t0 <= t1
}

/// Möller–Trumbore, both sides; the distance in units of `d`.
pub(crate) fn hit_triangle(t: &Tri, o: [f32; 3], d: [f32; 3]) -> Option<f32> {
    let v = |a: [f32; 3]| glam::Vec3::from(a);
    let (e1, e2, d) = (v(t.e1), v(t.e2), v(d));
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = (v(o) - v(t.v0)) / det;
    let u = s.dot(p);
    let q = s.cross(e1);
    let w = d.dot(q);
    let dist = e2.dot(q);
    (u >= 0.0 && w >= 0.0 && u + w <= 1.0 && dist > 1e-6).then_some(dist)
}
