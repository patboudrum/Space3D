// Two-level hierarchy: the top-level tree (node 0 on) finds instances, each instance's
// bottom-level tree is walked in the instance's own space. Shares `Node`, `Tri`, `Hit`,
// `hit_box`, `hit_tri` and `safe_dir` with `pathtrace.wgsl`; layouts are made by `instances.rs`.

struct Instance {
    a0: vec4<f32>,    // rows of the world-to-instance matrix (3 x 4)
    a1: vec4<f32>,
    a2: vec4<f32>,
    b0: vec4<f32>,    // rows of the instance-to-world matrix (3 x 4)
    b1: vec4<f32>,
    b2: vec4<f32>,
    info: vec4<u32>,  // x = root node of its tree, y = 1 + its first emitter (0 = none), z = 1 if it is the world, w = identifier
}

// Identifier of each triangle of the world instance, by global triangle index (binding 11).
@group(0) @binding(11) var<storage, read> tri_ids: array<u32>;

// The identifier of the object a hit triangle belongs to: the instance's, or for the world
// instance (the objects used once, merged into one tree) the triangle's own.
fn hit_id(instance: u32, k: u32) -> u32 {
    let inst = instances[instance];
    return select(inst.info.w, tri_ids[k], inst.info.z != 0u);
}

fn xf_pt(r0: vec4<f32>, r1: vec4<f32>, r2: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(r0.xyz, v) + r0.w, dot(r1.xyz, v) + r1.w, dot(r2.xyz, v) + r2.w);
}

fn xf_dir(r0: vec4<f32>, r1: vec4<f32>, r2: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(r0.xyz, v), dot(r1.xyz, v), dot(r2.xyz, v));
}

// The triangle `k` as the world sees it: moved by the instance, its `e1.w` replaced by its
// 1-based position in the emitter list (0 = not listed). The world instance is not moved.
fn world_tri(instance: u32, k: u32) -> Tri {
    var t = tris[k];
    let inst = instances[instance];
    let rank = u32(t.e1.w);
    var tag = 0u;
    if rank > 0u && inst.info.y > 0u {
        tag = inst.info.y - 1u + rank;
    }
    if inst.info.z == 0u {
        t.v0 = vec4<f32>(xf_pt(inst.b0, inst.b1, inst.b2, t.v0.xyz), t.v0.w);
        t.e1 = vec4<f32>(xf_dir(inst.b0, inst.b1, inst.b2, t.e1.xyz), 0.0);
        t.e2 = xf_dir(inst.b0, inst.b1, inst.b2, t.e2);
    }
    t.e1.w = f32(tag);
    return t;
}

// Corner `k` (0 = v0, 1 = v1, 2 = v2) of the triangle's smooth normal, in the world. The corner
// normals live in the instance's space, and a normal follows the inverse transpose of the
// instance's matrix, whose rows are the rows of the world-to-instance matrix `a`. The sign is
// the winding's: a mirror flips it.
fn corner_normal(instance: u32, t: Tri, k: u32) -> vec3<f32> {
    var n = oct_decode(select(select(t.n2, t.n1, k == 1u), t.n0, k == 0u));
    let inst = instances[instance];
    if inst.info.z == 0u {
        n = inst.a0.xyz * n.x + inst.a1.xyz * n.y + inst.a2.xyz * n.z;
    }
    return n;
}

// The smooth normal of triangle `t` of `instance` at the point with weights `b` (of e1, e2), in
// the world; zero for a flat triangle.
fn smooth_normal(instance: u32, t: Tri, b: vec2<f32>) -> vec3<f32> {
    if (t.n0 | t.n1 | t.n2) == 0u {
        return vec3<f32>(0.0);
    }
    let n = corner_normal(instance, t, 0u) * (1.0 - b.x - b.y) + corner_normal(instance, t, 1u) * b.x
        + corner_normal(instance, t, 2u) * b.y;
    let len = length(n);
    return select(vec3<f32>(0.0), n / len, len > 1e-6);
}

// How far the point with weights `b` of a smooth triangle is raised so that it sits on the
// surface the corner normals stand for, not on the flat facet. Each corner carries a tangent
// plane; where the point is below it, it is pushed out along the corner's normal to reach it,
// and the three pushes are blended by the weights. It starts the shadow rays: a coarse mesh
// does not shadow itself past its own facets (the shadow terminator would show them), yet
// anything else still does. `side` is the sign that turns the corner normals to the side the
// ray came from; zero for a flat triangle.
fn shadow_lift(instance: u32, t: Tri, b: vec2<f32>, side: f32) -> vec3<f32> {
    if (t.n0 | t.n1 | t.n2) == 0u {
        return vec3<f32>(0.0);
    }
    let p = t.v0.xyz + t.e1.xyz * b.x + t.e2 * b.y;
    var up = vec3<f32>(0.0);
    for (var k = 0u; k < 3u; k = k + 1u) {
        let corner = t.v0.xyz + select(select(t.e2, t.e1.xyz, k == 1u), vec3<f32>(0.0), k == 0u);
        let w = select(select(b.y, b.x, k == 1u), 1.0 - b.x - b.y, k == 0u);
        let n = normalize(corner_normal(instance, t, k)) * side;
        up = up - w * min(dot(p - corner, n), 0.0) * n;
    }
    return up;
}

struct TreeHit {
    t: f32,
    tri: u32, // 0xffffffff for none
}

// Nearest triangle of the bottom-level tree at `root`, the ray in the tree's space (`t` stays
// in the units of `d`, so it is the same distance in the world).
fn trace_tree(root: u32, o: vec3<f32>, d: vec3<f32>, t_max: f32, any_hit: bool) -> TreeHit {
    var best = TreeHit(t_max, 0xffffffffu);
    let inv = 1.0 / safe_dir(d);
    var stack: array<u32, MAX_STACK>;
    var top = 1u;
    stack[0] = root;
    while top > 0u {
        top = top - 1u;
        let i = stack[top];
        let n = nodes[i];
        if !hit_box(n, o, inv, best.t) {
            continue;
        }
        if n.count == 0u {
            // Visit the nearer child first.
            let l = nodes[i + 1u];
            let r = nodes[n.first];
            let cl = 0.5 * (l.lo + l.hi) - o;
            let cr = 0.5 * (r.lo + r.hi) - o;
            if dot(cl, cl) < dot(cr, cr) {
                stack[top] = n.first;
                stack[top + 1u] = i + 1u;
            } else {
                stack[top] = i + 1u;
                stack[top + 1u] = n.first;
            }
            top = min(top + 2u, MAX_STACK - 1u);
            continue;
        }
        for (var k = n.first; k < n.first + n.count; k = k + 1u) {
            let t = hit_tri(tris[k], o, d);
            if t > 1e-6 && t < best.t {
                best = TreeHit(t, k);
                if any_hit {
                    return best;
                }
            }
        }
    }
    return best;
}

// Nearest triangle hit (any_hit = true: the first one found, for shadow rays).
fn trace_tris(o: vec3<f32>, d: vec3<f32>, t_max: f32, any_hit: bool) -> Hit {
    var best = Hit(t_max, 0xffffffffu, NO_BODY, 0u, 0u);
    if p.limits.z == 0u {
        return best;
    }
    let inv = 1.0 / safe_dir(d);
    var stack: array<u32, MAX_STACK>;
    var top = 1u;
    stack[0] = 0u;
    while top > 0u {
        top = top - 1u;
        let i = stack[top];
        let n = nodes[i];
        if !hit_box(n, o, inv, best.t) {
            continue;
        }
        if n.count == 0u {
            let l = nodes[i + 1u];
            let r = nodes[n.first];
            let cl = 0.5 * (l.lo + l.hi) - o;
            let cr = 0.5 * (r.lo + r.hi) - o;
            if dot(cl, cl) < dot(cr, cr) {
                stack[top] = n.first;
                stack[top + 1u] = i + 1u;
            } else {
                stack[top] = i + 1u;
                stack[top + 1u] = n.first;
            }
            top = min(top + 2u, MAX_STACK - 1u);
            continue;
        }
        for (var k = n.first; k < n.first + n.count; k = k + 1u) {
            let inst = instances[k];
            var h: TreeHit;
            if inst.info.z == 1u {
                h = trace_tree(inst.info.x, o, d, best.t, any_hit);
            } else {
                h = trace_tree(
                    inst.info.x,
                    xf_pt(inst.a0, inst.a1, inst.a2, o),
                    xf_dir(inst.a0, inst.a1, inst.a2, d),
                    best.t,
                    any_hit,
                );
            }
            if h.tri != 0xffffffffu {
                best = Hit(h.t, h.tri, NO_BODY, 0u, k);
                if any_hit {
                    return best;
                }
            }
        }
    }
    return best;
}
