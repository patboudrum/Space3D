// Material layers of the path tracer: what the surface looks like at a hit once the checker, the
// procedural hull (`hull.wgsl`) and the emission map (`emission.wgsl`) have had their say. Joined
// with `noise.wgsl` and `pathtrace.wgsl` (the `Tri` / `Material` layouts live in the latter).
//
// The patterns are the viewport's own, on the same triplanar UVs (object-local units). The
// viewport takes screen derivatives for anti-aliasing; a tracer has none, so the footprint of
// the pixel at the hit (`cone` of the camera ray, widened by the length of the path) stands in
// for them. The emission pattern is evaluated sharp: the pixel's jittered samples average it.

// A surface as the lighting sees it (metallic / roughness model + clear coat); same fields as
// the viewport's `Pbr`, which `hull.wgsl` and `emission.wgsl` read and write.
struct Pbr {
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    specular: f32, // dielectric F0 = 0.08 * specular
    coat: f32,
    coat_roughness: f32,
}

// UV of the point of a triangle with weights `b1` (of e1) and `b2` (of e2).
fn tri_uv(t: Tri, b1: f32, b2: f32) -> vec2<f32> {
    let a = t.uv0.xy;
    return a + (t.uv0.zw - a) * b1 + (t.uv1 - a) * b2;
}

// A unit vector packed in 32 bits (octahedral map, 16 bits per axis; `normals.rs::encode`).
fn oct_decode(code: u32) -> vec3<f32> {
    let f = vec2<f32>(f32(code & 0xffffu), f32(code >> 16u)) * (2.0 / 65535.0) - vec2<f32>(1.0);
    var n = vec3<f32>(f.x, f.y, 1.0 - abs(f.x) - abs(f.y));
    let fold = max(-n.z, 0.0);
    n.x = n.x + select(fold, -fold, n.x >= 0.0);
    n.y = n.y + select(fold, -fold, n.y >= 0.0);
    return normalize(n);
}

// Weights of e1 and e2 of the point where the ray (o, d) crosses the triangle.
fn hit_bary(t: Tri, o: vec3<f32>, d: vec3<f32>) -> vec2<f32> {
    let pv = cross(d, t.e2);
    let s = (o - t.v0.xyz) / dot(t.e1.xyz, pv);
    return vec2<f32>(dot(s, pv), dot(d, cross(s, t.e1.xyz)));
}

// Emitted radiance at a point of a triangle: the material's, through its emission map.
fn emitted_at(m: Material, t: Tri, b1: f32, b2: f32) -> vec3<f32> {
    if emission_active(m) {
        let e = emission_cell(m, tri_uv(t, b1, b2), vec2<f32>(0.0), vec2<f32>(0.0));
        return m.emission.rgb * e.mask;
    }
    return m.emission.rgb;
}

struct Layered {
    pbr: Pbr,
    normal: vec3<f32>,  // the shading normal (bent by the hull's grooves)
    emission: vec3<f32>,
}

// `n`: unit normal facing the ray; `footprint`: world-space size of a pixel at the hit;
// `cos_v`: |n . d| (a grazing view stretches the footprint).
fn layers(m: Material, t: Tri, bary: vec2<f32>, n_in: vec3<f32>, footprint: f32, cos_v: f32) -> Layered {
    let uv = tri_uv(t, bary.x, bary.y);
    var s = Pbr(m.base.rgb, m.base.w, clamp(m.emission.w, 0.05, 1.0), m.extra.x, m.extra.y, m.extra.z);
    var n = n_in;
    if m.hull1.w > 0.5 && u32(m.hull1.w) <= textureNumLayers(base_maps) {
        // The base colour picture: UV `v` runs up, the image's first row is its top; sRGB
        // is decoded by the texture. No mips: the pixel's own samples do the filtering.
        let st = uv * m.emap1.w;
        let texel = textureSampleLevel(base_maps, base_map_sampler, vec2<f32>(st.x, 1.0 - st.y), u32(m.hull1.w) - 1u, 0.0);
        s.albedo = s.albedo * texel.rgb;
    }
    if m.extra.w > 0.0 {
        // Test checkerboard on the triplanar UVs: every other cell is darker.
        let cell = vec2<i32>(floor(uv * m.extra.w));
        s.albedo = s.albedo * select(1.0, 0.4, ((cell.x + cell.y) & 1) == 1);
    }
    if hull_active(m) {
        let a = t.uv0.xy;
        let d1 = t.uv0.zw - a;
        let d2 = t.uv1 - a;
        let det = d1.x * d2.y - d2.x * d1.y;
        let area = length(cross(t.e1.xyz, t.e2));
        // UV units per world unit, stretched at grazing angles; never finer than a tenth of a
        // panel line, so the grooves' normals stay smooth enough to differentiate.
        let per_world = sqrt(abs(det) / max(area, 1e-20));
        let f = max(footprint * per_world / max(cos_v, 0.15), 0.1 * m.hull0.z * m.hull0.y);
        // World-space change of the position with u and v: the frame the bump is bent in.
        var p_u = vec3<f32>(0.0);
        var p_v = vec3<f32>(0.0);
        if abs(det) > 1e-20 {
            p_u = (t.e1.xyz * d2.y - t.e2 * d1.y) / det;
            p_v = (t.e2 * d1.x - t.e1.xyz * d2.x) / det;
        }
        let h = hull_apply(m, s, n, uv, p_u * f, p_v * f, vec2<f32>(f, 0.0), vec2<f32>(0.0, f));
        s = h.surface;
        n = h.normal;
    }
    var emitted = m.emission.rgb;
    if emission_active(m) {
        let e = emission_cell(m, uv, vec2<f32>(0.0), vec2<f32>(0.0));
        s = emission_glass(s, e.glass);
        emitted = emitted * e.mask;
    }
    return Layered(s, n, emitted);
}
