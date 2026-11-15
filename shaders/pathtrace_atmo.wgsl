// Atmosphere halos of the planets, seen from space (or from inside the air), in the path tracer.
// Joined with `pathtrace_bodies.wgsl` (`bodies`, `is_star`) and `pathtrace.wgsl` (`p`, `PI`).
//
// Every segment of a path (camera ray or bounce) that crosses a planet's shell is marched with
// single scattering of the scene's key light, as the viewport's halo (`atmosphere.wgsl`) does:
// the same shell radius, density profile, optical thickness and reddening at the terminator, so
// both renderers agree. On top of that Rayleigh-like, tinted scattering, a thin layer of Mie
// scattering (white, strongly forward) brightens the limb when the light is behind the planet.
// The march is deterministic (no noise to average away); the result is the light added along
// the segment and the share of the light that survives it, to dim what lies beyond (the ground,
// the stars, the sky). Another body that stands between a point of the air and the light puts
// it in its shadow (an eclipse): see `eclipse`; so does the planet's own ring (`ring_shadow`).
//
// The air also extinguishes the light that crosses it, per colour (Rayleigh-like: the tint's own
// hue, so blue goes first), which is what reddens a sun near the horizon. `air_transmit` gives
// that share for the light that reaches a point of a mesh, and `direct_sky` samples the halo
// itself as a light for a point inside the air (see below), weighed against the bounces.

const ATMO_STEPS: u32 = 24u;
// Steps of the march from a point of the air towards the light (`sun_reach`).
const SUN_STEPS: u32 = 8u;
// Mie optical depth relative to the Rayleigh one, and the sharpness of its forward lobe.
const MIE_SHARE: f32 = 0.3;
const MIE_G: f32 = 0.76;
// Boost of the key light in the halo (the viewport's `key_color * 1.3`).
const ATMO_KEY_BOOST: f32 = 1.3;
// Mean of a star's limb-darkened disc (`star_emit`: 1 - 0.65 (1 - mu), mean of mu = 2/3).
const STAR_DISC_MEAN: f32 = 0.78;

// The light the halos are lit by: the direction towards it and its Lambert radiance there
// (what a white diffuse surface facing it shows). Zero radiance when there is no light.
// `radius` is the tangent of the angular radius of its disc (the width of the penumbra it makes
// per unit of distance), `dist` how far it is (1e30 for a sun), `star` its body when it is one.
struct Key {
    dir: vec3<f32>,
    radiance: vec3<f32>,
    radius: f32,
    dist: f32,
    star: u32,
}

// The first lamp, else the first star (the choice `main_light` makes for the planets' night).
fn key_light(x: vec3<f32>) -> Key {
    if p.limits.y > 0u {
        let l = lights[0];
        if l.place.w < 0.5 {
            let half_angle = radians(l.radiance.w) * 0.5;
            return Key(normalize(l.place.xyz), l.radiance.rgb, tan(min(half_angle, 1.5)), 1e30, NO_BODY);
        }
        let to = l.place.xyz - x;
        let d2 = max(dot(to, to), 1e-6);
        // Irradiance over pi: a ball of surface radiance `radiance / r^2` gives `radiance / d^2`,
        // a rectangle of radiance `radiance` and area `A`, `radiance A / (pi d^2)`.
        var scale = 1.0 / d2;
        if l.place.w > 1.5 {
            scale = l.radiance.w * l.shine.w / (PI * d2);
        }
        return Key(to * inverseSqrt(d2), l.radiance.rgb * scale, 0.0, sqrt(d2), NO_BODY);
    }
    for (var i = 0u; i < min(p.limits.w, MAX_BODIES); i = i + 1u) {
        if is_star(bodies[i]) {
            let b = bodies[i];
            let to = b.centre.xyz - x;
            let d2 = max(dot(to, to), 1e-6);
            let f = min(b.centre.w * b.centre.w / d2, 1.0) * STAR_DISC_MEAN;
            let dist = sqrt(d2);
            return Key(to / dist, b.pal0.rgb * f, b.centre.w / max(dist, b.centre.w), dist, i);
        }
    }
    return Key(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0), 0.0, 1e30, NO_BODY);
}

// Bodies that can shade the halo of planet `i`: a bit per body whose shadow (the cylinder it
// casts away from the light, widened by the penumbra) may reach the planet's shell. A ringed
// body counts with the extent of its ring. The planet itself (its night is the terminator's
// business, its ring is `ring_shadow` in the march) and the star that is the light are left out.
fn shadow_casters(i: u32, key: Key) -> u32 {
    let b = bodies[i];
    let reach_shell = b.centre.w * b.planet2.w;
    var mask = 0u;
    for (var j = 0u; j < min(p.limits.w, MAX_BODIES); j = j + 1u) {
        if j == i || j == key.star {
            continue;
        }
        let o = bodies[j];
        var size = o.centre.w;
        if o.ring0.x > 0.0 {
            size = size * max(o.ring0.z, 1.0);
        }
        let rel = o.centre.xyz - b.centre.xyz;
        let along = dot(rel, key.dir);
        let perp = length(rel - key.dir * along);
        let reach = size + reach_shell + key.radius * (abs(along) + reach_shell);
        if along > -(size + reach_shell) && along - size < key.dist && perp < reach {
            mask = mask | (1u << j);
        }
    }
    return mask;
}

// The share of the light that reaches the world point `x` past the bodies of `mask`. Each is
// an ellipsoid, the unit sphere in its own space: the line from `x` to the light passes at
// `|q|` from its centre there, and a disc light of angular radius `key.radius` blurs the edge of
// the shadow over `key.radius * distance` (the penumbra), so the share goes smoothly from 0
// (|q| < 1 - w) to 1 (|q| > 1 + w). A point inside a body is dark. The ring of a body that has
// one shades the point as well (`ring_shadow`, the body's own ring being the planet's business).
fn eclipse(x: vec3<f32>, key: Key, mask: u32) -> f32 {
    var seen = 1.0;
    var m = mask;
    while m != 0u {
        let j = firstTrailingBit(m);
        m = m & (m - 1u);
        let o = bodies[j];
        let ou = to_unit(o, x - o.centre.xyz);
        let du = to_unit(o, key.dir);
        let t = max(-dot(ou, du) / dot(du, du), 0.0);
        if t <= key.dist {
            let width = max(key.radius * t * 3.0 / (o.semi.x + o.semi.y + o.semi.z), 0.02);
            seen = seen * smoothstep(1.0 - width, 1.0 + width, length(ou + du * t));
        }
        if o.ring0.x > 0.0 {
            seen = seen * ring_shadow(o, x - o.centre.xyz, key);
        }
    }
    return seen;
}

// The share of the light that reaches `rel` (a point relative to the planet's centre) through the
// planet's own ring: the line towards the light crosses the ring's plane once, and the ring
// lets through what its opacity there leaves (the mean of the stochastic ring the shadow rays
// see, so the halo and the ground agree). A light in the ring's plane sees it edge on: no
// shadow. The disc of the light is not blurred over the ring (its bands are wider than the
// penumbra a sun makes).
fn ring_shadow(b: Body, rel: vec3<f32>, key: Key) -> f32 {
    use_body(b); // `ring_density` reads the private planet block
    let dn = dot(b.ay.xyz, key.dir);
    if abs(dn) < 1e-4 {
        return 1.0;
    }
    let t = -dot(b.ay.xyz, rel) / dn;
    if t <= 0.0 || t > key.dist {
        return 1.0;
    }
    return 1.0 - ring_density(ring_radius(b, rel + key.dir * t));
}

// Whether the surface being lit is lit through the air: meshes and the fog are; a planet or a
// ring is lit as the viewport lights it (its own shading already knows its atmosphere).
var<private> air_lit: bool;

// The share of the light that reaches `pos` (relative to the planet's centre, in its unit space)
// along the unit direction `ul` towards the light, per colour: nothing in the planet's shadow
// (the line towards the light passes through the planet; the edge is blurred over the light's
// angular radius), otherwise what the air between the point and the shell's exit lets through,
// with the same density, optical depth and extinction hue as the march itself. The light's
// path is cut at the shell, so a point high in the air sees the light almost unattenuated and a
// point near the ground at the terminator sees it deep red: that is the blue sky and the
// sunset. Eight steps with a quadratic spacing (fine near the point, where the air is densest).
fn sun_reach(b: Body, pos: vec3<f32>, ul: vec3<f32>, shell: f32, hue: vec3<f32>, radius: f32) -> vec3<f32> {
    let along = dot(pos, ul);
    let rho2 = max(dot(pos, pos) - along * along, 0.0);
    var seen = 1.0;
    if along < 0.0 {
        let width = max(radius * -along, 0.02);
        seen = smoothstep(1.0 - width, 1.0 + width, sqrt(rho2));
        if seen <= 0.0 {
            return vec3<f32>(0.0);
        }
    }
    let reach = -along + sqrt(max(shell * shell - rho2, 0.0));
    var optical = vec3<f32>(0.0);
    for (var k = 0u; k < SUN_STEPS; k = k + 1u) {
        let u0 = f32(k) / f32(SUN_STEPS);
        let u1 = f32(k + 1u) / f32(SUN_STEPS);
        let ds = reach * (u1 * u1 - u0 * u0);
        let at = pos + ul * (reach * 0.5 * (u0 * u0 + u1 * u1));
        let alt = clamp((length(at) - 1.0) / (shell - 1.0), 0.0, 1.0);
        let air = (1.0 - alt) * ds * 2.5 / (shell - 1.0);
        optical = optical + hue * (exp(-alt * 5.0) * air) + vec3<f32>(exp(-alt * 15.0) * air * MIE_SHARE);
    }
    return seen * exp(-optical);
}

struct AtmoPass {
    light: vec3<f32>, // radiance scattered towards the eye along the segment
    trans: vec3<f32>, // share of what lies beyond the segment that gets through, per colour
}

// The halos along the ray from `o` along `d` up to `t_end` (the nearest geometry, or 1e30).
// `scattering` false only follows the extinction (the light is left at zero).
fn atmosphere_march(o: vec3<f32>, d: vec3<f32>, t_end: f32, scattering: bool) -> AtmoPass {
    var out = AtmoPass(vec3<f32>(0.0), vec3<f32>(1.0));
    for (var i = 0u; i < min(p.limits.w, MAX_BODIES); i = i + 1u) {
        if bodies[i].ax.w > 0.5 || bodies[i].planet2.y <= 0.0 {
            continue;
        }
        let b = bodies[i];
        // The ray in the planet's unit space (the planet is the unit sphere there, the shell a
        // sphere of radius `shell`); distances along it are the world's.
        let shell = b.planet2.w;
        let ou = to_unit(b, o - b.centre.xyz);
        let du = to_unit(b, d);
        let dd = dot(du, du);
        // The part of the ray inside the shell; `q` is its closest point to the centre.
        let t_mid = -dot(ou, du) / dd;
        let q = ou + du * t_mid;
        let disc = (shell - length(q)) * (shell + length(q)) / dd;
        if disc <= 0.0 {
            continue;
        }
        let s = sqrt(disc);
        let t0 = max(t_mid - s, 0.0);
        let t1 = min(t_mid + s, t_end);
        if t1 <= t0 {
            continue;
        }
        var key = Key(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0), 0.0, 1e30, NO_BODY);
        var casters = 0u;
        if scattering {
            key = key_light(b.centre.xyz);
            casters = shadow_casters(i, key);
        }
        let sun = key.radiance * ATMO_KEY_BOOST;
        // Extinction per unit of Rayleigh optical depth: the tint's hue at its mean level.
        let hue = b.atmo.rgb / max(dot(b.atmo.rgb, vec3<f32>(1.0 / 3.0)), 1e-3);
        let c = dot(d, key.dir);
        let phase_r = 0.6 + 0.4 * c * c;
        let phase_m = mie_phase(c);
        let ul = normalize(to_unit(b, key.dir));
        let ds = (t1 - t0) / f32(ATMO_STEPS);
        for (var k = 0u; k < ATMO_STEPS; k = k + 1u) {
            let t = t0 + (f32(k) + 0.5) * ds;
            let pos = q + du * (t - t_mid); // relative to the centre, without large offsets
            let r = max(length(pos), 1e-6);
            let alt = clamp((r - 1.0) / (shell - 1.0), 0.0, 1.0);
            // The shell is as thick as `shell - 1` planet radii towards this point.
            let thickness = (shell - 1.0) * length(b.semi.xyz * pos) / r;
            let air = (1.0 - alt) * ds * 2.5 / thickness;
            let optical_r = exp(-alt * 5.0) * air;
            let optical_m = exp(-alt * 15.0) * air * MIE_SHARE;
            if scattering {
                // The light that reaches this point: past the planet's own shadow and through
                // the air between the point and the light (reddened, as the sun is at sunset).
                var lit = sun_reach(b, pos, ul, shell, hue, key.radius);
                if casters != 0u {
                    lit = lit * eclipse(b.centre.xyz + to_world(b, pos * b.semi.xyz), key, casters);
                }
                if b.ring0.x > 0.0 {
                    lit = lit * ring_shadow(b, to_world(b, pos * b.semi.xyz), key);
                }
                out.light = out.light
                    + sun * (lit * out.trans) * (b.atmo.rgb * (phase_r * optical_r) + vec3<f32>(phase_m * optical_m));
            }
            out.trans = out.trans * exp(-(hue * optical_r + vec3<f32>(optical_m)));
        }
    }
    return out;
}

fn atmosphere_pass(o: vec3<f32>, d: vec3<f32>, t_end: f32) -> AtmoPass {
    return atmosphere_march(o, d, t_end, true);
}

// The share of a light at distance `reach` along `l` from the mesh point `x` that the air lets
// through (1 for a planet, a ring or when there is no air).
fn air_transmit(x: vec3<f32>, l: vec3<f32>, reach: f32) -> vec3<f32> {
    if !air_lit || p.limits.w == 0u {
        return vec3<f32>(1.0);
    }
    return atmosphere_march(x, l, reach, false).trans;
}

// ---- The halo as a light for the ground --------------------------------------------------
//
// A point inside the air (a mesh on a planet) is lit by the sky as well: the halo seen in every
// direction. The bounces find it by chance, mostly in the wide, dim part of the sky and rarely in
// the bright aureole round the light; `direct_sky` also draws a direction from a mix of the
// uniform sphere and the Mie lobe round the light, and the two ways are weighed against each
// other (power heuristic) like the stars are. Both estimate the same integral, the halo along
// the segment up to what stops it, times the BRDF and the cosine.

// Mie phase function (Henyey-Greenstein, unnormalised: the sphere's integral is 4 pi).
fn mie_phase(c: f32) -> f32 {
    let g2 = MIE_G * MIE_G;
    return (1.0 - g2) / pow(max(1.0 + g2 - 2.0 * MIE_G * c, 1e-4), 1.5);
}

struct Sky {
    on: bool,           // false: nothing is sampled here and the bounces keep all the weight
    dir: vec3<f32>,     // towards the light
}

// Whether the mesh point `x` is inside the shell of a planet.
fn inside_shell(x: vec3<f32>) -> bool {
    for (var i = 0u; i < min(p.limits.w, MAX_BODIES); i = i + 1u) {
        let b = bodies[i];
        if b.ax.w > 0.5 || b.planet2.y <= 0.0 {
            continue;
        }
        let ou = to_unit(b, x - b.centre.xyz);
        if dot(ou, ou) < b.planet2.w * b.planet2.w {
            return true;
        }
    }
    return false;
}

// The sky is sampled for the mesh points in the air, when there is a light and no fog or volume (a
// scattering event of the medium would cut the segment the bounce measures).
fn sky_of(x: vec3<f32>) -> Sky {
    if !air_lit || medium_on() || p.limits.w == 0u || !inside_shell(x) {
        return Sky(false, vec3<f32>(0.0, 1.0, 0.0));
    }
    let key = key_light(x);
    return Sky(max(key.radiance.x, max(key.radiance.y, key.radiance.z)) > 0.0, key.dir);
}

// Density (per steradian) of the directions `sky_sample` draws.
fn sky_pdf(sky: Sky, l: vec3<f32>) -> f32 {
    return (0.5 * mie_phase(dot(l, sky.dir)) + 0.5) / (4.0 * PI);
}

fn sky_sample(sky: Sky) -> vec3<f32> {
    let phi = 2.0 * PI * rnd();
    var c = 1.0 - 2.0 * rnd();
    if rnd() < 0.5 {
        let s = (1.0 - MIE_G * MIE_G) / (1.0 - MIE_G + 2.0 * MIE_G * rnd());
        c = (1.0 + MIE_G * MIE_G - s * s) / (2.0 * MIE_G);
        let sc = sqrt(max(1.0 - c * c, 0.0));
        return frame(sky.dir) * vec3<f32>(sc * cos(phi), sc * sin(phi), c);
    }
    let sc = sqrt(max(1.0 - c * c, 0.0));
    return vec3<f32>(sc * cos(phi), sc * sin(phi), c);
}

// The halo as a light at the mesh point `x` (normal `n`, eye direction `v`): one direction, the
// halo along it up to the first thing it meets, weighed against the bounce that could have
// drawn the same direction.
fn direct_sky(s: Surface, x: vec3<f32>, n: vec3<f32>, v: vec3<f32>, sky: Sky) -> vec3<f32> {
    if !sky.on {
        return vec3<f32>(0.0);
    }
    let l = sky_sample(sky);
    if cos_term(n, l) <= 0.0 {
        return vec3<f32>(0.0);
    }
    // Where the bounce would start from.
    let o = x + lift + geo_n * (2e-5 * (1.0 + length(x)));
    let hit = trace(o, l, 1e30, false);
    let halo = atmosphere_march(o, l, select(hit.t, 1e30, is_miss(hit)), true).light;
    let ps = sky_pdf(sky, l);
    let pb = sample_pdf(s, n, v, l);
    return scatter(s, n, v, l) * halo * (ps / (ps * ps + pb * pb));
}
