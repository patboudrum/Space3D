// Masks and blending. Same bindings as `composite.wgsl` plus `mask` (binding 4, a third image
// the blend reads as its mask): `p` = parameters, `src_a` / `src_b` = images, `dst` = output.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var src_a: texture_2d<f32>;
@group(0) @binding(2) var src_b: texture_2d<f32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var mask: texture_2d<f32>;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The base `a` and the layer `b` combined by `mode` (0 mix, 1 add, 2 multiply, 3 screen,
// 4 subtract, 5 difference, 6 darken, 7 lighten, 8 overlay, 9 soft light).
fn blend_rgb(a: vec3<f32>, b: vec3<f32>, mode: u32) -> vec3<f32> {
    let one = vec3<f32>(1.0);
    let zero = vec3<f32>(0.0);
    // Overlay and soft light work on `0..1`; the base's light beyond 1 is added back unchanged.
    let ca = clamp(a, zero, one);
    let cb = clamp(b, zero, one);
    let excess = max(a - one, zero);
    switch mode {
        case 1u: { return a + b; }
        case 2u: { return a * b; }
        case 3u: { return one - (one - a) * (one - cb); }
        case 4u: { return max(a - b, zero); }
        case 5u: { return abs(a - b); }
        case 6u: { return min(a, b); }
        case 7u: { return max(a, b); }
        case 8u: {
            let dark = 2.0 * ca * cb;
            let light = one - 2.0 * (one - ca) * (one - cb);
            return select(light, dark, ca < vec3<f32>(0.5)) + excess;
        }
        case 9u: { return (one - 2.0 * cb) * ca * ca + 2.0 * cb * ca + excess; }
        default: { return b; }
    }
}

// p.a.x = factor, p.a.y = mode, p.a.z = 1 when a mask is connected (its luminance scales the
// factor pixel by pixel; without one the blend applies everywhere).
@compute @workgroup_size(8, 8)
fn blend(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let a = textureLoad(src_a, id.xy, 0);
    let b = textureLoad(src_b, id.xy, 0);
    var weight = p.a.x;
    if p.a.z > 0.5 {
        weight = weight * clamp(luma(textureLoad(mask, id.xy, 0).rgb), 0.0, 1.0);
    }
    let blended = blend_rgb(a.rgb, b.rgb, u32(p.a.y));
    textureStore(dst, id.xy, vec4<f32>(mix(a.rgb, blended, weight), mix(a.a, b.a, weight)));
}

// The identifier at a pixel (one byte per colour channel, red the lowest).
fn id_at(at: vec2<u32>) -> u32 {
    let c = clamp(textureLoad(src_a, at, 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let k = vec3<u32>(c * 255.0 + vec3<f32>(0.5));
    return k.x | (k.y << 8u) | (k.z << 16u);
}

// Mask of one object: p.a.x = identifier, p.a.y = softness in pixels, p.a.z = 1 to invert.
// An unconnected input reads black, which is the identifier 0 (no object).
// Soft edges: the share of the pixels around, weighted by a tent that reaches `softness + 1`
// pixels, that show the object (0 softness: only the pixel itself).
@compute @workgroup_size(8, 8)
fn id_mask(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    // Exact: identifiers have 24 bits, a float counts integers up to 2^24 (`+ 0.5` would round
    // to even above 2^23).
    let wanted = u32(p.a.x);
    let dims = vec2<i32>(textureDimensions(dst));
    let reach = i32(ceil(p.a.y));
    var sum = 0.0;
    var total = 0.0;
    for (var dy = -reach; dy <= reach; dy++) {
        for (var dx = -reach; dx <= reach; dx++) {
            let at = vec2<i32>(id.xy) + vec2<i32>(dx, dy);
            if any(at < vec2<i32>(0)) || any(at >= dims) { continue; }
            let w = max(0.0, 1.0 - length(vec2<f32>(f32(dx), f32(dy))) / (p.a.y + 1.0));
            if w <= 0.0 { continue; }
            total += w;
            if id_at(vec2<u32>(at)) == wanted { sum += w; }
        }
    }
    var m = sum / max(total, 1.0e-12);
    if p.a.z > 0.5 { m = 1.0 - m; }
    textureStore(dst, id.xy, vec4<f32>(m, m, m, 1.0));
}
