// Scene meshes: hemisphere ambient + one directional light (both from the world's sky), PBR (GGX,
// Smith, Schlick, sky reflection, clear coat), flat shading, per-object / per-face materials,
// procedural hull layers (hull.wgsl), emission maps (emission.wgsl), selection tint, highlighted face, and an inflated-hull
// outline pass for the selected object.

struct Object {
    model: mat4x4<f32>, // local -> camera-relative world
    nrm0: vec4<f32>,    // normal matrix columns
    nrm1: vec4<f32>,
    nrm2: vec4<f32>,
    params: vec4<f32>,  // x = selected (0/1), y = offset in `face_materials` of the highlighted faces' bit sets (-1 = none: word count, then the words, for the selected faces then again for their mirror images), z = open surface (0/1), w = eye altitude above the node's sphere / ellipsoid, in its unit space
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
    halo: vec4<f32>,    // planets: xyz = direction towards the light that lights it, w = tangent of the light's apparent radius (0 xyz = the world's key light)
}

// The light a planet is lit by (its terminator, ring, halo and the eclipses on the halo): the first
// light of the scene, seen from the planet (see `halo_light.rs`), else the world's key light.
fn body_light() -> vec3<f32> {
    if dot(obj.halo.xyz, obj.halo.xyz) < 0.25 {
        return normalize(g.light.xyz);
    }
    return normalize(obj.halo.xyz);
}

// Tangent of that light's apparent radius: the blur of the edge of a shadow it casts is that times
// the distance. The world's key light is a Sun (half a degree across).
fn body_light_radius() -> f32 {
    if dot(obj.halo.xyz, obj.halo.xyz) < 0.25 {
        return 0.0047;
    }
    return obj.halo.w;
}

struct Material {
    base: vec4<f32>,     // rgb = base colour, w = metallic
    emission: vec4<f32>, // rgb = emitted colour, w = strength
    params: vec4<f32>,   // x = roughness, y = UV scale, z = checker (0/1), w = specular level
    coat: vec4<f32>,     // x = clear coat strength, y = clear coat roughness, z = base colour map layer + 1 (0 = none)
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
// Base colour maps: the scene's images, one layer each (see `base_maps.rs`).
@group(2) @binding(2) var base_maps: texture_2d_array<f32>;
@group(2) @binding(3) var base_sampler: sampler;
// Cascaded shadow maps of the key light (see `shadow.rs`); bindings 1 and 2 of group 3 (binding
// 0 is the scene depth of the second pass, which does not use this module's lit pipelines; binding
// 3, the lamps' maps, is declared in lamp_surface.wgsl).
@group(3) @binding(1) var shadow_map: texture_depth_2d_array;
@group(3) @binding(2) var shadow_sampler: sampler_comparison;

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

// 0 = not highlighted, 1 = a selected face, 2 = the mirror image of one (a face in both sets is 1).
fn face_highlight(face: u32) -> u32 {
    if obj.params.y < 0.0 {
        return 0u;
    }
    let at = u32(obj.params.y);
    let word = face >> 5u;
    let bit = face & 31u;
    let count = face_materials[at];
    if word < count && ((face_materials[at + 1u + word] >> bit) & 1u) == 1u {
        return 1u;
    }
    let at_mirror = at + 1u + count;
    if word < face_materials[at_mirror] && ((face_materials[at_mirror + 1u + word] >> bit) & 1u) == 1u {
        return 2u;
    }
    return 0u;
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

// Share of the key light that reaches the point `rel` (camera-relative) whose normal is `n`
// and whose cosine to the light is `ndl`: 1 = lit, 0 = in full shadow. The cascade is picked by
// distance along the view axis. The receiver is pushed along its normal by about a texel (more
// at grazing angles) and given a slope-scaled depth bias, against acne. The map is read through
// a comparison sampler (bilinear 2 x 2) over 3 x 3 taps whose spacing is the softness, and the
// shadow fades out at the end of the last cascade. The "level" sampler is valid in any control
// flow.
fn key_shadow(n: vec3<f32>, rel: vec3<f32>, ndl: f32) -> f32 {
    if g.shadow0.x < 0.5 || ndl <= 0.0 {
        return 1.0;
    }
    let count = u32(g.shadow1.x);
    let z = dot(rel, g.forward.xyz);
    let last = g.shadow_splits[count - 1u];
    if z > last {
        return 1.0;
    }
    var ci = 0u;
    while ci + 1u < count && z > g.shadow_splits[ci] {
        ci = ci + 1u;
    }
    let texel = g.shadow_texel[ci];
    let offset = n * (texel * g.shadow0.w * (clamp(1.0 - ndl, 0.0, 1.0) + 0.25));
    let clip = g.cascades[ci] * vec4<f32>(rel + offset, 1.0);
    let uv = vec2<f32>(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1.0;
    }
    // Reversed Z: a texel holds the depth of the caster nearest to the light, larger = nearer.
    // The bias also grows with the slope of the receiver as seen from the light and with the
    // width of the filter: a tilted plane is deeper at the edge of the kernel than at its centre.
    let slope = min(sqrt(max(1.0 - ndl * ndl, 0.0)) / ndl, 3.0);
    let reference = clip.z + texel * (g.shadow0.w * 0.5 + (g.shadow0.z + 1.0) * slope) / g.shadow_range[ci];
    var lit = 0.0;
    if g.shadow0.z < 0.01 {
        lit = textureSampleCompareLevel(shadow_map, shadow_sampler, uv, ci, reference);
    } else {
        let step = g.shadow0.z * g.shadow1.y;
        for (var dy = -1; dy <= 1; dy = dy + 1) {
            for (var dx = -1; dx <= 1; dx = dx + 1) {
                let at = uv + vec2<f32>(f32(dx), f32(dy)) * step;
                lit = lit + textureSampleCompareLevel(shadow_map, shadow_sampler, at, ci, reference);
            }
        }
        lit = lit / 9.0;
    }
    let fade = smoothstep(g.shadow1.z * last, last, z);
    return mix(1.0, mix(lit, 1.0, fade), g.shadow0.y);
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
    let light = g.key_color.rgb * key_shadow(n, rel, ndl);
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
    return base + shade_lights(n, v, ndv, s, rel);
}

// The scene's own lights (sun, point, area), added to the sky's key light. Point and area
// lights are shaded as small spheres / rectangles by the representative-point method (Karis):
// the highlight comes from the point of the source closest to the mirror direction, and the
// lobe is widened and renormalised by the source size. The first two are shadowed by their own maps
// (`lamp_surface_lit`, lamp_surface.wgsl); the others cast no shadow.
fn shade_lights(n: vec3<f32>, v: vec3<f32>, ndv: f32, s: Pbr, rel: vec3<f32>) -> vec3<f32> {
    let count = min(u32(g.light_count.x), 8u);
    if count == 0u {
        return vec3<f32>(0.0);
    }
    let roughness = clamp(s.roughness, 0.05, 1.0);
    let alpha = roughness * roughness;
    let c_rough = clamp(s.coat_roughness, 0.03, 1.0);
    let c_alpha = c_rough * c_rough;
    let f0 = mix(vec3<f32>(0.08 * s.specular), s.albedo, s.metallic);
    let diffuse_color = s.albedo * (1.0 - s.metallic);
    let eb = env_brdf(ndv, roughness);
    let spec_albedo = f0 * eb.x + eb.y;
    let r = reflect(-v, n);
    var total = vec3<f32>(0.0);
    for (var i = 0u; i < count; i = i + 1u) {
        let light = g.lights[i];
        let kind = light.place.w;
        var l_diff = normalize(light.place.xyz);
        var l_spec = l_diff;
        var radiance = light.color.rgb;
        var widen = 0.0;
        if kind < 0.5 {
            // Sun: parallel rays from a disc of the given angular diameter.
            let half_angle = radians(light.color.w) * 0.5;
            let cs = cos(half_angle);
            let sn = sin(half_angle);
            let ldr = dot(l_diff, r);
            if ldr >= cs {
                l_spec = r;
            } else {
                let side = r - ldr * l_diff;
                if length(side) > 1e-5 {
                    l_spec = normalize(l_diff * cs + normalize(side) * sn);
                }
            }
            widen = sn * 0.5;
        } else {
            let to = light.place.xyz - rel;
            let dist = max(length(to), 1e-4);
            l_diff = to / dist;
            l_spec = l_diff;
            var radius = light.color.w;
            if kind < 1.5 {
                // Point light: a ball of the given radius.
                let off = dot(to, r) * r - to;
                let closest = to + off * clamp(radius / max(length(off), 1e-5), 0.0, 1.0);
                l_spec = normalize(closest);
            } else {
                // Area light: a one-sided rectangle (width, height) shining along `shine`.
                let shine = light.shine.xyz;
                let wx = light.width.xyz;
                let wy = cross(-shine, wx);
                let half_size = vec2<f32>(light.color.w, light.shine.w) * 0.5;
                radius = 0.5 * sqrt(light.color.w * light.shine.w);
                radiance = radiance * max(dot(shine, -l_diff), 0.0);
                let denom = dot(r, shine);
                if abs(denom) > 1e-4 {
                    let t = dot(to, shine) / denom;
                    if t > 0.0 {
                        let local = r * t - to;
                        let cx = clamp(dot(local, wx), -half_size.x, half_size.x);
                        let cy = clamp(dot(local, wy), -half_size.y, half_size.y);
                        l_spec = normalize(to + wx * cx + wy * cy);
                    }
                }
            }
            radiance = radiance / max(dist * dist, radius * radius + 0.01);
            widen = radius / (2.0 * dist);
        }
        let alpha_l = clamp(alpha + widen, 0.0, 1.0);
        let norm = (alpha / max(alpha_l, 1e-3)) * (alpha / max(alpha_l, 1e-3));
        let ndl_d = max(dot(n, l_diff), 0.0);
        let ndl_s = max(dot(n, l_spec), 0.0);
        let h = normalize(l_spec + v);
        let ndh = max(dot(n, h), 0.0);
        let vdh = max(dot(v, h), 0.0);
        let diffuse = diffuse_color * (vec3<f32>(1.0) - spec_albedo) * ndl_d;
        let highlight = d_ggx(ndh, alpha_l) * norm * v_smith(ndl_s, ndv, alpha) * fresnel(f0, vdh) * ndl_s * PI;
        var c = diffuse + highlight;
        var coat_term = vec3<f32>(0.0);
        if s.coat > 0.0 {
            let fc = s.coat * (0.04 + 0.96 * pow(1.0 - vdh, 5.0));
            let c_alpha_l = clamp(c_alpha + widen, 0.0, 1.0);
            let c_norm = (c_alpha / max(c_alpha_l, 1e-3)) * (c_alpha / max(c_alpha_l, 1e-3));
            let ch = d_ggx(ndh, c_alpha_l) * c_norm * (0.25 / max(vdh * vdh, 1e-3)) * fc * ndl_s * PI;
            c = c * (1.0 - fc);
            coat_term = vec3<f32>(ch);
        }
        total = total + (c + coat_term) * radiance * lamp_surface_lit(i, rel, n, ndl_d);
    }
    return total;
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
    if m.coat.z > 0.5 && u32(m.coat.z) <= textureNumLayers(base_maps) {
        // The image tiles the UVs (scaled first: one picture per 1 / scale UV units, anchored at
        // the origin); the UVs have v up and row 0 of the picture is the top. Sampled with the
        // gradients of the UVs, as this branch is not uniform control flow.
        let scale = m.params.y;
        let flip = vec2<f32>(1.0, -1.0);
        let st = in.uv * scale;
        let picked = textureSampleGrad(
            base_maps,
            base_sampler,
            vec2<f32>(st.x, 1.0 - st.y),
            i32(m.coat.z) - 1,
            dux * flip * scale,
            duy * flip * scale,
        );
        albedo = albedo * picked.rgb;
    }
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
    let lit = face_highlight(in.face);
    if lit == 1u {
        rgb = mix(rgb, vec3<f32>(1.0, 0.55, 0.12), 0.75);
    } else if lit == 2u {
        rgb = mix(rgb, vec3<f32>(0.25, 0.65, 1.0), 0.6);
    }
    return vec4<f32>(rgb, 1.0);
}

// Outline: the mesh pushed outwards by a constant number of pixels along the smooth hull
// direction and slightly away from the camera, drawn flat. On closed meshes only back faces are
// kept, and they sit behind the front ones. On open ones (planes) every face is kept and the copy,
// shifted sideways on screen, would lie in front of the object on the side the shift moves towards
// (a surface seen obliquely changes depth across the shift): the fragment depth is therefore
// moved back to where the unshifted surface is at that pixel, which the small push then hides.
// Either way only what sticks out of the silhouette survives the depth test.
struct OutlineVs {
    @builtin(position) pos: vec4<f32>,
    // The shift applied to this vertex, in framebuffer pixels (y down).
    @location(0) @interpolate(flat) shift: vec2<f32>,
}

struct OutlineFs {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn vs_outline(in: VsIn) -> OutlineVs {
    var clip = g.view_proj * (obj.model * vec4<f32>(in.pos, 1.0));
    let dir = (g.view_proj * vec4<f32>(world_normal(in.hull), 0.0)).xy;
    let len = length(dir);
    var shift = vec2<f32>(0.0);
    if len > 1e-6 {
        let unit = dir / len;
        clip = vec4<f32>(clip.xy + unit * g.screen.xy * g.screen.z * clip.w, clip.zw);
        shift = vec2<f32>(unit.x, -unit.y) * g.screen.z;
    }
    clip.z = clip.z * 0.9995;
    return OutlineVs(clip, shift);
}

@fragment
fn fs_outline(in: OutlineVs, @builtin(front_facing) front: bool) -> OutlineFs {
    // Derivatives first: they need uniform control flow, so before the discard.
    let slope = vec2<f32>(dpdx(in.pos.z), dpdy(in.pos.z));
    if front && obj.params.z < 0.5 {
        discard;
    }
    var depth = in.pos.z;
    if obj.params.z >= 0.5 {
        depth = depth + dot(slope, in.shift);
    }
    return OutlineFs(vec4<f32>(1.0, 0.62, 0.18, 1.0), depth);
}
