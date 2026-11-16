// Glare passes (bloom, streaks). Same bindings as `composite.wgsl`: `p` = parameters,
// `src_a` / `src_b` = inputs, `dst` = output.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var src_a: texture_2d<f32>;
@group(0) @binding(2) var src_b: texture_2d<f32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;

// p.a.x = threshold. Keeps what is brighter than it, with a soft knee just below.
@compute @workgroup_size(8, 8)
fn threshold(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    let t = max(p.a.x, 0.0);
    let knee = 0.5 * t;
    let peak = max(c.r, max(c.g, c.b));
    let soft = clamp(peak - t + knee, 0.0, 2.0 * knee);
    let kept = max(soft * soft / (4.0 * knee + 1e-5), peak - t);
    textureStore(dst, id.xy, vec4<f32>(c.rgb * (kept / max(peak, 1e-5)), 0.0));
}

// The colour of `src_a` at a position in pixels (bilinear; black outside the image).
fn fetch(pos: vec2<f32>) -> vec3<f32> {
    let dims = vec2<i32>(textureDimensions(src_a));
    let q = pos - vec2<f32>(0.5);
    let base = floor(q);
    let f = q - base;
    let i0 = vec2<i32>(base);
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k & 1, k >> 1);
        let i = i0 + o;
        if any(i < vec2<i32>(0)) || any(i >= dims) { continue; }
        let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        sum += w * textureLoad(src_a, vec2<u32>(i), 0).rgb;
    }
    return sum;
}

// Five taps along a direction, `p.a.w` being the offset (in taps) of the first one: -2 for a
// symmetric blur, 0 for one that only looks ahead. p.a.xy = distance between taps in pixels (with
// the direction); p.a.z = decay length in pixels (exponential fall-off) or 0 (all taps equal).
@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let here = vec2<f32>(id.xy) + vec2<f32>(0.5);
    let step_len = length(p.a.xy);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 5; i++) {
        let k = f32(i) + p.a.w;
        var w = 1.0;
        if p.a.z > 0.0 { w = exp(-abs(k) * step_len / p.a.z); }
        sum += w * fetch(here + k * p.a.xy);
        total += w;
    }
    textureStore(dst, id.xy, vec4<f32>(sum / total, 0.0));
}

// Adds the glow (`src_b`) to the image (`src_a`). p.a.x = intensity, p.b.xyz = colour.
@compute @workgroup_size(8, 8)
fn glare_add(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    let g = textureLoad(src_b, id.xy, 0).rgb;
    textureStore(dst, id.xy, vec4<f32>(c.rgb + p.a.x * p.b.xyz * g, c.a));
}
