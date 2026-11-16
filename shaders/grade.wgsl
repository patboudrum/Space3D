// Colour grading. Same bindings as `composite.wgsl`: `p` = parameters, `src_a` = the image,
// `src_b` = a lookup table where the node needs one, `dst` = output.
//
// Grading works on display values (linear light encoded with gamma 2.2), as a curve editor does.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var src_a: texture_2d<f32>;
@group(0) @binding(2) var src_b: texture_2d<f32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;

const GAMMA: f32 = 2.2;

fn encode(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / GAMMA)); }
fn decode(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3<f32>(0.0)), vec3<f32>(GAMMA)); }

// Rec. 709 luminance of a linear colour.
fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The table (`src_b`: one row, entry i = the curve of red, green, blue at i / (n - 1)) at a
// display value `x`, linearly interpolated. Above 1 the curve goes on with slope 1, so that a
// bright (HDR) value still rises and the identity stays exactly the identity.
fn lookup(x: f32, channel: u32) -> f32 {
    let n = textureDimensions(src_b).x;
    let at = clamp(x, 0.0, 1.0) * f32(n - 1u);
    let i = min(u32(floor(at)), n - 2u);
    let f = at - f32(i);
    let v0 = textureLoad(src_b, vec2<u32>(i, 0u), 0)[channel];
    let v1 = textureLoad(src_b, vec2<u32>(i + 1u, 0u), 0)[channel];
    let y = mix(v0, v1, f);
    return y + max(x - 1.0, 0.0);
}

@compute @workgroup_size(8, 8)
fn curves(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    let x = encode(c.rgb);
    let y = vec3<f32>(lookup(x.r, 0u), lookup(x.g, 1u), lookup(x.b, 2u));
    textureStore(dst, id.xy, vec4<f32>(decode(y), c.a));
}

// p.a.xyz = shadow gain, p.b.xyz = highlight gain (each averaging 1, so that the brightness
// holds), p.a.w = balance, p.b.w = strength.
@compute @workgroup_size(8, 8)
fn split_tone(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    let l = pow(max(luma(c.rgb), 0.0), 1.0 / GAMMA);
    let pivot = 0.5 + 0.5 * clamp(p.a.w, -1.0, 1.0);
    let high = smoothstep(pivot - 0.35, pivot + 0.35, l);
    let gain = mix(p.a.xyz, p.b.xyz, high);
    textureStore(dst, id.xy, vec4<f32>(c.rgb * mix(vec3<f32>(1.0), gain, p.b.w), c.a));
}
