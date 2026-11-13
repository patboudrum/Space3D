// Depth of field: a gather blur of the finished scene, driven by the depth buffer. Prepended with
// viewport_common.wgsl (globals: `g.lens`, near plane in `g.forward.w`).
//
// Each pixel's circle of confusion comes from the thin-lens formula
//   radius = far * |z - focus| / z      (far = radius of something infinitely far away)
// mirrored on the CPU by `LensParams::coc_radius_px`. A pixel gathers the colour of neighbours
// whose own circle reaches it (nearer, blurrier ones spread over it; farther ones are limited to
// the blur of the pixel itself so they never smear over something sharp in front of them).
// Taps are rotated per pixel by interleaved gradient noise.

@group(1) @binding(0) var scene_color: texture_2d<f32>;
@group(1) @binding(1) var scene_depth: texture_depth_2d;

const TAPS: i32 = 48;
const PROBES: i32 = 8;
const GOLDEN: f32 = 2.39996323;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// Distance along the view axis; sky and empty pixels (depth 0, reversed Z) are infinitely far.
fn view_depth(p: vec2<i32>) -> f32 {
    let d = textureLoad(scene_depth, p, 0);
    if d <= 0.0 {
        return 1e30;
    }
    return g.forward.w / d;
}

fn coc(z: f32) -> f32 {
    return min(g.lens.y * abs(z - g.lens.x) / z, g.lens.z);
}

@fragment
fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(scene_color));
    let p = vec2<i32>(frag.xy);
    let centre = textureLoad(scene_color, p, 0).rgb;
    if g.lens.w < 0.5 || g.lens.z < 0.05 {
        return vec4<f32>(centre, 1.0);
    }
    let z0 = view_depth(p);
    let c0 = coc(z0);
    let turn = 6.2831853 * fract(52.9829189 * fract(dot(frag.xy, vec2<f32>(0.06711056, 0.00583715))));

    // How far a nearer, blurrier neighbour can reach us: probe a ring for the largest circle.
    var reach = c0;
    for (var k = 0; k < PROBES; k = k + 1) {
        let a = turn + f32(k) * 0.78539816;
        let q = clamp(p + vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * g.lens.z * 0.6)), vec2<i32>(0), dims - vec2<i32>(1));
        let zq = view_depth(q);
        if zq < z0 {
            reach = max(reach, coc(zq));
        }
    }
    let radius = max(reach, 0.0);
    if radius < 0.5 {
        return vec4<f32>(centre, 1.0);
    }

    // The pixel itself, then the taps on a golden-angle spiral over the reach.
    var weight = saturate(c0 + 0.5) / (c0 * c0 + 1.0);
    var acc = centre * weight;
    for (var i = 0; i < TAPS; i = i + 1) {
        let r = radius * sqrt((f32(i) + 0.5) / f32(TAPS));
        let a = turn + f32(i) * GOLDEN;
        let q = clamp(p + vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * r)), vec2<i32>(0), dims - vec2<i32>(1));
        let zq = view_depth(q);
        var cq = coc(zq);
        if zq > z0 {
            cq = min(cq, c0);
        }
        let w = saturate(cq - r + 0.5) / (cq * cq + 1.0);
        acc = acc + textureLoad(scene_color, q, 0).rgb * w;
        weight = weight + w;
    }
    return vec4<f32>(acc / max(weight, 1e-6), 1.0);
}
