// Local volumes of haze: media inside a unit sphere or a cube, placed by a matrix.
// Joined with the other path tracer files into one module (names, bindings and `Params` live in
// `pathtrace.wgsl`, the events and the phase function in `pathtrace_fog.wgsl`).
//
// A volume is tested in its own space: the ray is mapped there by the 3x4 matrix the host
// sends (camera-relative position to local) *without* normalising the direction, so the
// parameter `t` along the ray is the same in both spaces, a length in world units. The ray
// crosses the shape over one interval `[t_in, t_out]` (`vol_span`); inside, the density is a
// constant, so the distance to a scattering event is drawn by inverting the optical depth
// (`-ln(u) / density`) and the transmittance is `exp(-density * length)`: no delta tracking.
//
// A volume with a soft edge or a noise has a density `density * factor(x)` with `factor` in
// `0..largest` (`vol_factor`, mirror of `VolumeParams::factor`: the edge's smoothstep times the
// fog's noise, both in the local space). `density * largest` is the majorant: candidate events
// are drawn at that constant rate and are real with probability `factor / largest` (delta
// tracking, as the fog's), and a shadow ray's transmittance is the product of
// `1 - factor / largest` over its candidates (ratio tracking). A plain volume keeps the closed
// forms and the same draws as before.
//
// Each volume is an independent Poisson process next to the fog's: the nearest event of all of
// them is the one the path takes, and it brings its own albedo and phase function
// (`med_rgb`, `med_g`).
//
//   vols = x = number of volumes
//   vol[7 i ..] = rows 0..2 of the world-to-local matrix (xyz = row, w = translation),
//                 rgb = albedo and w = Henyey-Greenstein asymmetry g,
//                 x = density, y = shape (1 sphere, 2 cube), z = soft edge, w = largest factor,
//                 x = noise amount (0 = none), y = noise cells per local unit, z = octaves,
//                 xyz = noise offset (cells)

const VOL_STRIDE: u32 = 7u;
// Candidate events one ray may go through in one volume; a ray that uses them all is in a medium
// so thick that it scatters there.
const VOL_STEPS: i32 = 128;

// The medium of the last scattering event: its albedo and phase asymmetry.
var<private> med_rgb: vec3<f32>;
var<private> med_g: f32;

fn volumes_on() -> bool {
    return p.vols.x > 0.5;
}

// Whether anything scatters or absorbs: the fog or a volume.
fn medium_on() -> bool {
    return fog_on() || volumes_on();
}

// The position `x` (camera-relative) in the local space of the volume whose record starts at `b`.
fn vol_local(b: u32, x: vec3<f32>) -> vec3<f32> {
    let r0 = p.vol[b];
    let r1 = p.vol[b + 1u];
    let r2 = p.vol[b + 2u];
    return vec3<f32>(dot(r0.xyz, x) + r0.w, dot(r1.xyz, x) + r1.w, dot(r2.xyz, x) + r2.w);
}

// Whether the density varies inside the volume whose record starts at `b`.
fn vol_hetero(b: u32) -> bool {
    return p.vol[b + 4u].z > 0.0 || p.vol[b + 5u].x > 0.0;
}

// The density multiplier at the camera-relative position `x` (`VolumeParams::factor`).
fn vol_factor(b: u32, x: vec3<f32>) -> f32 {
    let l = vol_local(b, x);
    let head = p.vol[b + 4u];
    var f = 1.0;
    if head.z > 0.0 {
        var reach = max(abs(l.x), max(abs(l.y), abs(l.z)));
        if head.y < 1.5 {
            reach = length(l);
        }
        let s = clamp((1.0 - reach) / head.z, 0.0, 1.0);
        f = s * s * (3.0 - 2.0 * s);
    }
    let noise = p.vol[b + 5u];
    if noise.x > 0.0 {
        let q = l * noise.y + p.vol[b + 6u].xyz;
        var sum = 0.0;
        var amp = 0.5;
        var freq = 1.0;
        var norm = 0.0;
        for (var i = 0u; i < u32(noise.z); i++) {
            sum += amp * value_noise(q * freq);
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        f *= clamp(1.0 + 4.0 * noise.x * (sum / norm - 0.5), 0.0, head.w);
    }
    return f;
}

// The length of the ray `o + t d` (`d` unit, `t` in `0..reach`) inside volume `i`, as the
// interval `(t_in, t_out)`; an empty one (`t_out <= t_in`) when the ray misses it.
fn vol_span(i: u32, o: vec3<f32>, d: vec3<f32>, reach: f32) -> vec2<f32> {
    let b = VOL_STRIDE * i;
    let r0 = p.vol[b];
    let r1 = p.vol[b + 1u];
    let r2 = p.vol[b + 2u];
    let ol = vec3<f32>(dot(r0.xyz, o) + r0.w, dot(r1.xyz, o) + r1.w, dot(r2.xyz, o) + r2.w);
    let dl = vec3<f32>(dot(r0.xyz, d), dot(r1.xyz, d), dot(r2.xyz, d));
    var t_in = 0.0;
    var t_out = reach;
    if p.vol[b + 4u].y < 1.5 {
        let a = dot(dl, dl);
        let h = dot(ol, dl);
        let disc = h * h - a * (dot(ol, ol) - 1.0);
        if disc <= 0.0 || a < 1e-20 {
            return vec2<f32>(0.0);
        }
        let s = sqrt(disc);
        t_in = max(t_in, (-h - s) / a);
        t_out = min(t_out, (-h + s) / a);
    } else {
        for (var k = 0; k < 3; k++) {
            if abs(dl[k]) < 1e-12 {
                if abs(ol[k]) > 1.0 {
                    return vec2<f32>(0.0);
                }
                continue;
            }
            let ta = (-1.0 - ol[k]) / dl[k];
            let tb = (1.0 - ol[k]) / dl[k];
            t_in = max(t_in, min(ta, tb));
            t_out = min(t_out, max(ta, tb));
        }
    }
    return vec2<f32>(t_in, t_out);
}

// Share of the light that survives the volumes along a shadow ray of length `reach`.
fn vol_transmittance(o: vec3<f32>, d: vec3<f32>, reach: f32) -> f32 {
    var kept = 1.0;
    for (var i = 0u; i < u32(p.vols.x); i++) {
        let b = VOL_STRIDE * i;
        let span = vol_span(i, o, d, reach);
        if !vol_hetero(b) {
            kept = kept * exp(-p.vol[b + 4u].x * max(span.y - span.x, 0.0));
            continue;
        }
        if span.y <= span.x {
            continue;
        }
        let head = p.vol[b + 4u];
        var t = span.x;
        for (var k = 0; k < VOL_STEPS; k++) {
            t += -log(1.0 - rnd()) / (head.x * head.w);
            if t >= span.y {
                break;
            }
            kept = kept * (1.0 - vol_factor(b, o + d * t) / head.w);
        }
        if kept < 1e-3 {
            return 0.0;
        }
    }
    return kept;
}

// The nearest scattering event of the volumes before `reach` along the ray: `x` = its
// distance, `y` = the volume (as a float), or `x` < 0 when none scatters. Sets nothing.
fn vol_event(o: vec3<f32>, d: vec3<f32>, reach: f32) -> vec2<f32> {
    var best = reach;
    var who = -1.0;
    for (var i = 0u; i < u32(p.vols.x); i++) {
        let span = vol_span(i, o, d, best);
        if span.y <= span.x {
            continue;
        }
        let b = VOL_STRIDE * i;
        let head = p.vol[b + 4u];
        if !vol_hetero(b) {
            let tau = -log(1.0 - rnd());
            if tau < head.x * (span.y - span.x) {
                best = span.x + tau / head.x;
                who = f32(i);
            }
            continue;
        }
        var t = span.x;
        for (var k = 0; k < VOL_STEPS; k++) {
            t += -log(1.0 - rnd()) / (head.x * head.w);
            if t >= span.y {
                break;
            }
            if rnd() * head.w < vol_factor(b, o + d * t) || k == VOL_STEPS - 1 {
                best = t;
                who = f32(i);
                break;
            }
        }
    }
    return vec2<f32>(select(-1.0, best, who >= 0.0), who);
}

// Makes volume `i` the medium of the event being lit.
fn vol_medium(i: u32) {
    let c = p.vol[VOL_STRIDE * i + 3u];
    med_rgb = c.rgb;
    med_g = c.w;
}
