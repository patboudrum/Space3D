// A gradient generated from nothing. Same bindings as `composite.wgsl`; no image is read.
// p.a.x = shape (0 linear, 1 radial), p.a.y = 1 for a grey mask instead of colours,
// p.a.z = 1 to flip the ramp, p.a.w = length in pixels (linear: the ramp's whole length;
// radial: the radius)
// p.b.xy = centre as a share of the image size, p.b.zw = direction of increase in pixels
// (unit vector, y down)
// p.c.xyz = linear colour at the start of the ramp, p.d.xyz = linear colour at its end.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    d: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn gradient(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec2<f32>(textureDimensions(dst));
    if any(vec2<f32>(id.xy) >= dims) { return; }
    let at = vec2<f32>(id.xy) + vec2<f32>(0.5);
    let offset = at - p.b.xy * dims;
    let reach = max(p.a.w, 1.0e-6);
    var t: f32;
    if p.a.x > 0.5 {
        t = length(offset) / reach;
    } else {
        t = 0.5 + dot(offset, p.b.zw) / reach;
    }
    t = clamp(t, 0.0, 1.0);
    if p.a.z > 0.5 { t = 1.0 - t; }
    if p.a.y > 0.5 {
        textureStore(dst, id.xy, vec4<f32>(t, t, t, 1.0));
    } else {
        textureStore(dst, id.xy, vec4<f32>(mix(p.c.xyz, p.d.xyz, t), 1.0));
    }
}
