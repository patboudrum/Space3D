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
// function, and by the mean ambient light: what it scatters is its albedo times that light times
// the share it hides; what it absorbs darkens what is behind.
//
// With the shadows on (`g.shadow0.x`) the light is worked out *per step* instead (`vl_shaded`):
// the key light reaching the step is cut by the cascaded shadow map (what the objects cast on the
// haze) and by the haze itself between the step and the light (`vl_self_shadow`, the optical
// depth of `VL_SELF_STEPS` samples along the light's ray). The scene lamps cast nothing here.

@group(1) @binding(0) var<uniform> vol: array<vec4<f32>, 7>;
@group(2) @binding(1) var shadow_map: texture_depth_2d_array;
@group(2) @binding(2) var shadow_sampler: sampler_comparison;
@group(3) @binding(0) var scene_depth: texture_depth_2d;

const VL_SKY_DISTANCE: f32 = 1e18;
const VL_STEPS: u32 = 32u;
const VL_SELF_STEPS: u32 = 4u;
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

// The interval `(t_in, t_out)` of the ray from the camera-relative point `o` along `d` inside the
// shape, clipped to `0..reach`; empty (`t_out <= t_in`) when it misses.
fn vl_span(o: vec3<f32>, d: vec3<f32>, reach: f32) -> vec2<f32> {
    let ol = vl_local(o);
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

// Share of the key light that reaches the point `rel` (camera-relative), `z` along the view
// axis: one tap of the cascade, faded out and weakened like `shaft_light` of fog.wgsl (which this
// repeats, the two shaders binding the maps in different groups). 1 = lit, also outside the maps.
fn vl_key_lit(rel: vec3<f32>, z: f32) -> f32 {
    let count = u32(g.shadow1.x);
    let last = g.shadow_splits[count - 1u];
    if z > last {
        return 1.0;
    }
    var ci = 0u;
    while ci + 1u < count && z > g.shadow_splits[ci] {
        ci = ci + 1u;
    }
    let clip = g.cascades[ci] * vec4<f32>(rel, 1.0);
    let uv = vec2<f32>(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1.0;
    }
    let reference = clip.z + g.shadow_texel[ci] * (g.shadow0.w + 1.0) / g.shadow_range[ci];
    let lit = textureSampleCompareLevel(shadow_map, shadow_sampler, uv, ci, reference);
    let fade = smoothstep(g.shadow1.z * last, last, z);
    return mix(1.0, mix(lit, 1.0, fade), g.shadow0.y);
}

// Share of the key light (direction `l`) that the haze lets through to the point `x` inside it:
// `exp(-optical depth)` from `x` to where the light's ray leaves the shape.
fn vl_self_shadow(x: vec3<f32>, l: vec3<f32>, jitter: f32) -> f32 {
    let span = vl_span(x, l, VL_SKY_DISTANCE);
    let length_out = max(span.y - span.x, 0.0);
    var tau = vol[4].x * length_out;
    if vol[4].z > 0.0 || vol[5].x > 0.0 {
        let dt = length_out / f32(VL_SELF_STEPS);
        var sum = 0.0;
        for (var k = 0u; k < VL_SELF_STEPS; k = k + 1u) {
            sum += vl_factor(x + l * (span.x + (f32(k) + jitter) * dt));
        }
        tau = vol[4].x * sum * dt;
    }
    return exp(-min(tau, VL_MAX_EXPONENT));
}

// The haze with its shadows: the ray is cut into `VL_STEPS` segments, each scatters the light
// that reaches it (key light cut by the objects' shadows and the haze's own, plus the ambient
// light) in proportion to the share of the ray it hides, and dims what is behind it.
fn vl_shaded(dir: vec3<f32>, span: vec2<f32>, frag: vec2<f32>) -> vec4<f32> {
    let dt = (span.y - span.x) / f32(VL_STEPS);
    let jitter = vl_jitter(frag);
    let l = normalize(g.light.xyz);
    let key = g.key_color.rgb * vl_phase(dot(dir, l), vol[3].w);
    let ambient = 0.5 * (g.ambient_down.rgb + g.ambient_up.rgb);
    let varies = vol[4].z > 0.0 || vol[5].x > 0.0;
    let along = dot(dir, g.forward.xyz);
    var trans = 1.0;
    var scattered = vec3<f32>(0.0);
    for (var i = 0u; i < VL_STEPS; i = i + 1u) {
        let t = span.x + (f32(i) + jitter) * dt;
        let x = dir * t;
        var f = 1.0;
        if varies {
            f = vl_factor(x);
        }
        if f <= 0.0 {
            continue;
        }
        let kept = exp(-min(vol[4].x * f * dt, VL_MAX_EXPONENT));
        let inside = mix(1.0, vl_self_shadow(x, l, fract(jitter + 0.5)), g.shadow0.y);
        let light = key * (vl_key_lit(x, t * along) * inside) + ambient;
        scattered += trans * (1.0 - kept) * light;
        trans *= kept;
    }
    return vec4<f32>(vol[3].rgb * scattered, 1.0 - trans);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let dir = vl_ray(frag.xy);
    let depth = textureLoad(scene_depth, vec2<i32>(frag.xy), 0);
    var reach = VL_SKY_DISTANCE;
    if depth > 0.0 {
        reach = g.forward.w / (depth * dot(dir, g.forward.xyz));
    }
    let span = vl_span(vec3<f32>(0.0), dir, reach);
    let length_in = span.y - span.x;
    if length_in <= 0.0 {
        discard;
    }
    if g.shadow0.x > 0.5 {
        let shaded = vl_shaded(dir, span, frag.xy);
        if shaded.a <= 0.0 {
            discard;
        }
        return shaded;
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
