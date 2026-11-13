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

@group(3) @binding(0) var scene_depth: texture_depth_2d;

const MAX_EXPONENT: f32 = 60.0;
const SKY_DISTANCE: f32 = 1e18;
// Henyey-Greenstein asymmetry of the glow (forward scattering), see `fog_phase`.
const GLOW_G: f32 = 0.55;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// Unit direction of the camera ray through the pixel at `frag` (framebuffer coordinates).
fn fog_ray(frag: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(frag.x * g.screen.x - 1.0, 1.0 - frag.y * g.screen.y);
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

// Henyey-Greenstein phase function, scaled so its average over the sphere is 1: the glow keeps
// the fog's overall brightness and only moves it towards the light.
fn fog_phase(cos_angle: f32) -> f32 {
    let g2 = GLOW_G * GLOW_G;
    return (1.0 - g2) / pow(1.0 + g2 - 2.0 * GLOW_G * cos_angle, 1.5);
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
    let tau = fog_optical_depth(dir.y, t) * scale;
    let hidden = 1.0 - exp(-min(tau, 80.0));
    if hidden <= 0.0 {
        discard;
    }
    let l = normalize(g.light.xyz);
    let glow = g.key_color.rgb * (g.fog0.w * fog_phase(dot(dir, l)));
    return vec4<f32>((g.fog0.rgb + glow) * hidden, hidden);
}
