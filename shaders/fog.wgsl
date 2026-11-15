// Fog: a full-screen pass blended over the finished scene (premultiplied alpha). Prepended with
// viewport_common.wgsl. Reads the scene depth to know how far each pixel is; the sky (cleared
// depth 0) is infinitely far and gets the fog scaled by `sky`.
//
// The density is `sigma(y) = sigma_eye * exp(-(y - eye_y) / height)`: along a ray that climbs by
// `dir.y` per unit of length the optical depth has the closed form
//   tau = sigma_eye * (1 - exp(-k t)) / k,   k = dir.y / height
// mirrored on the CPU by `FogParams::optical_depth`. The light that survives is exp(-tau); the
// light the fog adds is its colour (plus a glow towards the key light) times the share it hides.
//   g.fog0 = rgb colour, w = glow
//   g.fog1 = x = density at the eye (worked out in f64 on the CPU), y = 1 / height, z = sky, w = on
//   g.fog2 = x = rays, the share of the glow that the shadows of the key light block,
//            y = noise amount (0 = plain fog), z = 1 / noise cell size, w = noise octaves
//   g.fog3 = xyz = noise coordinates of the camera, w = largest noise factor
//
// Patchy haze: the density is multiplied by a noise factor (`fog_factor`, mirror of
// `FogNoise::factor`). The closed form above holds for the plain density only, so the ray is cut
// in `NOISE_STEPS` segments, each worth its closed-form optical depth times the factor at a
// jittered point of it (the jitter turns the banding into grain, like the light shafts). Past the
// distance where the plain fog has hidden `NOISE_REACH` optical depths the rest of the ray counts
// with the mean factor, 1: that is what keeps the sky's infinite ray finite.
//
// Light shafts: the glow is the light the haze scatters towards the eye. Without shadows every
// bit of haze on the ray glows, and the total is `hidden` = 1 - T(t). With shadows the ray is cut
// in `RAY_STEPS` segments (denser near the eye), each contributes the share of the light it
// hides, T(start) - T(end), times how much key light reaches a jittered point of it; the haze
// beyond the last cascade counts as lit. `rays` blends the two, so 0 gives the plain glow.

@group(1) @binding(1) var shadow_map: texture_depth_2d_array;
@group(1) @binding(2) var shadow_sampler: sampler_comparison;
@group(3) @binding(0) var scene_depth: texture_depth_2d;

const MAX_EXPONENT: f32 = 60.0;
const SKY_DISTANCE: f32 = 1e18;
// Henyey-Greenstein asymmetry of the glow (forward scattering), see `fog_phase`.
const GLOW_G: f32 = 0.55;
const RAY_STEPS: u32 = 32u;
const NOISE_STEPS: u32 = 20u;
const NOISE_REACH: f32 = 6.0;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// Unit direction of the camera ray through the pixel at `frag` (framebuffer coordinates).
fn fog_ray(frag: vec2<f32>) -> vec3<f32> {
    let ndc = full_ndc(vec2<f32>(frag.x * g.screen.x - 1.0, 1.0 - frag.y * g.screen.y));
    return normalize(g.forward.xyz + g.right.xyz * (ndc.x * g.right.w) + g.up.xyz * (ndc.y * g.up.w));
}

// Optical depth of a ray of length `t` that climbs by `dy` per unit of length.
fn fog_optical_depth(dy: f32, t: f32) -> f32 {
    let start = g.fog1.x;
    let k = dy * g.fog1.y;
    var x = 0.0;
    if k != 0.0 {
        x = clamp(k * t, -MAX_EXPONENT, MAX_EXPONENT);
    }
    if abs(x) < 1e-3 {
        return start * t * (1.0 - 0.5 * x);
    }
    return start * (1.0 - exp(-x)) / k;
}

// The noise factor at the camera-relative position `x` (`FogNoise::factor`), `0..=fog3.w`.
fn fog_factor(x: vec3<f32>) -> f32 {
    let q = x * g.fog2.z + g.fog3.xyz;
    var sum = 0.0;
    var amp = 0.5;
    var freq = 1.0;
    var norm = 0.0;
    for (var i = 0u; i < u32(g.fog2.w); i++) {
        sum += amp * value_noise(q * freq);
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    return clamp(1.0 + 4.0 * g.fog2.y * (sum / norm - 0.5), 0.0, g.fog3.w);
}

// Length of the ray, up to `t`, over which the noise is sampled: a surface that hides at most
// `NOISE_REACH` optical depths is sampled all the way; otherwise (and for the sky, whose ray
// never ends) it stops where the plain fog has hidden `NOISE_REACH` of them, or 98 % of what
// the ray will ever hide. `total` is the plain optical depth of the whole ray, `> 0`.
fn noise_reach(dy: f32, t: f32, total: f32) -> f32 {
    if total <= NOISE_REACH && t < SKY_DISTANCE * 0.5 {
        return t;
    }
    let goal = min(NOISE_REACH, 0.98 * total);
    let start = g.fog1.x;
    let k = dy * g.fog1.y;
    if abs(k) < 1e-9 {
        return min(t, goal / start);
    }
    let room = 1.0 - goal * k / start;
    if room <= 0.0 {
        return t;
    }
    return min(t, -log(room) / k);
}

// Optical depth of the ray with the density noise: the plain depth of each segment times the
// noise at a jittered point of it. `total` is the plain depth of the whole ray.
fn fog_noisy_depth(dir: vec3<f32>, t: f32, total: f32, frag: vec2<f32>) -> f32 {
    let reach = noise_reach(dir.y, t, total);
    let jitter = pixel_noise(frag);
    var tau = 0.0;
    var before = 0.0;
    var seg_start = 0.0;
    for (var i = 0u; i < NOISE_STEPS; i = i + 1u) {
        let end = f32(i + 1u) / f32(NOISE_STEPS);
        let seg_end = reach * end * end;
        let depth = fog_optical_depth(dir.y, seg_end);
        let at = mix(seg_start, seg_end, jitter);
        tau = tau + (depth - before) * fog_factor(dir * at);
        before = depth;
        seg_start = seg_end;
    }
    return tau + max(total - before, 0.0);
}

// Henyey-Greenstein phase function, scaled so its average over the sphere is 1: the glow keeps
// the fog's overall brightness and only moves it towards the light.
fn fog_phase(cos_angle: f32) -> f32 {
    let g2 = GLOW_G * GLOW_G;
    return (1.0 - g2) / pow(1.0 + g2 - 2.0 * GLOW_G * cos_angle, 1.5);
}

// Share of the key light that reaches the point `rel` (camera-relative) of the haze, `z` along
// the view axis: one tap of the cascade (the comparison sampler filters 2 x 2), faded out and
// weakened like `key_shadow` of mesh_lit.wgsl. 1 = lit, also outside the maps.
fn shaft_light(rel: vec3<f32>, z: f32) -> f32 {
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

// Interleaved gradient noise, 0..1: a different offset of the samples at each pixel turns the
// banding of the few steps into fine grain.
fn pixel_noise(frag: vec2<f32>) -> f32 {
    // With TAA the pattern moves from frame to frame (golden ratio steps), so the accumulation
    // averages the grain away; the frame counter is 0 otherwise and the pattern is fixed.
    let base = fract(52.9829189 * fract(dot(frag + g.win1.xy, vec2<f32>(0.06711056, 0.00583715))));
    return fract(base + g.post0.z * 0.61803399);
}

// The share of the haze on the ray, `0..=hidden`, that the key light reaches. `t` is the length
// of the ray, `scale` the share of the fog that counts (the sky's), `hidden` = 1 - T(t).
fn lit_haze(dir: vec3<f32>, t: f32, scale: f32, hidden: f32, frag: vec2<f32>) -> f32 {
    let count = u32(g.shadow1.x);
    let along = max(dot(dir, g.forward.xyz), 1e-3);
    let reach = min(t, g.shadow_splits[count - 1u] / along);
    let jitter = pixel_noise(frag);
    var lit = 0.0;
    var before = 1.0;
    for (var i = 0u; i < RAY_STEPS; i = i + 1u) {
        let end = f32(i + 1u) / f32(RAY_STEPS);
        let transmitted = exp(-min(fog_optical_depth(dir.y, reach * end * end) * scale, 80.0));
        let at = (f32(i) + jitter) / f32(RAY_STEPS);
        let s = reach * at * at;
        lit = lit + (before - transmitted) * shaft_light(dir * s, s * along);
        before = transmitted;
    }
    // Beyond the last cascade, and the haze up to the surface, nothing blocks the light.
    return lit + max(before - (1.0 - hidden), 0.0);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    if g.fog1.w < 0.5 {
        discard;
    }
    let dir = fog_ray(frag.xy);
    let depth = textureLoad(scene_depth, vec2<i32>(frag.xy), 0);
    var t = SKY_DISTANCE;
    var scale = g.fog1.z;
    if depth > 0.0 {
        t = g.forward.w / (depth * dot(dir, g.forward.xyz));
        scale = 1.0;
    }
    let plain = fog_optical_depth(dir.y, t);
    var tau = plain * scale;
    var hidden = 1.0 - exp(-min(tau, 80.0));
    if hidden <= 0.0 {
        discard;
    }
    // The share of the plain haze that the noise lets through, for the light shafts below.
    let plain_hidden = hidden;
    if g.fog2.y > 0.0 {
        tau = fog_noisy_depth(dir, t, plain, frag.xy) * scale;
        hidden = 1.0 - exp(-min(tau, 80.0));
    }
    let l = normalize(g.light.xyz);
    var glowing = hidden;
    if g.fog2.x > 0.0 && g.shadow0.x > 0.5 {
        // The shafts follow the plain haze (their steps do not sample the noise): they are
        // scaled to the hidden share the clouds leave.
        let shafts = lit_haze(dir, t, scale, plain_hidden, frag.xy) * (hidden / plain_hidden);
        glowing = mix(hidden, shafts, g.fog2.x);
    }
    let glow = g.key_color.rgb * (g.fog0.w * fog_phase(dot(dir, l)));
    return vec4<f32>(g.fog0.rgb * hidden + glow * glowing, hidden);
}
