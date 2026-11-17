// A painting: generalised Kuwahara filter. Same bindings as `composite.wgsl`.
// p.a.x = radius in pixels, p.a.y = flatness, p.a.z = strength (share of the painting shown).
//
// The disc around the pixel is cut into 8 overlapping sectors (a sample leans on the two
// sectors its direction lies between, linearly; the pixel itself on all of them equally), each
// weighted by a Gaussian of the distance. Every sector has a mean colour and a variance of its
// compressed luminance (`l / (1 + l)`, so a lone HDR star does not decide alone). The result is
// the mean of the sectors weighted by `variance ^ (-flatness / 2)`: the calmest sector wins, so
// an edge keeps the colour of the side the pixel is on instead of blending both.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    d: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var src_a: texture_2d<f32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;

const SECTORS: u32 = 8u;
const TAU: f32 = 6.28318530718;
// Keeps the variance away from zero: flat patches all weigh about the same.
const VARIANCE_FLOOR: f32 = 1.0e-4;

fn compressed(c: vec3<f32>) -> f32 {
    let l = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
    return l / (1.0 + l);
}

@compute @workgroup_size(8, 8)
fn paint(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = vec2<i32>(textureDimensions(dst));
    let at = vec2<i32>(id.xy);
    if any(at >= dims) { return; }
    let centre = textureLoad(src_a, at, 0);
    let radius = p.a.x;
    let reach = i32(ceil(radius));
    let sigma = max(radius * 0.5, 1.0e-3);
    var weight: array<f32, 8>;
    var colour: array<vec3<f32>, 8>;
    var mean: array<f32, 8>;
    var square: array<f32, 8>;
    for (var s = 0u; s < SECTORS; s++) {
        weight[s] = 0.0;
        colour[s] = vec3<f32>(0.0);
        mean[s] = 0.0;
        square[s] = 0.0;
    }
    for (var dy = -reach; dy <= reach; dy++) {
        for (var dx = -reach; dx <= reach; dx++) {
            let offset = vec2<f32>(f32(dx), f32(dy));
            let d2 = dot(offset, offset);
            if d2 > radius * radius { continue; }
            let g = exp(-d2 / (2.0 * sigma * sigma));
            let c = textureLoad(src_a, clamp(at + vec2<i32>(dx, dy), vec2<i32>(0), dims - 1), 0).rgb;
            let l = compressed(c);
            if dx == 0 && dy == 0 {
                // The pixel itself belongs to every sector, a share each.
                for (var s = 0u; s < SECTORS; s++) {
                    let w = g / f32(SECTORS);
                    weight[s] += w;
                    colour[s] += w * c;
                    mean[s] += w * l;
                    square[s] += w * l * l;
                }
                continue;
            }
            var a = atan2(offset.y, offset.x) / TAU * f32(SECTORS);
            if a < 0.0 { a += f32(SECTORS); }
            let lower = floor(a);
            let f = a - lower;
            let s0 = u32(lower) % SECTORS;
            let s1 = (s0 + 1u) % SECTORS;
            let w0 = g * (1.0 - f);
            let w1 = g * f;
            weight[s0] += w0;
            colour[s0] += w0 * c;
            mean[s0] += w0 * l;
            square[s0] += w0 * l * l;
            weight[s1] += w1;
            colour[s1] += w1 * c;
            mean[s1] += w1 * l;
            square[s1] += w1 * l * l;
        }
    }
    var variance: array<f32, 8>;
    var calmest = 1.0e30;
    for (var s = 0u; s < SECTORS; s++) {
        let m = mean[s] / weight[s];
        variance[s] = max(square[s] / weight[s] - m * m, 0.0) + VARIANCE_FLOOR;
        calmest = min(calmest, variance[s]);
    }
    var total = 0.0;
    var painted = vec3<f32>(0.0);
    for (var s = 0u; s < SECTORS; s++) {
        // Relative to the calmest sector, so the heaviest weight is exactly 1.
        let a = exp(-0.5 * p.a.y * log(variance[s] / calmest));
        total += a;
        painted += a * colour[s] / weight[s];
    }
    painted /= total;
    textureStore(dst, id.xy, vec4<f32>(mix(centre.rgb, painted, p.a.z), centre.a));
}
