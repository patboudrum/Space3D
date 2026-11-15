// Analytic lamps (sun, point, area): the direct light at a point, one shadow ray at most per
// sun and per lamp, a single one for all of them when there are many. Joined with
// `pathtrace.wgsl` (names, bindings and `Params` live there) and `pathtrace_env.wgsl`
// (`cos_less`).

// Most point and area lamps that are all shadow-tested at every point (suns always are): with
// more, one is picked by importance and the others cost nothing.
const LAMPS_ALL = 4u;

// Light of `light` at `x` through one shadow ray, for the BRDF `s` (or the fog): zero when the
// lamp is behind the surface, inside or hidden.
fn lamp(light: Light, s: Surface, x: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let kind = light.place.w;
    var l: vec3<f32>;
    var e: vec3<f32>;      // what multiplies BRDF * cosine
    var reach = 1e30;
    if kind < 0.5 {
        // Sun: a cone of the given apparent diameter; its irradiance is PI * radiance.
        let cos_max = cos(radians(light.radiance.w) * 0.5);
        let cz = 1.0 - rnd() * (1.0 - cos_max);
        let sz = sqrt(max(1.0 - cz * cz, 0.0));
        let phi = 2.0 * PI * rnd();
        l = frame(normalize(light.place.xyz)) * vec3<f32>(sz * cos(phi), sz * sin(phi), cz);
        e = PI * light.radiance.rgb;
    } else if kind < 1.5 {
        // Point light: a ball; its surface radiance is radiance / r^2.
        let to = light.place.xyz - x;
        let dist = length(to);
        let r = max(light.radiance.w, 0.01);
        if dist <= r {
            return vec3<f32>(0.0);
        }
        let cos_max = sqrt(max(1.0 - (r * r) / (dist * dist), 0.0));
        let cz = 1.0 - rnd() * (1.0 - cos_max);
        let sz = sqrt(max(1.0 - cz * cz, 0.0));
        let phi = 2.0 * PI * rnd();
        l = frame(to / dist) * vec3<f32>(sz * cos(phi), sz * sin(phi), cz);
        e = light.radiance.rgb / (r * r) * (2.0 * PI * (1.0 - cos_max));
        reach = (dist - r) * 0.999;
    } else {
        // Area light: one-sided rectangle, a point chosen uniformly on it.
        let shine = light.shine.xyz;
        let wx = light.width.xyz;
        let wy = cross(-shine, wx);
        let pos = light.place.xyz
            + wx * (rnd() - 0.5) * light.radiance.w
            + wy * (rnd() - 0.5) * light.shine.w;
        let to = pos - x;
        let dist = length(to);
        l = to / max(dist, 1e-6);
        let cos_e = dot(shine, -l);
        if cos_e <= 0.0 {
            return vec3<f32>(0.0);
        }
        e = PI * light.radiance.rgb * cos_e / max(dist * dist, 1e-6);
        reach = dist * 0.999;
    }
    if cos_term(n, l) <= 0.0 {
        return vec3<f32>(0.0);
    }
    let seen = visibility(x, n, l, reach);
    if seen <= 0.0 {
        return vec3<f32>(0.0);
    }
    return scatter(s, n, v, l) * e * (seen * air_transmit(x, l, reach));
}

// How much a point or area lamp is worth at `x` (normal `n`; zero in the fog: no bound on the
// receiver's side): what it can deliver at most, so a lamp that cannot light `x` (behind the
// surface, behind its own back, inside its ball) weighs 0 and the others never less than they
// deserve. The bounds are the ones of `node_importance`: the cosine of the angle to the lamp
// less the angle its bounding ball spans, which no point of the lamp beats.
fn lamp_importance(light: Light, x: vec3<f32>, n: vec3<f32>) -> f32 {
    let to = light.place.xyz - x;
    let d2 = dot(to, to);
    let power = max(light.radiance.r, 0.0) + max(light.radiance.g, 0.0) + max(light.radiance.b, 0.0);
    var r2 = max(light.radiance.w, 0.01);
    let ball = light.place.w < 1.5;
    if ball {
        r2 = r2 * r2;
    } else {
        r2 = 0.25 * (light.radiance.w * light.radiance.w + light.shine.w * light.shine.w);
    }
    var bound = 1.0;
    var cos_u = 0.0;
    if d2 > r2 {
        let w = to * inverseSqrt(d2);
        cos_u = sqrt(max(1.0 - r2 / d2, 0.0));
        let sin_u = sqrt(r2 / d2);
        if dot(n, n) > 0.0 {
            bound = max(cos_less(clamp(dot(n, w), -1.0, 1.0), cos_u, sin_u), 0.0);
        }
        if !ball {
            bound = bound * max(cos_less(clamp(dot(light.shine.xyz, -w), -1.0, 1.0), cos_u, sin_u), 0.0);
        }
    } else if ball {
        return 0.0; // `lamp` skips a point inside the ball
    }
    if ball {
        // Its solid angle times radiance / r^2, as in `lamp`.
        return power / r2 * (2.0 * PI * (1.0 - cos_u)) * bound;
    }
    return PI * power * bound / max(d2, r2);
}

// Lamp `k` of the lamp tree: its record is stored over the 64 bytes of an `LNode`, after the
// tree's `2m - 1` nodes (`lamp_tree`), which themselves follow the emissive tree.
fn lamp_record(at: u32) -> Light {
    let r = emitters[at];
    return Light(
        vec4<f32>(r.lo, r.flux),
        vec4<f32>(r.hi, bitcast<f32>(r.parent)),
        vec4<f32>(bitcast<f32>(r.a), bitcast<f32>(r.b), r.area, r.cos_o),
        vec4<f32>(r.axis, bitcast<f32>(r.pad)),
    );
}

// Nodes of the lamp tree held at once while the cut is built (`lamp_tree`).
const LAMP_CUT = 96u;

// A node counts as accurate (not worth opening) when its box spans less than this much of the
// squared distance to it: its importance then ranks it about as well as its lamps would.
const LAMP_TIGHT = 0.01;

var<private> lamp_stack: array<u32, 96>;

// What node `id` of the lamp tree (`m` lamps, nodes from `base`) is worth at `x`: a leaf is
// weighed as the flat array weighs its lamp (`lamp_importance`: one-sided, exact), a node by
// its box (`node_importance`: its cone is two-sided, a lamp's back counts).
fn lamp_weight(base: u32, m: u32, id: u32, x: vec3<f32>, n: vec3<f32>) -> f32 {
    if id >= m - 1u {
        return lamp_importance(lamp_record(base + m + id), x, n);
    }
    return node_importance(emitters[base + id], x, n);
}

// The light of the point and area lamps that did not fit the flat array. The lamp tree (built
// like the emissive one, `lighttree`) is first cut at `x`: nodes that are zero (no lamp of
// theirs can light `x`) are dropped, those seen under a large angle are opened, down to leaves
// or to `LAMP_CUT` nodes; opening costs no ray, an importance is only arithmetic. One node of
// the cut is drawn by importance (weighted reservoir), then the tree is walked down from it,
// a child at each step by its `node_importance`, and the lamp it ends at is shaded with one
// shadow ray, divided by the probability of the whole path. The cut depends on `x` only, so
// that probability is well defined: it is what spares the choice at the top of the tree,
// where boxes hold `x` and tell nothing. Lamps are invisible to rays: no MIS, the choice is all.
fn lamp_tree(s: Surface, x: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let m = p.extra.w;
    if m == 0u {
        return vec3<f32>(0.0);
    }
    let c = p.extra.x;
    let base = select(0u, 2u * c - 1u, c > 0u);
    let inner = m - 1u;
    var top = 1u;
    lamp_stack[0] = 0u;
    var cut = 0u;
    var sum = 0.0;
    var chosen = 0u;
    var chosen_weight = 0.0;
    while top > 0u {
        top = top - 1u;
        let id = lamp_stack[top];
        let nd = emitters[base + id];
        let w = lamp_weight(base, m, id, x, n);
        if !(w > 0.0) {
            continue;
        }
        let half = 0.5 * (nd.hi - nd.lo);
        let to = 0.5 * (nd.lo + nd.hi) - x;
        let wide = dot(half, half) > LAMP_TIGHT * dot(to, to);
        if id < inner && wide && top + cut + 2u <= LAMP_CUT {
            lamp_stack[top] = nd.a;
            lamp_stack[top + 1u] = nd.b;
            top = top + 2u;
            continue;
        }
        cut = cut + 1u;
        sum = sum + w;
        if rnd() * sum < w {
            chosen = id;
            chosen_weight = w;
        }
    }
    if !(chosen_weight > 0.0) {
        return vec3<f32>(0.0);
    }
    var node = chosen;
    var pick = chosen_weight / sum;
    while node < inner {
        let here = emitters[base + node];
        let ia = lamp_weight(base, m, here.a, x, n);
        let ib = lamp_weight(base, m, here.b, x, n);
        let both = ia + ib;
        if !(both > 0.0) {
            return vec3<f32>(0.0);
        }
        if rnd() * both < ia {
            node = here.a;
            pick = pick * ia / both;
        } else {
            node = here.b;
            pick = pick * ib / both;
        }
    }
    // The leaf of lamp k is node m - 1 + k, its record node 2m - 1 + k.
    return lamp(lamp_record(base + m + node), s, x, n, v) / pick;
}

// Direct light from every light at `x`. With more than 64 lights the flat array holds only the
// suns and the lamps are in the tree (`lamp_tree`). Suns are always sampled; up to `LAMPS_ALL` point and
// area lamps too (one shadow ray each); with more, one of them is drawn with a probability
// proportional to its `lamp_importance` (a single pass, weighted reservoir) and its light is
// divided by that probability: one shadow ray in all, however many lamps there are.
fn direct(s: Surface, x: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    let count = p.limits.y;
    var lamps = 0u;
    for (var i = 0u; i < count; i = i + 1u) {
        lamps = lamps + select(0u, 1u, lights[i].place.w >= 0.5);
    }
    let every = lamps <= LAMPS_ALL;
    var total = vec3<f32>(0.0);
    var sum = 0.0;
    var chosen = 0u;
    var chosen_weight = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let light = lights[i];
        if every || light.place.w < 0.5 {
            total = total + lamp(light, s, x, n, v);
            continue;
        }
        let w = lamp_importance(light, x, n);
        if w > 0.0 {
            sum = sum + w;
            if rnd() * sum < w {
                chosen = i;
                chosen_weight = w;
            }
        }
    }
    if chosen_weight > 0.0 {
        total = total + lamp(lights[chosen], s, x, n, v) * (sum / chosen_weight);
    }
    return total + lamp_tree(s, x, n, v);
}
