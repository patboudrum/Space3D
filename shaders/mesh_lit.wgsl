// Scene meshes: hemisphere ambient + one directional light, flat shading, selection tint,
// highlighted face, and an inflated-hull outline pass for the selected object.

struct Object {
    model: mat4x4<f32>, // local -> camera-relative world
    nrm0: vec4<f32>,    // normal matrix columns
    nrm1: vec4<f32>,
    nrm2: vec4<f32>,
    params: vec4<f32>,  // x = selected (0/1), y = highlighted face (-1 = none), z = open surface (0/1)
}

@group(1) @binding(0) var<uniform> obj: Object;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) hull: vec3<f32>,
    @location(3) face: u32,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) @interpolate(flat) face: u32,
}

fn world_normal(n: vec3<f32>) -> vec3<f32> {
    return mat3x3<f32>(obj.nrm0.xyz, obj.nrm1.xyz, obj.nrm2.xyz) * n;
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var o: VsOut;
    o.pos = g.view_proj * (obj.model * vec4<f32>(in.pos, 1.0));
    o.normal = world_normal(in.normal);
    o.face = in.face;
    return o;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Open meshes (planes) are seen from behind too: light the side that faces the viewer.
    let n = normalize(select(-in.normal, in.normal, front));
    let l = normalize(g.light.xyz);
    let diffuse = max(dot(n, l), 0.0);
    let ambient = mix(vec3<f32>(0.018, 0.021, 0.030), vec3<f32>(0.075, 0.088, 0.120), n.y * 0.5 + 0.5);
    var albedo = vec3<f32>(0.34, 0.40, 0.53);
    if obj.params.x > 0.5 {
        albedo = mix(albedo, vec3<f32>(0.80, 0.52, 0.28), 0.18);
    }
    var rgb = albedo * (ambient + diffuse * vec3<f32>(1.0, 0.95, 0.88));
    if i32(in.face) == i32(obj.params.y) {
        rgb = mix(rgb, vec3<f32>(1.0, 0.55, 0.12), 0.75);
    }
    return vec4<f32>(rgb, 1.0);
}

// Outline: the mesh pushed outwards by a constant number of pixels along the smooth hull
// direction and slightly away from the camera, drawn flat. On closed meshes only back faces are
// kept; on open ones (planes) every face is, and the depth push hides the part under the object.
// Either way only what sticks out of the silhouette survives the depth test.
@vertex
fn vs_outline(in: VsIn) -> @builtin(position) vec4<f32> {
    var clip = g.view_proj * (obj.model * vec4<f32>(in.pos, 1.0));
    let dir = (g.view_proj * vec4<f32>(world_normal(in.hull), 0.0)).xy;
    let len = length(dir);
    if len > 1e-6 {
        clip = vec4<f32>(clip.xy + dir / len * g.screen.xy * g.screen.z * clip.w, clip.zw);
    }
    clip.z = clip.z * 0.9995;
    return clip;
}

@fragment
fn fs_outline(@builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if front && obj.params.z < 0.5 {
        discard;
    }
    return vec4<f32>(1.0, 0.62, 0.18, 1.0);
}
