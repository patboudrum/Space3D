// Glowing planets as lights: the settlements of a terrestrial planet (`city_glow`) shine on its
// night side, and what is near enough is lit by them. The bounces find them by chance, so each
// vertex also draws one point of the planet's visible cap and sends a shadow ray to it, the two
// ways weighed against each other (power heuristic) like the stars and the glowing triangles.
//
// The cap is drawn in the planet's unit space (where an ellipsoid is the unit sphere): from a
// point `x` at distance `|x_u| > 1` of the centre, the unit-space points `u` with `u . x_u > 1`
// are the ones `x` sees, a cap of the unit sphere of area `2 pi (1 - 1 / |x_u|)`, drawn uniformly.
// A world area is that area stretched by `a b c |u / semi|` (the ellipsoid's own stretch).
// The settlements shine on the night side only, so the points are drawn where the visible cap
// is also not in daylight (`GlowCap`), and among several of them the one that would give the most
// light is kept (`direct_glow`).
// Joined with `pathtrace_bodies.wgsl` (`Body`, `city_glow`, `planet_surface`) and `pathtrace.wgsl`.

// What the brightest settlements give, summed over the channels (see `city_glow`: 2 x (1 + 0.72 + 0.38)).
const CITY_POWER: f32 = 4.2;
// A point this much outside the unit sphere or closer sees no cap worth sampling.
const GLOW_INSIDE: f32 = 1.001;
// `city_glow` is zero where the surface faces the light this much (cosine) or more.
const NIGHT_EDGE: f32 = 0.12;
// Points drawn in the cap for each shadow ray, one of them kept by the glow it would give.
const GLOW_CANDIDATES: u32 = 4u;

// Whether the body has settlements that shine: a terrestrial planet with city lights.
fn glows(b: Body) -> bool {
    return !is_star(b) && i32(b.planet0.x + 0.5) == 1 && b.planet2.z > 0.0;
}

// Where on the planet `x` sees settlements that may shine: the part of the unit sphere that is
// both in the visible cap and in the night cap, drawn ring by ring around the visible cap's axis
// (a ring = all the points at one angle from it; the angle is drawn uniformly in its cosine, so
// a ring is drawn in proportion to its length of unit-sphere area, then a point of the ring's
// part that is night, uniformly in angle). The density per unit-sphere area is therefore the
// product of two uniform ones, `1 / ((cos_hi - cos_lo) * 2 * arc(ring))`: exact, no rejection.
struct GlowCap {
    axis: vec3<f32>, // centre of the visible cap (unit)
    side: vec3<f32>, // unit, orthogonal to `axis`, in the plane of `axis` and the night cap's centre
    cos_lo: f32,     // the rings drawn: cosines of their angle to `axis` between `cos_lo` ...
    cos_hi: f32,     // ... and `cos_hi` (empty when `cos_hi <= cos_lo`)
    g: f32,          // night cap centre = `g axis + sg side`, a point of the night side when its
    sg: f32,         // angle to it has a cosine of at least `cb` (`cb <= -1`: no night cut)
    cb: f32,
    cos_vis: f32,    // cosine of the visible cap's radius (`cos_lo` before the night cut)
}

fn glow_cap_empty() -> GlowCap {
    return GlowCap(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), 1.0, -1.0, 0.0, 0.0, -2.0, 1.0);
}

// Half the angle of the ring at cosine `ct` that is night (`pi` for a whole ring, 0 for none):
// `cos(angle to the night centre) = ct g + sin(t) sg cos(phi) >= cb`.
fn ring_arc(cap: GlowCap, ct: f32) -> f32 {
    if cap.cb <= -1.0 {
        return PI;
    }
    let reach = sqrt(max(1.0 - ct * ct, 0.0)) * cap.sg;
    let need = cap.cb - ct * cap.g;
    if reach < 1e-6 {
        return select(0.0, PI, need <= 0.0);
    }
    return acos(clamp(need / reach, -1.0, 1.0));
}

// The part of the planet `b` that `x` sees and where the settlements may shine, a sound bound
// of the intersection of two caps of the unit sphere (the planet's unit space):
// - the visible one: `u . x_u > 1`, centred on `x_u`, cosine of its radius `1 / |x_u|`;
// - the night one: `city_glow` is zero where `n . l >= 0.12`. With `n` the normal of the
//   ellipsoid at `u` (`n ~ u / semi` in the body's axes) and `l` the light seen from the
//   planet's centre, off by at most `delta = asin(radius / distance)` anywhere on the planet,
//   the night side lies within `u . m < c` for `m = l_b / semi` (`l_b` the light in the body's
//   axes) and `c = (0.12 + delta) / (min(semi) |m|)`: a cap centred on `-m` of cosine `-c`.
// A bound that is too wide only costs noise; one that is too narrow would leave the bounces to
// find what it hides (they weigh it fully there, see `glow_pdf`), so the result stays unbiased.
fn glow_cap(b: Body, x: vec3<f32>) -> GlowCap {
    let xu = to_unit(b, x - b.centre.xyz);
    let xl = length(xu);
    if xl <= GLOW_INSIDE {
        return glow_cap_empty();
    }
    let a = xu / xl;
    var cap = GlowCap(a, frame(a)[0], 1.0 / xl, 1.0, 0.0, 0.0, -2.0, 1.0 / xl);
    let lr = main_light_ray(b.centre.xyz);
    if dot(lr.xyz, lr.xyz) < 0.5 || (lr.w > 0.0 && lr.w <= b.centre.w * 1.001) {
        return cap; // no light: night everywhere; or a light too close to bound
    }
    let m = to_unit(b, lr.xyz);
    let ml = length(m);
    let smin = min(b.semi.x, min(b.semi.y, b.semi.z));
    let c = (NIGHT_EDGE + select(0.0, asin(b.centre.w / lr.w), lr.w > 0.0)) / (smin * ml);
    if c >= 1.0 {
        return cap; // the night side reaches everywhere
    }
    let bv = -m / ml;
    cap.g = clamp(dot(a, bv), -1.0, 1.0);
    cap.sg = sqrt(max(1.0 - cap.g * cap.g, 0.0));
    if cap.sg > 1e-4 {
        cap.side = (bv - cap.g * a) / cap.sg;
    }
    cap.cb = -c;
    // The rings that touch the night cap: the angle to `axis` within `beta` of `gamma`.
    let alpha = acos(cap.cos_vis);
    let beta = acos(-c);
    let gamma = acos(cap.g);
    let t0 = max(gamma - beta - 1e-3, 0.0);
    let t1 = min(gamma + beta + 1e-3, alpha);
    if t1 <= t0 {
        return glow_cap_empty(); // the visible cap is all day
    }
    cap.cos_lo = cos(t1);
    cap.cos_hi = cos(t0);
    return cap;
}

// Density, per unit-sphere area, with which `cap` draws the point `u` (0 outside).
fn cap_density_unit(cap: GlowCap, u: vec3<f32>) -> f32 {
    let ct = dot(u, cap.axis);
    if ct < cap.cos_lo || ct > cap.cos_hi || cap.cos_hi <= cap.cos_lo {
        return 0.0;
    }
    let arc = ring_arc(cap, ct);
    if cap.cb > -1.0 {
        let st = sqrt(max(1.0 - ct * ct, 1e-12));
        let phi = acos(clamp(dot(u - ct * cap.axis, cap.side) / st, -1.0, 1.0));
        if phi > arc {
            return 0.0;
        }
    }
    return 1.0 / ((cap.cos_hi - cap.cos_lo) * 2.0 * max(arc, 1e-6));
}

// A point of `cap` drawn with the density above (xyz) and whether there is one (w = 1).
fn cap_point(cap: GlowCap) -> vec4<f32> {
    let ct = cap.cos_lo + rnd() * (cap.cos_hi - cap.cos_lo);
    let phi_rnd = 2.0 * rnd() - 1.0;
    let arc = ring_arc(cap, ct);
    if arc < 1e-6 || cap.cos_hi <= cap.cos_lo {
        return vec4<f32>(0.0);
    }
    let st = sqrt(max(1.0 - ct * ct, 0.0));
    let phi = phi_rnd * arc;
    let f = cross(cap.axis, cap.side);
    return vec4<f32>(ct * cap.axis + st * (cos(phi) * cap.side + sin(phi) * f), 1.0);
}

// How much the planet `b` is worth at `x` (normal `n`; zero in the fog): what it can deliver at
// most, so a planet that cannot light `x` weighs 0 and the others never less than they deserve.
// Its bounding ball bounds the cosine on the receiver's side, as `lamp_importance` does.
fn glow_importance(b: Body, x: vec3<f32>, n: vec3<f32>) -> f32 {
    if !glows(b) {
        return 0.0;
    }
    let cap = glow_cap(b, x);
    if cap.cos_hi <= cap.cos_lo {
        return 0.0; // nothing to see, or all of it in daylight
    }
    // The part of the visible cap that can shine (the middle ring's night share stands for the
    // rest): the remainder would waste the shadow ray.
    let share = (cap.cos_hi - cap.cos_lo) / (1.0 - cap.cos_vis)
        * ring_arc(cap, 0.5 * (cap.cos_lo + cap.cos_hi)) / PI;
    let to = b.centre.xyz - x;
    let d2 = dot(to, to);
    let r2 = b.centre.w * b.centre.w;
    var bound = 1.0;
    if d2 > r2 && dot(n, n) > 0.0 {
        let sin_u = sqrt(r2 / d2);
        let cos_u = sqrt(max(1.0 - r2 / d2, 0.0));
        bound = max(cos_less(clamp(dot(n, to * inverseSqrt(d2)), -1.0, 1.0), cos_u, sin_u), 0.0);
    }
    return CITY_POWER * b.planet2.z * PI * r2 * bound * min(share, 1.0) / max(d2, r2);
}

// World area of the planet's surface per unit of unit-sphere area at the unit direction `u`.
fn area_stretch(b: Body, u: vec3<f32>) -> f32 {
    return b.semi.x * b.semi.y * b.semi.z * length(u / b.semi.xyz);
}

// Density per world area with which `cap` draws the point `u` (0 outside).
fn cap_density(b: Body, cap: GlowCap, u: vec3<f32>) -> f32 {
    return cap_density_unit(cap, u) / area_stretch(b, u);
}

// Probability that `direct_glow` at `x` (normal `n`) picks the planet `i`.
fn glow_pick(i: u32, x: vec3<f32>, n: vec3<f32>) -> f32 {
    var sum = 0.0;
    var mine = 0.0;
    for (var j = 0u; j < min(p.limits.w, MAX_BODIES); j = j + 1u) {
        let w = glow_importance(bodies[j], x, n);
        sum = sum + w;
        mine = select(mine, w, i == j);
    }
    return select(0.0, mine / sum, mine > 0.0);
}

// Density (per solid angle) with which `direct_glow` at `o` (normal `n`) would have drawn the
// point `x` of the planet `i`, which a ray of direction `d` met after `t` with outward normal
// `ng` (facing the ray). Zero when the planet would not have been sampled from `o`.
fn glow_pdf(i: u32, o: vec3<f32>, n: vec3<f32>, x: vec3<f32>, ng: vec3<f32>, d: vec3<f32>, t: f32) -> f32 {
    let b = bodies[i];
    let pick = glow_pick(i, o, n);
    if pick <= 0.0 {
        return 0.0;
    }
    let cap = glow_cap(b, o);
    let u = normalize(to_unit(b, x - b.centre.xyz));
    return pick * cap_density(b, cap, u) * t * t / max(dot(ng, -d), 1e-6);
}

// One shadow ray towards a settlement: a planet is chosen by its importance, then a point of
// its cap among `GLOW_CANDIDATES` drawn by area, each worth the glow it would give (the
// density of the settlements and the receiver's cosine; resampled importance sampling), so the
// ray goes where the cities are. The MIS weight keeps the area density as the proxy of the
// density `glow_pdf` gives the bounces: the two always add up to one.
fn direct_glow(s: Surface, x: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    var sum = 0.0;
    var chosen = NO_BODY;
    var chosen_weight = 0.0;
    for (var i = 0u; i < min(p.limits.w, MAX_BODIES); i = i + 1u) {
        let w = glow_importance(bodies[i], x, n);
        if w > 0.0 {
            sum = sum + w;
            if rnd() * sum < w {
                chosen = i;
                chosen_weight = w;
            }
        }
    }
    if chosen == NO_BODY {
        return vec3<f32>(0.0);
    }
    let b = bodies[chosen];
    let cap = glow_cap(b, x);
    use_body(b);
    // Candidates: weight = aim / area density (per solid angle); one is kept with
    // probability proportional to it.
    var total = 0.0;
    var kept_aim = 0.0; // the kept candidate's aim
    var u = vec3<f32>(0.0);
    for (var k = 0u; k < GLOW_CANDIDATES; k = k + 1u) {
        let drawn = cap_point(cap);
        if drawn.w < 0.5 {
            continue;
        }
        let uk = drawn.xyz;
        let pos = b.centre.xyz + to_world(b, uk * b.semi.xyz);
        let to = pos - x;
        let dist = length(to);
        let l = to / max(dist, 1e-6);
        let nl = surface_normal(b, uk);
        let cos_l = dot(nl, -l);
        let cos_r = cos_term(n, l);
        if cos_l < 1e-4 || cos_r <= 0.0 {
            continue;
        }
        let aim = city_glow(planet_surface(uk).city, 0.0, nl, main_light(pos)).x * cos_r;
        if aim <= 0.0 {
            continue;
        }
        let w = aim * cos_l / (cap_density(b, cap, uk) * dist * dist);
        total = total + w;
        if rnd() * total < w {
            u = uk;
            kept_aim = aim;
        }
    }
    if kept_aim <= 0.0 {
        return vec3<f32>(0.0);
    }
    let pos = b.centre.xyz + to_world(b, u * b.semi.xyz);
    let to = pos - x;
    let dist = length(to);
    let l = to / max(dist, 1e-6);
    let nl = surface_normal(b, u);
    let cos_l = dot(nl, -l);
    let le = city_glow(planet_surface(u).city, cloud_density(u), nl, main_light(pos));
    if dot(le, le) <= 0.0 {
        return vec3<f32>(0.0);
    }
    let seen = visibility(x, n, l, dist * 0.999);
    if seen <= 0.0 {
        return vec3<f32>(0.0);
    }
    let pick = chosen_weight / sum;
    let pl = pick * cap_density(b, cap, u) * dist * dist / cos_l;
    let pb = sample_pdf(s, n, v, l);
    // `f * weight / (pick * aim) * mean of the candidates' weights`, the weight being
    // `pl^2 / (pl^2 + pb^2)` for the area density's `pl`.
    let mis = pl * pl / (pl * pl + pb * pb);
    let ris = total / (f32(GLOW_CANDIDATES) * pick * kept_aim);
    return scatter(s, n, v, l) * le * (seen * air_transmit(x, l, dist * 0.999)) * (mis * ris);
}
