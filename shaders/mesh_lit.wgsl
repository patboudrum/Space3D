// Scene meshes: hemisphere ambient + one directional light (both from the world's sky), PBR (GGX,
// Smith, Schlick, sky reflection, clear coat), flat shading, per-object / per-face materials,
// procedural hull layers (hull.wgsl), emission maps (emission.wgsl), selection tint, highlighted face, and an inflated-hull
// outline pass for the selected object.

struct Object {
    model: mat4x4<f32>, // local -> camera-relative world
    nrm0: vec4<f32>,    // normal matrix columns
    nrm1: vec4<f32>,
    nrm2: vec4<f32>,
    params: vec4<f32>,  // x = selected (0/1), y = highlighted face (-1 = none), z = open surface (0/1), w = eye altitude above the node's sphere
    slots: vec4<u32>,   // x = material index, y = offset in `face_materials`, z = its length
    planet0: vec4<f32>, // x = planet kind (0 = not a planet), yzw = seed offset
    planet1: vec4<f32>, // x = scale, y = relief, z = coverage, w = polar caps
    pal0: vec4<f32>,    // planet palette (rgb)
    pal1: vec4<f32>,
    pal2: vec4<f32>,
    planet2: vec4<f32>, // x = clouds, y = atmosphere, z = city lights, w = atmosphere shell radius / planet radius
    atmo: vec4<f32>,    // rgb = atmosphere colour
    ring0: vec4<f32>,   // x = ring opacity (0 = no ring), y = inner radius, z = outer radius (planet radii)
    ring1: vec4<f32>,   // rgb = ring colour
}

struct Material {
    base: vec4<f32>,     // rgb = base colour, w = metallic
    emission: vec4<f32>, // rgb = emitted colour, w = strength
    params: vec4<f32>,   // x = roughness, y = UV scale, z = checker (0/1), w = specular level
    coat: vec4<f32>,     // x = clear coat strength, y = clear coat roughness
    hull0: vec4<f32>,    // procedural hull: x = plates, y = plate size, z = line width, w = variation
    hull1: vec4<f32>,    // x = wear, y = dirt, z = seed
    emap0: vec4<f32>,    // emission map: x = pattern (0 = uniform), y = cell size, z = aspect, w = fill
    emap1: vec4<f32>,    // x = lit fraction, y = variation, z = seed
}

@group(1) @binding(0) var<uniform> obj: Object;
// Palette: entry 0 is the default material. `face_materials` holds, for objects that paint
// faces differently, one palette index per face.
@group(2) @binding(0) var<storage, read> materials: array<Material>;
@group(2) @binding(1) var<storage, read> face_materials: array<u32>;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) hull: vec3<f32>,
    @location(3) face: u32,
    @location(4) uv: vec2<f32>,
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) @interpolate(flat) face: u32,
    @location(2) uv: vec2<f32>,
    @location(3) rel: vec3<f32>, // camera-relative world position
}

fn world_normal(n: vec3<f32>) -> vec3<f32> {
    return mat3x3<f32>(obj.nrm0.xyz, obj.nrm1.xyz, obj.nrm2.xyz) * n;
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var o: VsOut;
    let rel = obj.model * vec4<f32>(in.pos, 1.0);
    o.pos = g.view_proj * rel;
    o.normal = world_normal(in.normal);
    o.face = in.face;
    o.uv = in.uv;
    o.rel = rel.xyz;
    return o;
}

// Instanced draw: the model matrix comes per instance (three rows, camera-relative) instead of
// the object block, which still supplies materials and flags.
struct InstIn {
    @location(5) row0: vec4<f32>,
    @location(6) row1: vec4<f32>,
    @location(7) row2: vec4<f32>,
}

@vertex
fn vs_instanced(in: VsIn, inst: InstIn) -> VsOut {
    var o: VsOut;
    let p = vec4<f32>(in.pos, 1.0);
    let rel = vec3<f32>(dot(inst.row0, p), dot(inst.row1, p), dot(inst.row2, p));
    // Normal matrix = inverse transpose of the linear part = cofactor matrix / determinant.
    let c0 = vec3<f32>(inst.row0.x, inst.row1.x, inst.row2.x);
    let c1 = vec3<f32>(inst.row0.y, inst.row1.y, inst.row2.y);
    let c2 = vec3<f32>(inst.row0.z, inst.row1.z, inst.row2.z);
    let cof = cross(c1, c2) * in.normal.x + cross(c2, c0) * in.normal.y + cross(c0, c1) * in.normal.z;
    o.pos = g.view_proj * vec4<f32>(rel, 1.0);
    o.normal = cof * sign(dot(c0, cross(c1, c2)));
    o.face = in.face;
    o.uv = in.uv;
    o.rel = rel;
    return o;
}

fn material_of_face(face: u32) -> Material {
    var index = obj.slots.x;
    if face < obj.slots.z {
        index = face_materials[obj.slots.y + face];
    }
    if index >= arrayLength(&materials) {
        index = 0u;
    }
    return materials[index];
}

const PI: f32 = 3.14159265;

// A surface as the lighting sees it (metallic / roughness model + clear coat).
struct Pbr {
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    specular: f32,       // dielectric F0 = 0.08 * specular
    coat: f32,
    coat_roughness: f32,
}

fn plain_surface(albedo: vec3<f32>, metallic: f32, roughness: f32) -> Pbr {
    return Pbr(albedo, metallic, roughness, 0.5, 0.0, 0.1);
}

// GGX normal distribution (alpha = roughness^2).
fn d_ggx(ndh: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d);
}

// Height-correlated Smith visibility, already divided by 4 * n.l * n.v.
fn v_smith(ndl: f32, ndv: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    let gv = ndl * sqrt(ndv * ndv * (1.0 - a2) + a2);
    let gl = ndv * sqrt(ndl * ndl * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-4);
}

fn fresnel(f0: vec3<f32>, vdh: f32) -> vec3<f32> {
    let f = pow(1.0 - vdh, 5.0);
    return f0 + (vec3<f32>(1.0) - f0) * f;
}

// Split-sum environment BRDF, analytic fit (Karis): scale and bias applied to F0.
fn env_brdf(ndv: f32, roughness: f32) -> vec2<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
    return vec2<f32>(-1.04, 1.04) * a004 + r.zw;
}

// What the sky sends from direction `r` to a surface of this roughness: the hemisphere
// gradient, with a sharper horizon the smoother the surface.
fn environment(r: vec3<f32>, roughness: f32) -> vec3<f32> {
    let t = r.y * 0.5 + 0.5;
    let sharp = smoothstep(0.47, 0.53, t);
    return mix(g.ambient_down.rgb, g.ambient_up.rgb, mix(sharp, t, roughness));
}

// Physically based shading with the sky's ambient and key light, shared by meshes and planets.
// Light colours follow the Lambert convention of the sky (no 1/pi), hence the `PI` on the
// specular lobes.
fn shade_pbr(n: vec3<f32>, s: Pbr, rel: vec3<f32>) -> vec3<f32> {
    let l = normalize(g.light.xyz);
    let v = normalize(-rel);
    let ndv = max(dot(n, v), 1e-3);
    let ndl = max(dot(n, l), 0.0);
    let h = normalize(l + v);
    let ndh = max(dot(n, h), 0.0);
    let vdh = max(dot(v, h), 0.0);
    let light = g.key_color.rgb;
    let roughness = clamp(s.roughness, 0.05, 1.0);
    let alpha = roughness * roughness;

    let f0 = mix(vec3<f32>(0.08 * s.specular), s.albedo, s.metallic);
    let diffuse_color = s.albedo * (1.0 - s.metallic);
    let eb = env_brdf(ndv, roughness);
    let spec_albedo = f0 * eb.x + eb.y;

    // Base layer: energy-conserving diffuse, GGX highlight, reflected sky.
    let ambient = mix(g.ambient_down.rgb, g.ambient_up.rgb, n.y * 0.5 + 0.5);
    let diffuse = diffuse_color * (vec3<f32>(1.0) - spec_albedo) * (ambient + ndl * light);
    let highlight = d_ggx(ndh, alpha) * v_smith(ndl, ndv, alpha) * fresnel(f0, vdh) * ndl * PI;
    let reflected = environment(reflect(-v, n), roughness) * spec_albedo;
    var base = diffuse + reflected + highlight * light;

    // Clear coat: a second dielectric layer (F0 = 4 %) that also dims what is below it.
    if s.coat > 0.0 {
        let c_rough = clamp(s.coat_roughness, 0.03, 1.0);
        let c_alpha = c_rough * c_rough;
        let fc = s.coat * (0.04 + 0.96 * pow(1.0 - vdh, 5.0));
        let c_highlight = d_ggx(ndh, c_alpha) * (0.25 / max(vdh * vdh, 1e-3)) * fc * ndl * PI;
        let c_eb = env_brdf(ndv, c_rough);
        let c_reflected = environment(reflect(-v, n), c_rough) * s.coat * (0.04 * c_eb.x + c_eb.y);
        base = base * (1.0 - fc) + c_highlight * light + c_reflected;
    }
    return base;
}

fn shade(n: vec3<f32>, albedo: vec3<f32>, metallic: f32, roughness: f32, rel: vec3<f32>) -> vec3<f32> {
    return shade_pbr(n, plain_surface(albedo, metallic, roughness), rel);
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Open meshes (planes) are seen from behind too: light the side that faces the viewer.
    var n = normalize(select(-in.normal, in.normal, front));
    // Derivatives for the hull shader, taken here where control flow is uniform.
    let dpx = dpdx(in.rel);
    let dpy = dpdy(in.rel);
    let dux = dpdx(in.uv);
    let duy = dpdy(in.uv);
    let m = material_of_face(in.face);
    let metallic = clamp(m.base.w, 0.0, 1.0);
    let roughness = clamp(m.params.x, 0.05, 1.0);

    var albedo = m.base.rgb;
    if m.params.z > 0.5 {
        // Test checkerboard on the triplanar UVs: every other cell is darker.
        let cell = vec2<i32>(floor(in.uv * m.params.y));
        albedo = albedo * select(1.0, 0.4, ((cell.x + cell.y) & 1) == 1);
    }
    if obj.params.x > 0.5 {
        albedo = mix(albedo, vec3<f32>(0.80, 0.52, 0.28), 0.18);
    }

    var surface = Pbr(albedo, metallic, roughness, m.params.w, m.coat.x, m.coat.y);
    if hull_active(m) {
        let h = hull_apply(m, surface, n, in.uv, dpx, dpy, dux, duy);
        surface = h.surface;
        n = h.normal;
    }
    var emitted = m.emission.rgb * m.emission.w;
    if emission_active(m) {
        let e = emission_cell(m, in.uv, dux, duy);
        surface = emission_glass(surface, e.glass);
        emitted = emitted * e.mask;
    }
    var rgb = shade_pbr(n, surface, in.rel) + emission_soft(emitted);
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
