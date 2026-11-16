// Shadows of the scene lamps on the surfaces of the viewport (prepended to mesh_lit.wgsl's module,
// see `shade_lights`). The first `LS_SHADOWED` lamps own maps (`lamp_shadow.rs`): a point or area
// lamp a cube of six perspective faces, a sun orthographic cascades (`sun_shadow.rs`). The lookup
// mirrors `vl_lamp_map` / `vl_sun_map` of volumes.wgsl, but for a surface it pushes the receiver
// along its normal by about a texel (more at grazing angles), slides the reference depth with the
// slope seen from the lamp and filters over 3 x 3 taps, as `key_shadow` does for the key light.
// The comparison sampler and the bias / softness settings are the key light's (`g.shadow0`).

// Bound with the cascades of the key light (group 3, bindings 1 and 2 in mesh_lit.wgsl).
@group(3) @binding(3) var lamp_map: texture_depth_2d_array;

const LS_SHADOWED: u32 = 2u;
// Same as FACE_SCALE of lamp_shadow.rs.
const LS_FACE_SCALE: f32 = 0.97;

// Share of the comparisons that pass at `uv` of `layer`: one bilinear tap, or 3 x 3 spaced by
// `step` (in uv units) when the shadows are softened.
fn ls_filtered(layer: u32, uv: vec2<f32>, reference: f32, step: f32) -> f32 {
    if g.shadow0.z < 0.01 {
        return textureSampleCompareLevel(lamp_map, shadow_sampler, uv, layer, reference);
    }
    var lit = 0.0;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let at = uv + vec2<f32>(f32(dx), f32(dy)) * step;
            lit = lit + textureSampleCompareLevel(lamp_map, shadow_sampler, at, layer, reference);
        }
    }
    return lit / 9.0;
}

// Share of sun `i` (`info` is its `g.lamp_shadow`) that reaches the camera-relative point `x`
// whose normal is `n` and whose cosine to the sun is `ndl`; the cascade is picked by distance
// along the view axis, and the shadow fades out at the end of the last one like the key light's.
fn ls_sun(i: u32, info: vec4<f32>, x: vec3<f32>, n: vec3<f32>, ndl: f32) -> f32 {
    let sun = g.sun_shadow[i];
    let count = u32(info.x);
    let z = dot(x, g.forward.xyz);
    let last = sun.splits[count - 1u];
    if z > last {
        return 1.0;
    }
    var ci = 0u;
    while ci + 1u < count && z > sun.splits[ci] {
        ci = ci + 1u;
    }
    let texel = sun.texel[ci];
    let offset = n * (texel * g.shadow0.w * (clamp(1.0 - ndl, 0.0, 1.0) + 0.25));
    let clip = g.sun_shadow[i].cascades[ci] * vec4<f32>(x + offset, 1.0);
    let uv = vec2<f32>(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1.0;
    }
    let slope = min(sqrt(max(1.0 - ndl * ndl, 0.0)) / ndl, 3.0);
    let reference = clip.z + texel * (g.shadow0.w * 0.5 + (g.shadow0.z + 1.0) * slope) / sun.range[ci];
    let lit = ls_filtered(u32(info.z) + ci, uv, reference, g.shadow0.z / info.y);
    let fade = smoothstep(g.shadow1.z * last, last, z);
    return mix(lit, 1.0, fade);
}

// Share of point or area lamp `i` that reaches `x`: the face of its cube is the one whose axis is
// the largest component of the vector from the lamp, and the depth stored there is `near` over
// the distance along that axis (`LampShadow::face_matrix`), nearer = larger. A texel is
// `2 / (scale * size)` of the distance along the axis.
fn ls_cube(i: u32, info: vec4<f32>, x: vec3<f32>, n: vec3<f32>, ndl: f32) -> f32 {
    let lamp = g.lights[i].place.xyz;
    let texel_per_unit = 2.0 / (LS_FACE_SCALE * info.y);
    let moved = x + n * (length(x - lamp) * texel_per_unit * g.shadow0.w * (clamp(1.0 - ndl, 0.0, 1.0) + 0.25));
    let v = moved - lamp;
    let a = abs(v);
    var face = 0u;
    var q = vec3<f32>(v.y, v.z, a.x);
    if a.x >= a.y && a.x >= a.z {
        face = select(0u, 1u, v.x < 0.0);
    } else if a.y >= a.z {
        face = 2u + select(0u, 1u, v.y < 0.0);
        q = vec3<f32>(v.z, v.x, a.y);
    } else {
        face = 4u + select(0u, 1u, v.z < 0.0);
        q = vec3<f32>(v.x, v.y, a.z);
    }
    if q.z <= info.x {
        return 1.0;
    }
    let ndc = q.xy * (LS_FACE_SCALE / q.z);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let slope = min(sqrt(max(1.0 - ndl * ndl, 0.0)) / ndl, 3.0);
    let closer = q.z * texel_per_unit * (g.shadow0.w * 0.5 + (g.shadow0.z + 1.0) * slope);
    let reference = info.x / max(q.z - closer, 0.5 * q.z);
    return ls_filtered(u32(info.z) + face, uv, reference, g.shadow0.z / info.y);
}

// Share of lamp `i` (as numbered in `g.lights`) that reaches the camera-relative point `x`, whose
// normal is `n` and whose cosine to the lamp is `ndl`: 1 = lit, 0 = in full shadow. Also 1 for a
// lamp with no map (past the second, shadows off, a data pass).
fn lamp_surface_lit(i: u32, x: vec3<f32>, n: vec3<f32>, ndl: f32) -> f32 {
    if i >= LS_SHADOWED || g.shadow0.x < 0.5 || ndl <= 0.0 {
        return 1.0;
    }
    let info = g.lamp_shadow[i];
    var lit = 1.0;
    if info.w > 1.5 {
        lit = ls_sun(i, info, x, n, ndl);
    } else if info.w > 0.5 {
        lit = ls_cube(i, info, x, n, ndl);
    }
    return mix(1.0, lit, g.shadow0.y);
}
