// Light that is not an analytic lamp: the world's nebula and glowing triangles, sampled
// explicitly and weighed against the surface's own sampling (multiple importance sampling,
// power heuristic). Joined with `noise.wgsl` and `pathtrace.wgsl` into one module: names,
// bindings and `Params` live in the latter.
//
// `nebula` mirrors `crates/space3d-spacekit/src/sky.rs` (and `sky.wgsl`): keep them in step.

// A node of the light tree (`lighttree.rs`): the `count - 1` inner nodes first (root = 0), then
// one leaf per glowing triangle. An inner node's `a` / `b` are its children; a leaf's are its
// instance and its triangle (global index), `area` its world area. The emission is two-sided:
// `axis` is a line, and `cos_o` the cosine of the half-angle of the cone (both ways) that holds
// the normals below.
struct LNode {
    lo: vec3<f32>,
    flux: f32,
    hi: vec3<f32>,
    parent: u32,
    a: u32,
    b: u32,
    area: f32,
    cos_o: f32,
    axis: vec3<f32>,
    pad: u32,
}

// cos(max(theta - phi, 0)) from cos(theta) and the cosine and sine of phi (in 0..pi).
fn cos_less(cos_t: f32, cos_p: f32, sin_p: f32) -> f32 {
    if cos_t >= cos_p {
        return 1.0;
    }
    return cos_t * cos_p + sqrt(max(1.0 - cos_t * cos_t, 0.0)) * sin_p;
}

fn nebula(dir: vec3<f32>) -> vec3<f32> {
    let pt = dir * p.env1.y + p.env0.xyz;
    let warp = vec3<f32>(
        fbm(pt + vec3<f32>(31.7, 0.0, 0.0)),
        fbm(pt + vec3<f32>(0.0, 17.1, 0.0)),
        fbm(pt + vec3<f32>(0.0, 0.0, 43.3)),
    );
    let q = pt + (warp - 0.5) * 1.5;
    let density = fbm(q);
    let cloud = smoothstep(0.38, 0.78, density);
    let core = smoothstep(0.62, 0.9, density);
    let t = fbm(q * 0.5 + 9.0);
    var colour = mix(p.pal0.rgb, p.pal1.rgb, t * 2.0);
    if t >= 0.5 {
        colour = mix(p.pal1.rgb, p.pal2.rgb, (t - 0.5) * 2.0);
    }
    return colour * (p.env1.x * (cloud * 0.6 + p.env1.z * core));
}

// One layer of stars, laid out exactly like `star_layer` in `sky.wgsl` (same cells, hash and
// look), but the size of a pixel comes from the camera instead of screen derivatives: the
// viewport's `|dpdx| + |dpdy|` is twice the angle one pixel spans, times `scale`. The shader
// averages the jittered samples of a pixel, so the glow is anti-aliased by the accumulation.
fn star_layer(dir: vec3<f32>, scale: f32, salt: i32, size: f32) -> vec3<f32> {
    let pt = dir * scale;
    let cell = vec3<i32>(floor(pt));
    let key = cell + vec3<i32>(p.env0.xyz * 1000.0) + vec3<i32>(salt * 7919, salt * 104729, salt * 1299709);
    if unit(hash3(key)) > p.pal0.w * 0.5 {
        return vec3<f32>(0.0);
    }
    let q = vec3<f32>(cell) + 0.15 + 0.7 * vec3<f32>(
        unit(hash3(key + vec3<i32>(11, 0, 0))),
        unit(hash3(key + vec3<i32>(0, 13, 0))),
        unit(hash3(key + vec3<i32>(0, 0, 17))),
    );
    let star = normalize(q) * scale;
    let inside = fract(star);
    if any(vec3<i32>(floor(star)) != cell) || any(inside < vec3<f32>(0.12)) || any(inside > vec3<f32>(0.88)) {
        return vec3<f32>(0.0);
    }
    let pixel = 4.0 * scale * p.up.w / f32(p.image.y);
    let radius = max(pixel * size, 1e-5);
    let d = length(star - pt) / radius;
    let power = unit(hash3(key + vec3<i32>(3, 5, 9)));
    let brightness = (0.15 + 4.0 * power * power * power) * p.pal1.w;
    let tint = mix(vec3<f32>(1.0, 0.75, 0.55), vec3<f32>(0.65, 0.8, 1.0), unit(hash3(key + vec3<i32>(21, 4, 2))));
    return tint * brightness * exp(-d * d);
}

// The stars along `dir` (both layers). They are never sampled as light: they are too faint
// and too small to matter, and sampling them would be all noise. `radiance` adds them where
// the camera sees the sky directly or in a sharp reflection.
fn star_field(dir: vec3<f32>) -> vec3<f32> {
    if p.pal0.w > 0.0 && p.pal1.w > 0.0 {
        return star_layer(dir, 70.0, 0, 0.9) + star_layer(dir, 24.0, 1, 1.3);
    }
    return vec3<f32>(0.0);
}

// Radiance of the sky along `dir`, without the stars: the nebula as it looks, scaled by the
// world's light intensity when it is what lights the scene.
fn env_radiance(dir: vec3<f32>, lighting: bool) -> vec3<f32> {
    var c = p.sky.rgb;
    if p.env1.x > 0.0 {
        c += nebula(dir) * select(1.0, p.env0.w, lighting);
    }
    return c;
}

// ---- Surface sampling probabilities -----------------------------------------------------

// Chances that a path leaves a surface through its base specular lobe (x) or its clear coat
// (y); otherwise it takes the diffuse lobe (with the multiple-scattering one).
fn lobe_prob(s: Surface) -> vec2<f32> {
    let ls = luma(s.spec_albedo);
    let ld = luma(s.diffuse);
    // The multiple-scattering lobe is sampled like the diffuse one, but never forces a share
    // of paths away from a near-mirror (where it is almost nothing).
    let lm = luma(s.ms_albedo);
    let lc = s.c_albedo;
    let total = ls + ld + lm + lc;
    if total <= 1e-6 {
        return vec2<f32>(0.0);
    }
    if lc <= 0.0 {
        var p_spec = ls / total;
        if ls > 0.0 && ld > 0.0 {
            p_spec = clamp(p_spec, 0.1, 0.9);
        }
        return vec2<f32>(p_spec, 0.0);
    }
    // With a coat, every lobe that really exists keeps at least a tenth of the paths.
    var q = vec3<f32>(ls, lc, ld + lm) / total;
    q = select(q, max(q, vec3<f32>(0.1)), vec3<bool>(ls > 0.0, lc > 0.0, ld > 0.0));
    return (q / (q.x + q.y + q.z)).xy;
}

// Density (per steradian) with which `bounce` picks the direction `l`.
fn bsdf_pdf(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> f32 {
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 1e-3);
    let h = normalize(l + v);
    let ndh = max(dot(n, h), 0.0);
    let picks = lobe_prob(s);
    // Visible normals: D * G1(v) / (4 n.v) for the reflected direction.
    let spec = d_ggx(ndh, s.alpha) / (4.0 * ndv * (1.0 + lambda_smith(ndv, s.alpha)));
    var pdf = (1.0 - picks.x - picks.y) * ndl / PI + picks.x * spec;
    if picks.y > 0.0 {
        pdf = pdf + picks.y * d_ggx(ndh, s.c_alpha) / (4.0 * ndv * (1.0 + lambda_smith(ndv, s.c_alpha)));
    }
    return pdf;
}

// ---- The sky as a light -----------------------------------------------------------------

// First index in cdf[base .. base + count) whose value exceeds r.
fn search_env(base: u32, count: u32, r: f32) -> u32 {
    var lo = 0u;
    var hi = count - 1u;
    while lo < hi {
        let mid = (lo + hi) / 2u;
        if env_cdf[base + mid] > r {
            hi = mid;
        } else {
            lo = mid + 1u;
        }
    }
    return lo;
}

// Equal-area cells: u = azimuth, v = height, y = 1 - 2v (the CPU table, `env.rs`).
fn env_pdf(d: vec3<f32>) -> f32 {
    let w = p.extra.y;
    let h = p.extra.z;
    let v = clamp((1.0 - d.y) * 0.5, 0.0, 0.99999);
    var u = atan2(d.z, d.x) / (2.0 * PI);
    u = u - floor(u);
    let j = min(u32(v * f32(h)), h - 1u);
    let i = min(u32(u * f32(w)), w - 1u);
    let at = h + j * w + i;
    let row = env_cdf[j] - select(0.0, env_cdf[max(j, 1u) - 1u], j > 0u);
    let col = env_cdf[at] - select(0.0, env_cdf[max(at, 1u) - 1u], i > 0u);
    return row * col * f32(w * h) / (4.0 * PI);
}

// One shadow ray towards a direction drawn from the sky's distribution.
fn direct_env(s: Surface, x: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    if p.extra.y == 0u {
        return vec3<f32>(0.0);
    }
    let w = p.extra.y;
    let h = p.extra.z;
    let j = search_env(0u, h, rnd());
    let i = search_env(h + j * w, w, rnd());
    let u = (f32(i) + rnd()) / f32(w);
    let y = 1.0 - 2.0 * (f32(j) + rnd()) / f32(h);
    let sy = sqrt(max(1.0 - y * y, 0.0));
    let l = vec3<f32>(sy * cos(2.0 * PI * u), y, sy * sin(2.0 * PI * u));
    if cos_term(n, l) <= 0.0 {
        return vec3<f32>(0.0);
    }
    let pl = env_pdf(l);
    if pl <= 0.0 {
        return vec3<f32>(0.0);
    }
    let seen = visibility(x, n, l, 1e30);
    if seen <= 0.0 {
        return vec3<f32>(0.0);
    }
    let pb = sample_pdf(s, n, v, l);
    // (f * cos * L / pl) * pl^2 / (pl^2 + pb^2)
    return scatter(s, n, v, l) * env_radiance(l, true) * seen * (pl / (pl * pl + pb * pb));
}

// ---- Glowing triangles as lights --------------------------------------------------------

// How much a node of the light tree is worth at `x`: its flux over the squared distance to its
// box (at least the box's own radius), times bounds on the cosines at the source (its
// orientation cone) and at the receiver, whose normal is `n` (zero in the fog: no bound). It
// only has to be the same for the sampling and for the probability a bounce that finds a
// triangle is given.
fn node_importance(nd: LNode, x: vec3<f32>, n: vec3<f32>) -> f32 {
    let to = 0.5 * (nd.lo + nd.hi) - x;
    let half = 0.5 * (nd.hi - nd.lo);
    let r2 = dot(half, half);
    let d2 = dot(to, to);
    var bound = 1.0;
    if d2 > r2 {
        // The angle to a direction, less the angle the box spans (and the cone's), bounds
        // every line from `x` to the box.
        let w = to * inverseSqrt(d2);
        let cos_u = sqrt(max(1.0 - r2 / d2, 0.0));
        let sin_u = sqrt(r2 / d2);
        if dot(n, n) > 0.0 {
            bound = max(cos_less(clamp(dot(n, w), -1.0, 1.0), cos_u, sin_u), 0.0);
        }
        let sin_o = sqrt(max(1.0 - nd.cos_o * nd.cos_o, 0.0));
        let cos_p = nd.cos_o * cos_u - sin_o * sin_u;
        let sin_p = sin_o * cos_u + nd.cos_o * sin_u;
        bound = bound * max(cos_less(min(abs(dot(nd.axis, w)), 1.0), cos_p, sin_p), 0.0);
    }
    return nd.flux * bound / max(d2, r2);
}

// Probability that the descent from the root at `x` ends at the glowing triangle `entry`
// (0-based): the product, up the leaf's ancestors, of its share of its parent's importance.
fn tree_pick(entry: u32, x: vec3<f32>, n: vec3<f32>) -> f32 {
    var node = p.extra.x - 1u + entry;
    var pick = 1.0;
    loop {
        let here = emitters[node];
        if here.parent == NO_PARENT {
            return pick;
        }
        let up = emitters[here.parent];
        let sibling = select(up.a, up.b, up.a == node);
        let mine = node_importance(here, x, n);
        let total = mine + node_importance(emitters[sibling], x, n);
        if !(total > 0.0) {
            return 0.0;
        }
        pick = pick * mine / total;
        node = here.parent;
    }
    return pick;
}

// One shadow ray towards a point of a glowing triangle: the tree is walked from the root, a
// child chosen at each step by its importance at `x`, then a point by area.
fn direct_emissive(s: Surface, x: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let count = p.extra.x;
    if count == 0u {
        return vec3<f32>(0.0);
    }
    let inner = count - 1u;
    var node = 0u;
    var pick = 1.0;
    while node < inner {
        let here = emitters[node];
        let ia = node_importance(emitters[here.a], x, n);
        let ib = node_importance(emitters[here.b], x, n);
        let sum = ia + ib;
        if !(sum > 0.0) {
            return vec3<f32>(0.0);
        }
        if rnd() * sum < ia {
            node = here.a;
            pick = pick * ia / sum;
        } else {
            node = here.b;
            pick = pick * ib / sum;
        }
    }
    let e = emitters[node];
    let t = world_tri(e.a, e.b);
    let su = sqrt(rnd());
    let b2 = su * rnd();
    let b1 = su - b2;
    let pos = t.v0.xyz + t.e1.xyz * b1 + t.e2 * b2;
    let to = pos - x;
    let dist = length(to);
    let l = to / max(dist, 1e-6);
    let nl = normalize(cross(t.e1.xyz, t.e2));
    let cos_l = abs(dot(nl, l));
    if cos_l < 1e-4 || cos_term(n, l) <= 0.0 {
        return vec3<f32>(0.0);
    }
    let seen = visibility(x, n, l, dist * 0.999);
    if seen <= 0.0 {
        return vec3<f32>(0.0);
    }
    let pl = pick * dist * dist / (e.area * cos_l);
    let pb = sample_pdf(s, n, v, l);
    let le = emitted_at(materials[u32(t.v0.w)], t, b1, b2);
    return scatter(s, n, v, l) * le * seen * (pl / (pl * pl + pb * pb));
}
