// Local volumes of haze: one full-screen draw per volume, blended over the finished scene
// (premultiplied alpha), far to near. Prepended with viewport_common.wgsl and noise.wgsl; reads
// the scene depth to stop the ray at the first surface.
//
// The volume is tested in its own space: the 3x4 matrix of the record maps a camera-relative
// position to the local space and is applied to the ray *without* normalising the direction, so
// the parameter `t` is a length in world units in both spaces (as in pathtrace_volumes.wgsl,
// which this mirrors). The ray crosses the unit sphere or cube over `[t_in, t_out]`, clipped to
// the surface behind which it stops.
//
//   vol[0..3] = rows of the camera-relative-to-local matrix (xyz = row, w = translation)
//   vol[3]    = rgb = albedo, w = Henyey-Greenstein asymmetry g
//   vol[4]    = x = density, y = shape (1 sphere, 2 cube), z = soft edge, w = largest noise factor
//   vol[5]    = x = noise amount (0 = none), y = noise cells per local unit, z = octaves
//   vol[6]    = xyz = noise offset (cells)
//
// A plain volume hides `1 - exp(-density * length)`. With a soft edge or a noise the density is
// `density * factor(x)` (`vl_factor`, mirror of `VolumeParams::factor`) and the optical depth is
// summed over `VL_STEPS` segments, each sampled at a jittered point (the jitter turns the banding
// into grain, which the TAA averages). The haze is lit by the key light, through its phase
// function, and by the mean ambient light: what it scatters is its albedo times that light times
// the share it hides; what it absorbs darkens what is behind.
//
// With the shadows on (`g.shadow0.x`) the light is worked out *per step* instead (`vl_shaded`):
// the key light reaching the step is cut by the cascaded shadow map (what the objects cast on the
// haze) and by the haze itself between the step and the light (`vl_self_shadow`, the optical
// depth of `VL_SELF_STEPS` samples along the light's ray).
//
// The scene lamps (`g.lights`, sun / point / area, as lit by `shade_lights` of mesh_lit.wgsl)
// also light every step, through the same phase function: the lamp's irradiance at the step
// (inverse square of the distance, an area lamp only on its front side) times the albedo. Lamps
// make the light vary along the ray, so a scene with a lamp always takes the stepped path. The
// first `VL_LAMP_SHADOWED` lamps are cut, when the shadows are on, by the haze itself and by the
// objects. A point or area lamp has a cube of shadow maps (`lamp_shadow.rs`, `vl_lamp_map`), drawn
// from every object that can reach it, on screen or not; a sun has cascades fitted to the view
// like the key light's (`sun_shadow.rs`, `vl_sun_map`). A lamp past the shadowed ones has no map,
// so the objects' shadow is a screen-space one (`vl_object_shadow`): `VL_OCCLUDER_STEPS` points
// are taken from the step towards the lamp, and the lamp is hidden if one of them lies just behind
// the surface the scene depth shows at its pixel. Only what is on screen can cast it.

@group(1) @binding(0) var<uniform> vol: array<vec4<f32>, 7>;
@group(2) @binding(1) var shadow_map: texture_depth_2d_array;
@group(2) @binding(2) var shadow_sampler: sampler_comparison;
@group(2) @binding(3) var lamp_map: texture_depth_2d_array;
@group(3) @binding(0) var scene_depth: texture_depth_2d;

const VL_SKY_DISTANCE: f32 = 1e18;
const VL_STEPS: u32 = 32u;
const VL_SELF_STEPS: u32 = 4u;
const VL_MAX_LAMPS: u32 = 8u;
const VL_LAMP_SHADOWED: u32 = 2u;
const VL_OCCLUDER_STEPS: u32 = 8u;
// How far from the step the occluders are looked for, in radii of the volume, and how deep behind
// a visible surface a point still counts as hidden by it (share of that distance).
const VL_OCCLUDER_REACH: f32 = 4.0;
const VL_OCCLUDER_THICKNESS: f32 = 0.5;
const VL_MAX_EXPONENT: f32 = 80.0;
// Same as FACE_SCALE of lamp_shadow.rs.
const VL_FACE_SCALE: f32 = 0.97;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// Unit direction of the camera ray through the pixel at `frag` (framebuffer coordinates).
fn vl_ray(frag: vec2<f32>) -> vec3<f32> {
    let ndc = full_ndc(vec2<f32>(frag.x * g.screen.x - 1.0, 1.0 - frag.y * g.screen.y));
    return normalize(g.forward.xyz + g.right.xyz * (ndc.x * g.right.w) + g.up.xyz * (ndc.y * g.up.w));
}

// The camera-relative position `x` in the volume's local space.
fn vl_local(x: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(vol[0].xyz, x) + vol[0].w,
        dot(vol[1].xyz, x) + vol[1].w,
        dot(vol[2].xyz, x) + vol[2].w,
    );
}

// The density multiplier at the camera-relative position `x`: the soft edge's smoothstep times
// the noise, `0..=vol[4].w`.
fn vl_factor(x: vec3<f32>) -> f32 {
    let l = vl_local(x);
    var f = 1.0;
    if vol[4].z > 0.0 {
        var reach = max(abs(l.x), max(abs(l.y), abs(l.z)));
        if vol[4].y < 1.5 {
            reach = length(l);
        }
        let s = clamp((1.0 - reach) / vol[4].z, 0.0, 1.0);
        f = s * s * (3.0 - 2.0 * s);
    }
    if vol[5].x > 0.0 {
        let q = l * vol[5].y + vol[6].xyz;
        var sum = 0.0;
        var amp = 0.5;
        var freq = 1.0;
        var norm = 0.0;
        for (var i = 0u; i < u32(vol[5].z); i++) {
            sum += amp * value_noise(q * freq);
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        f *= clamp(1.0 + 4.0 * vol[5].x * (sum / norm - 0.5), 0.0, vol[4].w);
    }
    return f;
}

// The interval `(t_in, t_out)` of the ray from the camera-relative point `o` along `d` inside the
// shape, clipped to `0..reach`; empty (`t_out <= t_in`) when it misses.
fn vl_span(o: vec3<f32>, d: vec3<f32>, reach: f32) -> vec2<f32> {
    let ol = vl_local(o);
    let dl = vec3<f32>(dot(vol[0].xyz, d), dot(vol[1].xyz, d), dot(vol[2].xyz, d));
    var t_in = 0.0;
    var t_out = reach;
    if vol[4].y < 1.5 {
        let a = dot(dl, dl);
        let h = dot(ol, dl);
        let disc = h * h - a * (dot(ol, ol) - 1.0);
        if disc <= 0.0 || a < 1e-20 {
            return vec2<f32>(0.0);
        }
        let s = sqrt(disc);
        t_in = max(t_in, (-h - s) / a);
        t_out = min(t_out, (-h + s) / a);
    } else {
        for (var k = 0; k < 3; k++) {
            if abs(dl[k]) < 1e-12 {
                if abs(ol[k]) > 1.0 {
                    return vec2<f32>(0.0);
                }
                continue;
            }
            let ta = (-1.0 - ol[k]) / dl[k];
            let tb = (1.0 - ol[k]) / dl[k];
            t_in = max(t_in, min(ta, tb));
            t_out = min(t_out, max(ta, tb));
        }
    }
    return vec2<f32>(t_in, t_out);
}

// Henyey-Greenstein phase function, scaled so its average over the sphere is 1 (the light keeps
// the medium's overall brightness and is only moved towards the key light).
fn vl_phase(cos_angle: f32, asym: f32) -> f32 {
    let g2 = asym * asym;
    return (1.0 - g2) / pow(1.0 + g2 - 2.0 * asym * cos_angle, 1.5);
}

// Interleaved gradient noise, 0..1, moved from frame to frame with the TAA's frame counter.
fn vl_jitter(frag: vec2<f32>) -> f32 {
    let base = fract(52.9829189 * fract(dot(frag + g.win1.xy, vec2<f32>(0.06711056, 0.00583715))));
    return fract(base + g.post0.z * 0.61803399);
}

// Share of the key light that reaches the point `rel` (camera-relative), `z` along the view
// axis: one tap of the cascade, faded out and weakened like `shaft_light` of fog.wgsl (which this
// repeats, the two shaders binding the maps in different groups). 1 = lit, also outside the maps.
fn vl_key_lit(rel: vec3<f32>, z: f32) -> f32 {
    let count = u32(g.shadow1.x);
    let last = g.shadow_splits[count - 1u];
    if z > last {
        return 1.0;
    }
    var ci = 0u;
    while ci + 1u < count && z > g.shadow_splits[ci] {
        ci = ci + 1u;
    }
    let clip = g.cascades[ci] * vec4<f32>(rel, 1.0);
    let uv = vec2<f32>(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1.0;
    }
    let reference = clip.z + g.shadow_texel[ci] * (g.shadow0.w + 1.0) / g.shadow_range[ci];
    let lit = textureSampleCompareLevel(shadow_map, shadow_sampler, uv, ci, reference);
    let fade = smoothstep(g.shadow1.z * last, last, z);
    return mix(1.0, mix(lit, 1.0, fade), g.shadow0.y);
}

// Share of a light (direction `l`, `reach` away: a sun is at `VL_SKY_DISTANCE`) that the haze lets
// through to the point `x` inside it: `exp(-optical depth)` from `x` to where the light's ray
// leaves the shape, or to the lamp if that comes first.
fn vl_self_shadow(x: vec3<f32>, l: vec3<f32>, reach: f32, jitter: f32) -> f32 {
    let span = vl_span(x, l, reach);
    let length_out = max(span.y - span.x, 0.0);
    var tau = vol[4].x * length_out;
    if vol[4].z > 0.0 || vol[5].x > 0.0 {
        let dt = length_out / f32(VL_SELF_STEPS);
        var sum = 0.0;
        for (var k = 0u; k < VL_SELF_STEPS; k = k + 1u) {
            sum += vl_factor(x + l * (span.x + (f32(k) + jitter) * dt));
        }
        tau = vol[4].x * sum * dt;
    }
    return exp(-min(tau, VL_MAX_EXPONENT));
}

// Radius of the sphere that holds the volume (its largest half-extent in world units, a cube's
// corner counted): the inverse of the smallest row of the world-to-local matrix.
fn vl_radius() -> f32 {
    let row = min(length(vol[0].xyz), min(length(vol[1].xyz), length(vol[2].xyz)));
    return 1.7320508 / max(row, 1e-9);
}

// Share of a light (direction `l`, `reach` away) that the objects of the scene let through to the
// camera-relative point `x`: 0 when one of the points taken from `x` towards the light lies behind
// the surface the scene depth shows at its pixel, but not further behind than a share of the
// distance searched (so that a wall far in front is not an occluder). Points off screen or
// behind the camera say nothing.
fn vl_object_shadow(x: vec3<f32>, l: vec3<f32>, reach: f32, jitter: f32) -> f32 {
    let range = min(reach, VL_OCCLUDER_REACH * vl_radius());
    let size = vec2<f32>(textureDimensions(scene_depth));
    for (var k = 0u; k < VL_OCCLUDER_STEPS; k = k + 1u) {
        let p = x + l * ((f32(k) + jitter) / f32(VL_OCCLUDER_STEPS) * range);
        let z = dot(p, g.forward.xyz);
        if z <= g.forward.w {
            continue;
        }
        let ndc = vec2<f32>(dot(p, g.right.xyz) / (z * g.right.w), dot(p, g.up.xyz) / (z * g.up.w));
        let t = (ndc - g.win0.zw) / g.win0.xy;
        let frag = vec2<f32>((t.x + 1.0) / g.screen.x, (1.0 - t.y) / g.screen.y);
        if any(frag < vec2<f32>(0.0)) || any(frag >= size) {
            continue;
        }
        let depth = textureLoad(scene_depth, vec2<i32>(frag), 0);
        if depth <= 0.0 {
            continue;
        }
        let gap = z - g.forward.w / depth;
        if gap > 0.02 * z && gap < VL_OCCLUDER_THICKNESS * range {
            return 0.0;
        }
    }
    return 1.0;
}

// Share of sun `i` that its cascades let through to the camera-relative point `x`, `z` along the
// view axis: the lookup of `vl_key_lit` on the sun's own matrices and layers (`info` is its
// `g.lamp_shadow`). 1 = lit, also outside the maps.
fn vl_sun_map(i: u32, info: vec4<f32>, x: vec3<f32>, z: f32) -> f32 {
    let sun = g.sun_shadow[i];
    let count = u32(info.x);
    let last = sun.splits[count - 1u];
    if z > last {
        return 1.0;
    }
    var ci = 0u;
    while ci + 1u < count && z > sun.splits[ci] {
        ci = ci + 1u;
    }
    let clip = g.sun_shadow[i].cascades[ci] * vec4<f32>(x, 1.0);
    let uv = vec2<f32>(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 1.0;
    }
    let reference = clip.z + sun.texel[ci] * (g.shadow0.w + 1.0) / sun.range[ci];
    let lit = textureSampleCompareLevel(lamp_map, shadow_sampler, uv, u32(info.z) + ci, reference);
    let fade = smoothstep(g.shadow1.z * last, last, z);
    return mix(1.0, mix(lit, 1.0, fade), g.shadow0.y);
}

// Share of lamp `i` that its shadow map lets through to the camera-relative point `x`, or -1 when
// the lamp has no map (or no shadow). A sun's is `vl_sun_map`. The cube's face is the one whose axis is the largest
// component of the vector from the lamp; the lookup repeats `LampShadow::face_matrix` (`near` over
// the distance along the axis is the depth stored, nearer = larger), with a bias of a few texels.
fn vl_lamp_map(i: u32, x: vec3<f32>) -> f32 {
    let info = g.lamp_shadow[i];
    if info.w < 0.5 {
        return -1.0;
    }
    if info.w > 1.5 {
        return vl_sun_map(i, info, x, dot(x, g.forward.xyz));
    }
    let v = x - g.lights[i].place.xyz;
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
    let ndc = q.xy * (VL_FACE_SCALE / q.z);
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let reference = info.x / (q.z * (1.0 - 8.0 / info.y));
    let lit = textureSampleCompareLevel(lamp_map, shadow_sampler, uv, u32(info.z) + face, reference);
    return mix(1.0, lit, g.shadow0.y);
}

// Where lamp `i` is seen from the camera-relative point `x`: the unit direction towards it and
// its distance (a sun is infinitely far, `VL_SKY_DISTANCE`).
fn vl_lamp_dir(i: u32, x: vec3<f32>) -> vec4<f32> {
    let light = g.lights[i];
    if light.place.w < 0.5 {
        return vec4<f32>(normalize(light.place.xyz), VL_SKY_DISTANCE);
    }
    let to = light.place.xyz - x;
    let dist = max(length(to), 1e-4);
    return vec4<f32>(to / dist, dist);
}

// What lamp `i` adds at a point seen along `dir`, before the albedo: its irradiance there (as in
// `shade_lights`: inverse square of the distance, an area lamp only on its front side) times the
// phase function. `ld` is `vl_lamp_dir` of the point.
fn vl_lamp(i: u32, ld: vec4<f32>, dir: vec3<f32>, asym: f32) -> vec3<f32> {
    let light = g.lights[i];
    var e = light.color.rgb;
    if light.place.w > 0.5 {
        var radius = light.color.w;
        if light.place.w > 1.5 {
            radius = 0.5 * sqrt(light.color.w * light.shine.w);
            e = e * max(dot(light.shine.xyz, -ld.xyz), 0.0);
        }
        e = e / max(ld.w * ld.w, radius * radius + 0.01);
    }
    return e * vl_phase(dot(dir, ld.xyz), asym);
}

// The haze with its shadows and lamps: the ray is cut into `VL_STEPS` segments, each scatters the
// light that reaches it (key light cut by the objects' shadows and the haze's own when the shadows
// are on, the scene lamps, and the ambient light) in proportion to the share of the ray it hides,
// and dims what is behind it.
fn vl_shaded(dir: vec3<f32>, span: vec2<f32>, frag: vec2<f32>) -> vec4<f32> {
    let dt = (span.y - span.x) / f32(VL_STEPS);
    let jitter = vl_jitter(frag);
    let shadows = g.shadow0.x > 0.5;
    let l = normalize(g.light.xyz);
    let key = g.key_color.rgb * vl_phase(dot(dir, l), vol[3].w);
    let ambient = 0.5 * (g.ambient_down.rgb + g.ambient_up.rgb);
    let lamps = min(u32(g.light_count.x), VL_MAX_LAMPS);
    let varies = vol[4].z > 0.0 || vol[5].x > 0.0;
    let along = dot(dir, g.forward.xyz);
    var trans = 1.0;
    var scattered = vec3<f32>(0.0);
    for (var i = 0u; i < VL_STEPS; i = i + 1u) {
        let t = span.x + (f32(i) + jitter) * dt;
        let x = dir * t;
        var f = 1.0;
        if varies {
            f = vl_factor(x);
        }
        if f <= 0.0 {
            continue;
        }
        let kept = exp(-min(vol[4].x * f * dt, VL_MAX_EXPONENT));
        let tap = fract(jitter + 0.5);
        var light = ambient;
        if shadows {
            let inside = mix(1.0, vl_self_shadow(x, l, VL_SKY_DISTANCE, tap), g.shadow0.y);
            light += key * (vl_key_lit(x, t * along) * inside);
        } else {
            light += key;
        }
        for (var j = 0u; j < lamps; j = j + 1u) {
            let ld = vl_lamp_dir(j, x);
            var lamp = vl_lamp(j, ld, dir, vol[3].w);
            if shadows && j < VL_LAMP_SHADOWED {
                let mapped = vl_lamp_map(j, x);
                var seen = mapped;
                if mapped < 0.0 {
                    seen = mix(1.0, vl_object_shadow(x, ld.xyz, ld.w, tap), g.shadow0.y);
                }
                lamp = lamp * (mix(1.0, vl_self_shadow(x, ld.xyz, ld.w, tap), g.shadow0.y) * seen);
            }
            light += lamp;
        }
        scattered += trans * (1.0 - kept) * light;
        trans *= kept;
    }
    return vec4<f32>(vol[3].rgb * scattered, 1.0 - trans);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let dir = vl_ray(frag.xy);
    let depth = textureLoad(scene_depth, vec2<i32>(frag.xy), 0);
    var reach = VL_SKY_DISTANCE;
    if depth > 0.0 {
        reach = g.forward.w / (depth * dot(dir, g.forward.xyz));
    }
    let span = vl_span(vec3<f32>(0.0), dir, reach);
    let length_in = span.y - span.x;
    if length_in <= 0.0 {
        discard;
    }
    if g.shadow0.x > 0.5 || g.light_count.x > 0.5 {
        let shaded = vl_shaded(dir, span, frag.xy);
        if shaded.a <= 0.0 {
            discard;
        }
        return shaded;
    }
    var tau = vol[4].x * length_in;
    if vol[4].z > 0.0 || vol[5].x > 0.0 {
        let dt = length_in / f32(VL_STEPS);
        let jitter = vl_jitter(frag.xy);
        var sum = 0.0;
        for (var i = 0u; i < VL_STEPS; i = i + 1u) {
            sum += vl_factor(dir * (span.x + (f32(i) + jitter) * dt));
        }
        tau = vol[4].x * sum * dt;
    }
    let hidden = 1.0 - exp(-min(tau, VL_MAX_EXPONENT));
    if hidden <= 0.0 {
        discard;
    }
    let l = normalize(g.light.xyz);
    let ambient = 0.5 * (g.ambient_down.rgb + g.ambient_up.rgb);
    let light = g.key_color.rgb * vl_phase(dot(dir, l), vol[3].w) + ambient;
    return vec4<f32>(vol[3].rgb * light * hidden, hidden);
}
