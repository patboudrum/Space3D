// Glowing planets as lights: the settlements of a terrestrial planet (`city_glow`) shine on its
// night side, and what is near enough is lit by them. The bounces find them by chance, so each
// vertex also draws one point of the planet's visible cap and sends a shadow ray to it, the two
// ways weighed against each other (power heuristic) like the stars and the glowing triangles.
//
// The cap is drawn in the planet's unit space (where an ellipsoid is the unit sphere): from a
// point `x` at distance `|x_u| > 1` of the centre, the unit-space points `u` with `u . x_u > 1`
// are the ones `x` sees, a cap of the unit sphere of area `2 pi (1 - 1 / |x_u|)`, drawn uniformly.
// A world area is that area stretched by `a b c |u / semi|` (the ellipsoid's own stretch).
// Joined with `pathtrace_bodies.wgsl` (`Body`, `city_glow`, `planet_surface`) and `pathtrace.wgsl`.

// What the brightest settlements give, summed over the channels (see `city_glow`: 2 x (1 + 0.72 + 0.38)).
const CITY_POWER: f32 = 4.2;
// A point this much outside the unit sphere or closer sees no cap worth sampling.
const GLOW_INSIDE: f32 = 1.001;

// Whether the body has settlements that shine: a terrestrial planet with city lights.
fn glows(b: Body) -> bool {
    return !is_star(b) && i32(b.planet0.x + 0.5) == 1 && b.planet2.z > 0.0;
}

// How much the planet `b` is worth at `x` (normal `n`; zero in the fog): what it can deliver at
// most, so a planet that cannot light `x` weighs 0 and the others never less than they deserve.
// Its bounding ball bounds the cosine on the receiver's side, as `lamp_importance` does.
fn glow_importance(b: Body, x: vec3<f32>, n: vec3<f32>) -> f32 {
    if !glows(b) {
        return 0.0;
    }
    let xu = to_unit(b, x - b.centre.xyz);
    if dot(xu, xu) <= GLOW_INSIDE * GLOW_INSIDE {
        return 0.0; // inside the planet: nothing to see (the cap is empty)
    }
    let to = b.centre.xyz - x;
    let d2 = dot(to, to);
    let r2 = b.centre.w * b.centre.w;
    var bound = 1.0;
    if d2 > r2 && dot(n, n) > 0.0 {
        let sin_u = sqrt(r2 / d2);
        let cos_u = sqrt(max(1.0 - r2 / d2, 0.0));
        bound = max(cos_less(clamp(dot(n, to * inverseSqrt(d2)), -1.0, 1.0), cos_u, sin_u), 0.0);
    }
    return CITY_POWER * b.planet2.z * PI * r2 * bound / max(d2, r2);
}

// World area of the planet's surface per unit of unit-sphere area at the unit direction `u`.
fn area_stretch(b: Body, u: vec3<f32>) -> f32 {
    return b.semi.x * b.semi.y * b.semi.z * length(u / b.semi.xyz);
}

// Density per world area with which the cap seen from the unit-space point `xu` is drawn at `u`.
fn cap_density(b: Body, xu: vec3<f32>, u: vec3<f32>) -> f32 {
    let cap = 2.0 * PI * (1.0 - 1.0 / length(xu));
    return 1.0 / (cap * area_stretch(b, u));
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
    let xu = to_unit(b, o - b.centre.xyz);
    let u = normalize(to_unit(b, x - b.centre.xyz));
    return pick * cap_density(b, xu, u) * t * t / max(dot(ng, -d), 1e-6);
}

// One shadow ray towards a settlement: a planet is chosen by its importance, then a point
// of its visible cap by area.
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
    let xu = to_unit(b, x - b.centre.xyz);
    let xl = length(xu);
    let cz = 1.0 - rnd() * (1.0 - 1.0 / xl);
    let sz = sqrt(max(1.0 - cz * cz, 0.0));
    let phi = 2.0 * PI * rnd();
    let u = frame(xu / xl) * vec3<f32>(sz * cos(phi), sz * sin(phi), cz);
    let pos = b.centre.xyz + to_world(b, u * b.semi.xyz);
    let to = pos - x;
    let dist = length(to);
    let l = to / max(dist, 1e-6);
    let nl = surface_normal(b, u);
    let cos_l = dot(nl, -l);
    if cos_l < 1e-4 || cos_term(n, l) <= 0.0 {
        return vec3<f32>(0.0);
    }
    use_body(b);
    let le = city_glow(planet_surface(u).city, cloud_density(u), nl, main_light(pos));
    if dot(le, le) <= 0.0 {
        return vec3<f32>(0.0);
    }
    let seen = visibility(x, n, l, dist * 0.999);
    if seen <= 0.0 {
        return vec3<f32>(0.0);
    }
    let pl = (chosen_weight / sum) * cap_density(b, xu, u) * dist * dist / cos_l;
    let pb = sample_pdf(s, n, v, l);
    return scatter(s, n, v, l) * le * (seen * air_transmit(x, l, dist * 0.999)) * (pl / (pl * pl + pb * pb));
}
