// Local volumes of haze: one full-screen draw per volume, blended over the finished scene
// (premultiplied alpha), far to near. Prepended with viewport_common.wgsl and noise.wgsl; reads
// the scene depth to stop the ray at the first surface.
//
// The volume is tested in its own space: the 3x4 matrix of the record maps a camera-relative
// position to the local space and is applied to the ray *without* normalising the direction, so
// the parameter `t` is a length in world units in both spaces (as in pathtrace_volumes.wgsl,
// which this mirrors). The ray crosses the unit sphere or cube over `[t_in, t_out]`, clipped to
// the surface behind which it stops.
//
//   vol[0..3] = rows of the camera-relative-to-local matrix (xyz = row, w = translation)
//   vol[3]    = rgb = albedo, w = Henyey-Greenstein asymmetry g
//   vol[4]    = x = density, y = shape (1 sphere, 2 cube), z = soft edge, w = largest noise factor
//   vol[5]    = x = noise amount (0 = none), y = noise cells per local unit, z = octaves
//   vol[6]    = xyz = noise offset (cells)
//
// A plain volume hides `1 - exp(-density * length)`. With a soft edge or a noise the density is
// `density * factor(x)` (`vl_factor`, mirror of `VolumeParams::factor`) and the optical depth is
// summed over `VL_STEPS` segments, each sampled at a jittered point (the jitter turns the banding
// into grain, which the TAA averages). The haze is lit by the key light, through its phase
// function, and by the mean ambient light, with no shadow: what it scatters is its albedo times
// that light times the share it hides; what it absorbs darkens what is behind.

@group(1) @binding(0) var<uniform> vol: array<vec4<f32>, 7>;
@group(3) @binding(0) var scene_depth: texture_depth_2d;

const VL_SKY_DISTANCE: f32 = 1e18;
const VL_STEPS: u32 = 32u;
const VL_MAX_EXPONENT: f32 = 80.0;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// Unit direction of the camera ray through the pixel at `frag` (framebuffer coordinates).
fn vl_ray(frag: vec2<f32>) -> vec3<f32> {
    let ndc = full_ndc(vec2<f32>(frag.x * g.screen.x - 1.0, 1.0 - frag.y * g.screen.y));
    return normalize(g.forward.xyz + g.right.xyz * (ndc.x * g.right.w) + g.up.xyz * (ndc.y * g.up.w));
}

// The camera-relative position `x` in the volume's local space.
fn vl_local(x: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(vol[0].xyz, x) + vol[0].w,
        dot(vol[1].xyz, x) + vol[1].w,
        dot(vol[2].xyz, x) + vol[2].w,
    );
}

// The density multiplier at the camera-relative position `x`: the soft edge's smoothstep times
// the noise, `0..=vol[4].w`.
fn vl_factor(x: vec3<f32>) -> f32 {
    let l = vl_local(x);
    var f = 1.0;
    if vol[4].z > 0.0 {
        var reach = max(abs(l.x), max(abs(l.y), abs(l.z)));
        if vol[4].y < 1.5 {
            reach = length(l);
        }
        let s = clamp((1.0 - reach) / vol[4].z, 0.0, 1.0);
        f = s * s * (3.0 - 2.0 * s);
    }
    if vol[5].x > 0.0 {
        let q = l * vol[5].y + vol[6].xyz;
        var sum = 0.0;
        var amp = 0.5;
        var freq = 1.0;
        var norm = 0.0;
        for (var i = 0u; i < u32(vol[5].z); i++) {
            sum += amp * value_noise(q * freq);
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        f *= clamp(1.0 + 4.0 * vol[5].x * (sum / norm - 0.5), 0.0, vol[4].w);
    }
    return f;
}

// The interval `(t_in, t_out)` of the ray `d` (from the camera) inside the shape, clipped to
// `0..reach`; empty (`t_out <= t_in`) when it misses.
fn vl_span(d: vec3<f32>, reach: f32) -> vec2<f32> {
    let ol = vec3<f32>(vol[0].w, vol[1].w, vol[2].w);
    let dl = vec3<f32>(dot(vol[0].xyz, d), dot(vol[1].xyz, d), dot(vol[2].xyz, d));
    var t_in = 0.0;
    var t_out = reach;
    if vol[4].y < 1.5 {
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

// Henyey-Greenstein phase function, scaled so its average over the sphere is 1 (the light keeps
// the medium's overall brightness and is only moved towards the key light).
fn vl_phase(cos_angle: f32, asym: f32) -> f32 {
    let g2 = asym * asym;
    return (1.0 - g2) / pow(1.0 + g2 - 2.0 * asym * cos_angle, 1.5);
}

// Interleaved gradient noise, 0..1, moved from frame to frame with the TAA's frame counter.
fn vl_jitter(frag: vec2<f32>) -> f32 {
    let base = fract(52.9829189 * fract(dot(frag + g.win1.xy, vec2<f32>(0.06711056, 0.00583715))));
    return fract(base + g.post0.z * 0.61803399);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let dir = vl_ray(frag.xy);
    let depth = textureLoad(scene_depth, vec2<i32>(frag.xy), 0);
    var reach = VL_SKY_DISTANCE;
    if depth > 0.0 {
        reach = g.forward.w / (depth * dot(dir, g.forward.xyz));
    }
    let span = vl_span(dir, reach);
    let length_in = span.y - span.x;
    if length_in <= 0.0 {
        discard;
    }
    var tau = vol[4].x * length_in;
    if vol[4].z > 0.0 || vol[5].x > 0.0 {
        let dt = length_in / f32(VL_STEPS);
        let jitter = vl_jitter(frag.xy);
        var sum = 0.0;
        for (var i = 0u; i < VL_STEPS; i = i + 1u) {
            sum += vl_factor(dir * (span.x + (f32(i) + jitter) * dt));
        }
        tau = vol[4].x * sum * dt;
    }
    let hidden = 1.0 - exp(-min(tau, VL_MAX_EXPONENT));
    if hidden <= 0.0 {
        discard;
    }
    let l = normalize(g.light.xyz);
    let ambient = 0.5 * (g.ambient_down.rgb + g.ambient_up.rgb);
    let light = g.key_color.rgb * vl_phase(dot(dir, l), vol[3].w) + ambient;
    return vec4<f32>(vol[3].rgb * light * hidden, hidden);
}
