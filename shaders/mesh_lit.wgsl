// Simple lit mesh (placeholder material): hemisphere ambient + one directional light.

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var o: VsOut;
    o.pos = g.view_proj * vec4<f32>(g.cube.xyz + in.pos * g.cube.w, 1.0);
    o.normal = in.normal;
    return o;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let l = normalize(g.light.xyz);
    let diffuse = max(dot(n, l), 0.0);
    let ambient = mix(vec3<f32>(0.018, 0.021, 0.030), vec3<f32>(0.075, 0.088, 0.120), n.y * 0.5 + 0.5);
    let albedo = vec3<f32>(0.34, 0.40, 0.53);
    let rgb = albedo * (ambient + diffuse * vec3<f32>(1.0, 0.95, 0.88) * 1.0);
    return vec4<f32>(rgb, 1.0);
}
