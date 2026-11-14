// Ambient occlusion: a full-screen pass that darkens the finished scene where surfaces meet
// (creases, contacts), multiplying the image by a visibility in 0..1. Prepended with
// viewport_common.wgsl. It reads only the scene depth: positions are rebuilt in view space
// (x right, y up, z along the view axis) and the normal comes from the depth of the neighbours.
//
// Alchemy-style estimate: around each pixel the pass looks at points of the depth buffer on a
// few rotated directions, evenly out to the radius. A point `v` away from the surface (normal
// `n`) hides a share `max(dot(n, v / |v|) - BIAS, 0)` of the sky above it, fading out to zero at
// the world radius. A flat surface scores 0 against itself (the bias absorbs depth noise), a
// concave corner scores high. Sky pixels (cleared depth 0) and anything off screen never occlude.
//   g.ao0 = x = on, y = radius (scene units, worked out on the CPU), z = intensity, w = quality
// Quality q = 1..3 takes `2 + 2q` directions of `3 + q` steps. The noise that turns the banding
// into grain is the same interleaved gradient noise as the fog's.

@group(3) @binding(0) var scene_depth: texture_depth_2d;

const MAX_RADIUS_PX: f32 = 96.0;
const MIN_RADIUS_PX: f32 = 1.5;
// Tolerance on the cosine against the normal: below it a point is level with the surface.
const BIAS: f32 = 0.12;
// How much the mean occlusion darkens the pixel before the intensity exponent.
const GAIN: f32 = 4.0;
const TAU: f32 = 6.2831853;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// The view-space point seen by pixel `px`; `w` is 1, or 0 for the sky and off screen.
fn view_point(px: vec2<i32>, size: vec2<i32>) -> vec4<f32> {
    if any(px < vec2<i32>(0)) || any(px >= size) {
        return vec4<f32>(0.0);
    }
    let depth = textureLoad(scene_depth, px, 0);
    if depth <= 0.0 {
        return vec4<f32>(0.0);
    }
    let z = g.forward.w / depth;
    let ndc = full_ndc(vec2<f32>(
        (f32(px.x) + 0.5) * g.screen.x - 1.0,
        1.0 - (f32(px.y) + 0.5) * g.screen.y,
    ));
    return vec4<f32>(ndc.x * g.right.w * z, ndc.y * g.up.w * z, z, 1.0);
}

// The step from `c` to the nearer (in depth) of two neighbours, zero if neither exists.
fn edge(c: vec4<f32>, a: vec4<f32>, b: vec4<f32>) -> vec3<f32> {
    if a.w > 0.0 && (b.w == 0.0 || abs(a.z - c.z) < abs(b.z - c.z)) {
        return a.xyz - c.xyz;
    }
    if b.w > 0.0 {
        return c.xyz - b.xyz;
    }
    return vec3<f32>(0.0);
}

fn pixel_noise(frag: vec2<f32>) -> f32 {
    // With TAA the pattern moves from frame to frame (golden ratio steps), so the accumulation
    // averages the grain away; the frame counter is 0 otherwise and the pattern is fixed.
    let base = fract(52.9829189 * fract(dot(frag + g.win1.xy, vec2<f32>(0.06711056, 0.00583715))));
    return fract(base + g.post0.z * 0.61803399);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    if g.ao0.x < 0.5 {
        discard;
    }
    let size = vec2<i32>(textureDimensions(scene_depth));
    let px = vec2<i32>(frag.xy);
    let c = view_point(px, size);
    if c.w == 0.0 {
        discard;
    }
    // Screen y grows downwards: the pixel above is `y - 1`, and it is "up" in view space.
    let dx = edge(c, view_point(px + vec2<i32>(1, 0), size), view_point(px - vec2<i32>(1, 0), size));
    let dy = edge(c, view_point(px - vec2<i32>(0, 1), size), view_point(px + vec2<i32>(0, 1), size));
    let cross_n = cross(dx, dy);
    if dot(cross_n, cross_n) < 1e-24 {
        discard;
    }
    var n = normalize(cross_n);
    if dot(n, c.xyz) > 0.0 {
        n = -n;
    }

    let radius = g.ao0.y;
    let radius_px = min(radius / (g.screen.y * g.win0.y * g.up.w * c.z), MAX_RADIUS_PX);
    if radius_px < MIN_RADIUS_PX {
        discard;
    }
    let quality = u32(g.ao0.w);
    let directions = 2u + 2u * quality;
    let steps = 3u + quality;
    let angle0 = pixel_noise(frag.xy);
    let jitter = fract(angle0 * 7.31);
    var occlusion = 0.0;
    for (var d = 0u; d < directions; d = d + 1u) {
        let a = (f32(d) + angle0) / f32(directions) * TAU;
        let dir = vec2<f32>(cos(a), sin(a));
        for (var s = 0u; s < steps; s = s + 1u) {
            let t = (f32(s) + jitter) / f32(steps);
            let offset = radius_px * (0.08 + 0.92 * t) + 1.0;
            let p = view_point(px + vec2<i32>(round(dir * offset)), size);
            if p.w == 0.0 {
                continue;
            }
            let v = p.xyz - c.xyz;
            let dist2 = dot(v, v);
            if dist2 < 1e-12 {
                continue;
            }
            let fade = clamp(1.0 - dist2 / (radius * radius), 0.0, 1.0);
            occlusion = occlusion + max(dot(n, v * inverseSqrt(dist2)) - BIAS, 0.0) * fade;
        }
    }
    let visibility = clamp(1.0 - GAIN * occlusion / f32(directions * steps), 0.0, 1.0);
    let shade = exp2(g.ao0.z * log2(max(visibility, 1e-4)));
    return vec4<f32>(vec3<f32>(shade), 1.0);
}
