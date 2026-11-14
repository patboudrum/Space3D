// Temporal anti-aliasing: a full-screen pass that blends the finished scene (drawn with the
// projection shifted by a sub-pixel jitter, see `taa.rs`) with the previous resolved image.
// Prepended with viewport_common.wgsl. Every pixel is reprojected from its depth: the
// camera-relative position is rebuilt, moved by the eye's displacement since the last frame and
// projected with the last frame's matrix. The history is clamped to the colours of the 3 x 3
// neighbourhood in the new image, so what changed (a disocclusion, a moved object) is replaced
// instead of smeared. Colours are blended in a square-root space, where an edge between a dark
// and a bright pixel does not flicker. Two outputs: the picture, and the history for next time.
//   taa.delta = xyz = eye now minus eye then (world units), w = share of the history kept

struct Taa {
    prev_view_proj: mat4x4<f32>, // unjittered, camera-relative to the previous eye
    delta: vec4<f32>,
}

@group(1) @binding(0) var scene_tex: texture_2d<f32>;
@group(1) @binding(1) var history_tex: texture_2d<f32>;
@group(1) @binding(2) var depth_tex: texture_depth_2d;
@group(1) @binding(3) var history_samp: sampler;
@group(1) @binding(4) var<uniform> taa: Taa;

struct TaaOut {
    @location(0) color: vec4<f32>,
    @location(1) history: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn encode(c: vec3<f32>) -> vec3<f32> {
    return sqrt(max(c, vec3<f32>(0.0)));
}

// The history at `uv`, with a Catmull-Rom filter (five bilinear taps) instead of a plain bilinear
// one: resampling a moving picture every frame would otherwise blur it more each time.
fn history_at(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(history_tex));
    let pos = uv * size;
    let centre = floor(pos - 0.5) + 0.5;
    let f = pos - centre;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t0 = (centre - 1.0) / size;
    let t3 = (centre + 2.0) / size;
    let t12 = (centre + w2 / w12) / size;
    let a = textureSampleLevel(history_tex, history_samp, vec2<f32>(t12.x, t0.y), 0.0).rgb * (w12.x * w0.y);
    let b = textureSampleLevel(history_tex, history_samp, vec2<f32>(t0.x, t12.y), 0.0).rgb * (w0.x * w12.y);
    let c = textureSampleLevel(history_tex, history_samp, t12, 0.0).rgb * (w12.x * w12.y);
    let d = textureSampleLevel(history_tex, history_samp, vec2<f32>(t3.x, t12.y), 0.0).rgb * (w3.x * w12.y);
    let e = textureSampleLevel(history_tex, history_samp, vec2<f32>(t12.x, t3.y), 0.0).rgb * (w12.x * w3.y);
    let total = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return (a + b + c + d + e) / total;
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> TaaOut {
    let size = vec2<i32>(textureDimensions(scene_tex));
    let px = vec2<i32>(frag.xy);
    let centre = textureLoad(scene_tex, px, 0);
    let c = encode(centre.rgb);

    // Colour box and nearest depth (reversed Z: larger is nearer) of the neighbourhood. The
    // nearest depth moves an edge with its foreground.
    var lo = c;
    var hi = c;
    var depth = 0.0;
    let own = textureLoad(depth_tex, px, 0);
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let q = clamp(px + vec2<i32>(dx, dy), vec2<i32>(0), size - vec2<i32>(1));
            let s = encode(textureLoad(scene_tex, q, 0).rgb);
            lo = min(lo, s);
            hi = max(hi, s);
            depth = max(depth, textureLoad(depth_tex, q, 0));
        }
    }

    // On a surface that slopes (a floor near the horizon) the neighbours are a little nearer:
    // the pixel's own depth is the right one. Only a real step, an edge, takes the nearest.
    if depth < own * 1.25 && own > 0.0 {
        depth = own;
    }

    // Where this point was in the previous image.
    let ndc = vec2<f32>(
        (f32(px.x) + 0.5) * g.screen.x - 1.0,
        1.0 - (f32(px.y) + 0.5) * g.screen.y,
    );
    let dir = g.forward.xyz + g.right.xyz * (ndc.x * g.right.w) + g.up.xyz * (ndc.y * g.up.w);
    // The sky has no depth: it is far enough that the eye's move does not shift it.
    let rel = dir * select(1.0e7, g.forward.w / max(depth, 1e-20), depth > 0.0);
    let prev = taa.prev_view_proj * vec4<f32>(rel + taa.delta.xyz, 1.0);
    let uv = vec2<f32>(prev.x / prev.w * 0.5 + 0.5, 0.5 - prev.y / prev.w * 0.5);
    let seen = prev.w > 0.0 && all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));

    var out_c = c;
    if seen && taa.delta.w > 0.0 {
        let past = history_at(uv);
        // The faster the point moved, the less the blurred history is trusted (a still picture
        // keeps all of it, a fast orbit about a quarter).
        let moved_px = length((uv - frag.xy / vec2<f32>(size)) * vec2<f32>(size));
        let keep = taa.delta.w * (1.0 - 0.75 * smoothstep(0.5, 6.0, moved_px));
        out_c = mix(c, clamp(past, lo, hi), keep);
    }
    var o: TaaOut;
    o.color = vec4<f32>(out_c * out_c, centre.a);
    o.history = vec4<f32>(out_c, 1.0);
    return o;
}
