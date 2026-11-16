// Lens and film effects. Same bindings as `composite.wgsl`: `p` = parameters, `src_a` = the
// image, `src_b` = a second image where the node needs one, `dst` = output.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var src_a: texture_2d<f32>;
@group(0) @binding(2) var src_b: texture_2d<f32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;

// p.a.x = stops lost at the corners, p.a.y = where the fall-off starts (0 centre, 1 corner).
@compute @workgroup_size(8, 8)
fn vignette(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    let half = 0.5 * vec2<f32>(textureDimensions(dst));
    let d = length(vec2<f32>(id.xy) + vec2<f32>(0.5) - half) / length(half);
    let w = smoothstep(clamp(p.a.y, 0.0, 0.999), 1.0, d);
    textureStore(dst, id.xy, vec4<f32>(c.rgb * exp2(-p.a.x * w), c.a));
}

// One channel of `src_a` at a position in pixels (bilinear; the edge goes on outside).
fn fetch(pos: vec2<f32>, channel: u32) -> f32 {
    let dims = vec2<i32>(textureDimensions(src_a));
    let q = pos - vec2<f32>(0.5);
    let base = floor(q);
    let f = q - base;
    let i0 = vec2<i32>(base);
    var sum = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k & 1, k >> 1);
        let i = clamp(i0 + o, vec2<i32>(0), dims - vec2<i32>(1));
        let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        sum += w * textureLoad(src_a, vec2<u32>(i), 0)[channel];
    }
    return sum;
}

// p.a.x = shift of red (out) and blue (in) as a share of the distance from the centre.
@compute @workgroup_size(8, 8)
fn aberration(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let here = vec2<f32>(id.xy) + vec2<f32>(0.5);
    let off = (here - 0.5 * vec2<f32>(textureDimensions(dst))) * p.a.x;
    let c = textureLoad(src_a, id.xy, 0);
    let r = fetch(here - off, 0u);
    let b = fetch(here + off, 2u);
    textureStore(dst, id.xy, vec4<f32>(r, c.g, b, c.a));
}

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

// A number in [0, 1) from a grain cell and a seed.
fn noise(cell: vec2<u32>, seed: u32) -> f32 {
    return f32(pcg(cell.x + pcg(cell.y + pcg(seed))) >> 8u) / 16777216.0;
}

// p.a.x = amount (peak variation), p.a.y = grain size in pixels, p.a.z = seed.
// The same number is used for the three channels: the grain is grey, not coloured.
@compute @workgroup_size(8, 8)
fn grain(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    let cell = vec2<u32>(floor(vec2<f32>(id.xy) / max(p.a.y, 1.0)));
    let seed = u32(p.a.z);
    // Two uniform numbers make a triangular one in [-1, 1): fewer extremes than a single one.
    let n = noise(cell, seed) + noise(cell, seed ^ 2654435769u) - 1.0;
    textureStore(dst, id.xy, vec4<f32>(c.rgb * (1.0 + p.a.x * n), c.a));
}

// A Gaussian blur along p.a.xy (a unit direction) of standard deviation p.a.z pixels; the edge
// goes on outside the image.
@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let dims = vec2<i32>(textureDimensions(src_a));
    let sigma = max(p.a.z, 0.05);
    let reach = i32(ceil(3.0 * sigma));
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var k = -reach; k <= reach; k++) {
        let w = exp(-0.5 * f32(k * k) / (sigma * sigma));
        let at = clamp(vec2<i32>(id.xy) + vec2<i32>(p.a.xy) * k, vec2<i32>(0), dims - vec2<i32>(1));
        sum += w * textureLoad(src_a, vec2<u32>(at), 0).rgb;
        total += w;
    }
    textureStore(dst, id.xy, vec4<f32>(sum / total, 0.0));
}

// Unsharp mask: `src_a` = the image, `src_b` = its blurred copy, p.a.x = amount.
@compute @workgroup_size(8, 8)
fn sharpen(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    let b = textureLoad(src_b, id.xy, 0).rgb;
    textureStore(dst, id.xy, vec4<f32>(max(c.rgb + p.a.x * (c.rgb - b), vec3<f32>(0.0)), c.a));
}
