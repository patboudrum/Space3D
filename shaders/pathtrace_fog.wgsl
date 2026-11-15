// The fog as a participating medium. Joined with the other path tracer files into one module:
// names, bindings and `Params` live in `pathtrace.wgsl`.
//
// The density is the viewport's, `sigma(y) = sigma_eye * exp(-y / height)` with `y` the altitude
// relative to the camera (positions are camera-relative), so along a ray that climbs by `d.y`
// per unit of length the optical depth has a closed form (`FogParams::optical_depth`, mirrored
// by `fog_tau`) and so does its inverse: the distance to the next scattering event is drawn by
// inverting it, no delta tracking. A path that scatters keeps going with its weight multiplied
// by the albedo (the fog's colour); the light the medium takes from a lamp, the sky or a glowing
// triangle is the same explicit sampling the surfaces use, with the phase function in place of
// the BRDF and the fog's transmittance on every shadow ray.
//
// Patchy haze: the density is multiplied by a noise factor in `0..fog2.w` (`fog_factor`, mirror
// of `FogNoise::factor`). The exponential density times the largest factor is the *majorant*:
// the closed forms above, taken with it, give the distances of candidate events, which are
// real with probability `factor / largest` (delta tracking, `fog_event`) and otherwise nulls the
// path flies through. A shadow ray's transmittance is the product of `1 - factor / largest`
// over its candidate events (ratio tracking, `fog_transmittance`). Without noise (`fog2.x` = 0)
// every candidate is real and the closed forms are used: the same draws and results as before.
//
//   fog0 = rgb albedo, w = Henyey-Greenstein asymmetry g
//   fog1 = x = density at the eye, y = 1 / height, z = share of the sky covered, w = on
//   fog2 = x = noise amount, y = 1 / cell size, z = octaves, w = largest factor
//   fog3 = xyz = noise coordinates of the camera

const FOG_MAX_EXPONENT: f32 = 60.0;
// Shadow rays at least this long go to infinity (the sun, the sky).
const FOG_INFINITE: f32 = 1e29;
// Candidate events one ray may go through (all but a handful are over in a few).
const FOG_STEPS: i32 = 96;

// True while the lights are sampled for a point in the fog rather than on a surface.
var<private> in_medium: bool;
// The geometric normal of the surface being lit (facing the ray): the bounce starts off it.
var<private> geo_n: vec3<f32>;
// The normal that cuts off light from behind the surface: a bumped shading normal must not let
// light in from behind it. The geometric normal on a flat triangle, the mesh's smooth normal
// on a smoothed one (whose facets are lit past their own horizon: see `shadow_lift`).
var<private> cut_n: vec3<f32>;
// How far the shadow rays' start is raised (world units) to the smooth surface the facet
// stands for; zero on a flat triangle, a body, and in the fog.
var<private> lift: vec3<f32>;

fn fog_on() -> bool {
    return p.fog1.w > 0.5;
}

fn noise_on() -> bool {
    return p.fog2.x > 0.0;
}

// The density the closed forms use: the largest the noise allows.
fn fog_major() -> f32 {
    return select(1.0, p.fog2.w, noise_on());
}

// The noise factor at the camera-relative position `x` (`FogNoise::factor`).
fn fog_factor(x: vec3<f32>) -> f32 {
    let q = x * p.fog2.y + p.fog3.xyz;
    var sum = 0.0;
    var amp = 0.5;
    var freq = 1.0;
    var norm = 0.0;
    for (var i = 0u; i < u32(p.fog2.z); i++) {
        sum += amp * value_noise(q * freq);
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    return clamp(1.0 + 4.0 * p.fog2.x * (sum / norm - 0.5), 0.0, p.fog2.w);
}

// Optical depth of a ray from `o` along `d` over the length `t`.
fn fog_tau(o: vec3<f32>, d: vec3<f32>, t: f32) -> f32 {
    let start = p.fog1.x * fog_major() * exp(clamp(-o.y * p.fog1.y, -FOG_MAX_EXPONENT, FOG_MAX_EXPONENT));
    let k = d.y * p.fog1.y;
    var x = 0.0;
    if k != 0.0 {
        x = clamp(k * t, -FOG_MAX_EXPONENT, FOG_MAX_EXPONENT);
    }
    if abs(x) < 1e-3 {
        return start * t * (1.0 - 0.5 * x);
    }
    return start * (1.0 - exp(-x)) / k;
}

// Distance at which the optical depth from `o` along `d` reaches `tau` (the inverse of
// `fog_tau`; `tau` must be below the depth over the whole ray). At most `t_end`.
fn fog_distance(o: vec3<f32>, d: vec3<f32>, tau: f32, t_end: f32) -> f32 {
    let start = p.fog1.x * fog_major() * exp(clamp(-o.y * p.fog1.y, -FOG_MAX_EXPONENT, FOG_MAX_EXPONENT));
    let k = d.y * p.fog1.y;
    let a = tau * k / start;
    var t = tau / start;
    if abs(a) >= 1e-4 {
        t = -log(max(1.0 - a, 1e-30)) / k;
    } else {
        t = t * (1.0 + 0.5 * a);
    }
    return min(t, t_end);
}

// Where a ray from `o` along `d` scatters in the fog or a volume before `reach` (xyz, w = 1), or
// w = 0 if it does not; `med_rgb` / `med_g` then hold the medium that scattered it. `share`
// scales the fog's density (the sky's share on a ray that leaves the scene). The fog's event
// comes first and bounds the volumes' (independent media: the nearest event wins).
fn fog_event(o: vec3<f32>, d: vec3<f32>, reach: f32, share: f32) -> vec4<f32> {
    med_rgb = p.fog0.rgb;
    med_g = p.fog0.w;
    var best = reach;
    var found = vec4<f32>(0.0);
    if fog_on() {
        var cur = o;
        var left = reach;
        for (var k = 0; k < FOG_STEPS; k++) {
            let tau = -log(1.0 - rnd());
            if tau >= share * fog_tau(cur, d, left) {
                break;
            }
            let t = fog_distance(cur, d, tau / share, left);
            cur = cur + d * t;
            left = left - t;
            if !noise_on() || rnd() * p.fog2.w < fog_factor(cur) {
                found = vec4<f32>(cur, 1.0);
                best = length(cur - o);
                break;
            }
        }
    }
    if volumes_on() {
        let v = vol_event(o, d, best);
        if v.x >= 0.0 {
            vol_medium(u32(v.y));
            found = vec4<f32>(o + d * v.x, 1.0);
        }
    }
    return found;
}

// Share of the light that survives a shadow ray of length `reach`.
fn fog_transmittance(o: vec3<f32>, d: vec3<f32>, reach: f32) -> f32 {
    return fog_global_transmittance(o, d, reach) * vol_transmittance(o, d, reach);
}

// The fog's part of it.
fn fog_global_transmittance(o: vec3<f32>, d: vec3<f32>, reach: f32) -> f32 {
    if !fog_on() {
        return 1.0;
    }
    let sky = select(1.0, p.fog1.z, reach >= FOG_INFINITE);
    if !noise_on() {
        return exp(-sky * fog_tau(o, d, reach));
    }
    var cur = o;
    var left = reach;
    var transmitted = 1.0;
    for (var k = 0; k < FOG_STEPS; k++) {
        let tau = -log(1.0 - rnd());
        if tau >= sky * fog_tau(cur, d, left) {
            break;
        }
        let t = fog_distance(cur, d, tau / sky, left);
        cur = cur + d * t;
        left = left - t;
        transmitted = transmitted * (1.0 - fog_factor(cur) / p.fog2.w);
        if transmitted < 1e-3 {
            return 0.0;
        }
    }
    return transmitted;
}

// Henyey-Greenstein phase function (integrates to 1 over the sphere); `c` is the cosine of the
// angle between the direction the light travels along and the one it leaves by.
fn hg(c: f32) -> f32 {
    let g = med_g;
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * c, 1e-4), 1.5));
}

// A direction drawn from the phase function around the travel direction `d`.
fn hg_sample(d: vec3<f32>) -> vec3<f32> {
    let g = med_g;
    var c = 1.0 - 2.0 * rnd();
    if abs(g) > 1e-3 {
        let s = (1.0 - g * g) / (1.0 - g + 2.0 * g * rnd());
        c = (1.0 + g * g - s * s) / (2.0 * g);
    }
    let sc = sqrt(max(1.0 - c * c, 0.0));
    let phi = 2.0 * PI * rnd();
    return frame(d) * vec3<f32>(sc * cos(phi), sc * sin(phi), c);
}

// ---- What the lights see: a surface or a point of the fog -------------------------------

// A surface for the lights to shade when there is none (the medium's scattering ignores it).
fn no_surface() -> Surface {
    return Surface(
        vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 1.0, 1.0,
        1.0, 0.0, 1.0, 0.0,
    );
}

// Cosine of the light direction `l` with the surface, or less (the smaller of the shading and
// the geometric ones: only its sign matters to the callers); 1 in the fog (nothing to be cut off).
fn cos_term(n: vec3<f32>, l: vec3<f32>) -> f32 {
    return select(min(dot(n, l), dot(cut_n, l)), 1.0, in_medium);
}

// BRDF times cosine on a surface, albedo times phase function in the fog.
fn scatter(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    if in_medium {
        return med_rgb * hg(dot(l, -v));
    }
    return brdf(s, n, v, l) * max(dot(n, l), 0.0);
}

// Density (per steradian) with which the path would have picked the direction `l` itself.
fn sample_pdf(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> f32 {
    if in_medium {
        return hg(dot(l, -v));
    }
    return bsdf_pdf(s, n, v, l);
}

// Share of a light that reaches `x` along `l` over `reach`: 0 behind geometry, else what the
// fog lets through. `n` is the surface normal (zero in the fog) to start off the surface.
fn visibility(x: vec3<f32>, n: vec3<f32>, l: vec3<f32>, reach: f32) -> f32 {
    let eps = 2e-5 * (1.0 + length(x));
    let raised = select(lift, vec3<f32>(0.0), in_medium);
    if !is_miss(trace(x + raised + n * eps, l, reach, true)) {
        return 0.0;
    }
    return fog_transmittance(x, l, reach);
}
