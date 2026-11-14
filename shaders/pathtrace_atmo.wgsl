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
// it in its shadow (an eclipse): see `eclipse`.

const ATMO_STEPS: u32 = 24u;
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
// casts away from the light, widened by the penumbra) may reach the planet's shell. The planet
// itself (its night is the terminator's business) and the star that is the light are left out.
fn shadow_casters(i: u32, key: Key) -> u32 {
    let b = bodies[i];
    let reach_shell = b.centre.w * b.planet2.w;
    var mask = 0u;
    for (var j = 0u; j < min(p.limits.w, MAX_BODIES); j = j + 1u) {
        if j == i || j == key.star {
            continue;
        }
        let o = bodies[j];
        let rel = o.centre.xyz - b.centre.xyz;
        let along = dot(rel, key.dir);
        let perp = length(rel - key.dir * along);
        let reach = o.centre.w + reach_shell + key.radius * (abs(along) + reach_shell);
        if along > -(o.centre.w + reach_shell) && along - o.centre.w < key.dist && perp < reach {
            mask = mask | (1u << j);
        }
    }
    return mask;
}

// The share of the light that reaches the world point `x` past the bodies of `mask`. Each is
// an ellipsoid, the unit sphere in its own space: the line from `x` to the light passes at
// `|q|` from its centre there, and a disc light of angular radius `key.radius` blurs the edge of
// the shadow over `key.radius * distance` (the penumbra), so the share goes smoothly from 0
// (|q| < 1 - w) to 1 (|q| > 1 + w). A point inside a body is dark.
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
        if t > key.dist {
            continue;
        }
        let width = max(key.radius * t * 3.0 / (o.semi.x + o.semi.y + o.semi.z), 0.02);
        seen = seen * smoothstep(1.0 - width, 1.0 + width, length(ou + du * t));
    }
    return seen;
}

struct AtmoPass {
    light: vec3<f32>, // radiance scattered towards the eye along the segment
    trans: f32,       // share of what lies beyond the segment that gets through
}

// The halos along the ray from `o` along `d` up to `t_end` (the nearest geometry, or 1e30).
fn atmosphere_pass(o: vec3<f32>, d: vec3<f32>, t_end: f32) -> AtmoPass {
    var out = AtmoPass(vec3<f32>(0.0), 1.0);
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
        let key = key_light(b.centre.xyz);
        let sun = key.radiance * ATMO_KEY_BOOST;
        let casters = shadow_casters(i, key);
        let c = dot(d, key.dir);
        let phase_r = 0.6 + 0.4 * c * c;
        let g2 = MIE_G * MIE_G;
        let phase_m = (1.0 - g2) / pow(max(1.0 + g2 - 2.0 * MIE_G * c, 1e-4), 1.5);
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
            // Sunlit side, reaching a little past the terminator, reddened right at it.
            let mu = dot(surface_normal(b, pos / r), key.dir);
            var lit = smoothstep(-0.25, 0.35, mu);
            if casters != 0u {
                lit = lit * eclipse(b.centre.xyz + to_world(b, pos * b.semi.xyz), key, casters);
            }
            let twilight = exp(-mu * mu * 18.0);
            let tint = mix(b.atmo.rgb, vec3<f32>(1.0, 0.45, 0.2), twilight * 0.55);
            out.light = out.light
                + sun * (lit * out.trans) * (tint * (phase_r * optical_r) + vec3<f32>(phase_m * optical_m));
            out.trans = out.trans * exp(-(optical_r + optical_m));
        }
    }
    return out;
}
