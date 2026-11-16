// Compositor nodes: one compute pass per node. Every pass reads up to two images (`src_a`,
// `src_b`) and writes `dst`; `p.a` / `p.b` carry the node's parameters.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var src_a: texture_2d<f32>;
@group(0) @binding(2) var src_b: texture_2d<f32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;

// Rec. 709 luminance of a linear colour.
fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// p.a.x = exposure change in stops.
@compute @workgroup_size(8, 8)
fn exposure(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    textureStore(dst, id.xy, vec4<f32>(c.rgb * exp2(p.a.x), c.a));
}

// p.a.x = saturation (0 grey, 1 unchanged).
@compute @workgroup_size(8, 8)
fn saturation(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    textureStore(dst, id.xy, vec4<f32>(mix(vec3<f32>(luma(c.rgb)), c.rgb, p.a.x), c.a));
}

// p.a.x = factor, p.a.y = mode (0 mix, 1 add, 2 multiply, 3 screen).
@compute @workgroup_size(8, 8)
fn blend(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let a = textureLoad(src_a, id.xy, 0);
    let b = textureLoad(src_b, id.xy, 0);
    var blended = b.rgb;
    let mode = u32(p.a.y);
    if mode == 1u {
        blended = a.rgb + b.rgb;
    } else if mode == 2u {
        blended = a.rgb * b.rgb;
    } else if mode == 3u {
        blended = vec3<f32>(1.0) - (vec3<f32>(1.0) - a.rgb) * (vec3<f32>(1.0) - clamp(b.rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
    }
    textureStore(dst, id.xy, vec4<f32>(mix(a.rgb, blended, p.a.x), mix(a.a, b.a, p.a.x)));
}
