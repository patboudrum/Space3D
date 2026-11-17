// 3D colour lookup table (`.cube`). Bindings as `composite.wgsl` plus the table at 4:
// `p.a.xyz` = domain min, `p.a.w` = strength, `p.b.xyz` = domain max, `src_a` = the image,
// `lut` = the table (x = red, y = green, z = blue), `dst` = output.
//
// Like the other grading nodes, the table sees display values (linear light, gamma 2.2).
// Above the top of the domain the image goes on with slope 1, so HDR light is kept.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var src_a: texture_2d<f32>;
@group(0) @binding(2) var src_b: texture_2d<f32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var lut: texture_3d<f32>;

const GAMMA: f32 = 2.2;

fn texel(i: vec3<u32>) -> vec3<f32> { return textureLoad(lut, i, 0).rgb; }

// Trilinear interpolation of the table at `t` in 0..1 on every axis (done by hand: the
// table is an unfilterable-bound texture, and the result is the same on every device).
fn sample_lut(t: vec3<f32>) -> vec3<f32> {
    let n = textureDimensions(lut);
    let at = clamp(t, vec3<f32>(0.0), vec3<f32>(1.0)) * vec3<f32>(n - vec3<u32>(1u));
    let i = min(vec3<u32>(floor(at)), n - vec3<u32>(2u));
    let f = at - vec3<f32>(i);
    let x00 = mix(texel(i), texel(i + vec3<u32>(1u, 0u, 0u)), f.x);
    let x10 = mix(texel(i + vec3<u32>(0u, 1u, 0u)), texel(i + vec3<u32>(1u, 1u, 0u)), f.x);
    let x01 = mix(texel(i + vec3<u32>(0u, 0u, 1u)), texel(i + vec3<u32>(1u, 0u, 1u)), f.x);
    let x11 = mix(texel(i + vec3<u32>(0u, 1u, 1u)), texel(i + vec3<u32>(1u, 1u, 1u)), f.x);
    return mix(mix(x00, x10, f.y), mix(x01, x11, f.y), f.z);
}

@compute @workgroup_size(8, 8)
fn apply_lut(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    let x = pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / GAMMA));
    let t = (x - p.a.xyz) / (p.b.xyz - p.a.xyz);
    let graded = sample_lut(t) + max(x - p.b.xyz, vec3<f32>(0.0));
    let y = mix(x, graded, p.a.w);
    textureStore(dst, id.xy, vec4<f32>(pow(max(y, vec3<f32>(0.0)), vec3<f32>(GAMMA)), c.a));
}
