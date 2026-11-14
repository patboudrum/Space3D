// Bloom: bright areas of the finished image glow. Prepended with viewport_common.wgsl.
// `fs_first` keeps what is above the threshold and halves the size (13 taps, each group of four
// weighted by 1 / (1 + luma) so one very bright pixel cannot flicker the whole glow); `fs_down`
// halves again; `fs_up` adds a smoothed copy of a smaller level, times the spread, to the next
// larger one; `fs_composite` adds the largest level to the picture.
//   g.post1 = x = threshold, y = intensity, z = spread (weight of a level in the next larger)

@group(1) @binding(0) var src: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VsOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// What of a colour glows: all of it above the threshold, fading in over a short range below.
fn bright(c: vec3<f32>) -> vec3<f32> {
    let lo = g.post1.x * 0.85;
    let hi = max(g.post1.x, lo + 0.05);
    return c * smoothstep(lo, hi, max(c.r, max(c.g, c.b)));
}

fn tap(uv: vec2<f32>, o: vec2<f32>, t: vec2<f32>, first: bool) -> vec3<f32> {
    let c = textureSampleLevel(src, samp, uv + o * t, 0.0).rgb;
    return select(c, bright(c), first);
}

fn downsample(uv: vec2<f32>, first: bool) -> vec3<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    let a = tap(uv, vec2<f32>(-2.0, 2.0), t, first);
    let b = tap(uv, vec2<f32>(0.0, 2.0), t, first);
    let c = tap(uv, vec2<f32>(2.0, 2.0), t, first);
    let d = tap(uv, vec2<f32>(-2.0, 0.0), t, first);
    let e = tap(uv, vec2<f32>(0.0, 0.0), t, first);
    let f = tap(uv, vec2<f32>(2.0, 0.0), t, first);
    let g0 = tap(uv, vec2<f32>(-2.0, -2.0), t, first);
    let h = tap(uv, vec2<f32>(0.0, -2.0), t, first);
    let i = tap(uv, vec2<f32>(2.0, -2.0), t, first);
    let j = tap(uv, vec2<f32>(-1.0, 1.0), t, first);
    let k = tap(uv, vec2<f32>(1.0, 1.0), t, first);
    let l = tap(uv, vec2<f32>(-1.0, -1.0), t, first);
    let m = tap(uv, vec2<f32>(1.0, -1.0), t, first);
    if first {
        let groups = array<vec3<f32>, 5>(
            (j + k + l + m) * 0.25,
            (a + b + d + e) * 0.25,
            (b + c + e + f) * 0.25,
            (d + e + g0 + h) * 0.25,
            (e + f + h + i) * 0.25,
        );
        var sum = vec3<f32>(0.0);
        var weights = 0.0;
        for (var n = 0; n < 5; n++) {
            let w = select(0.125, 0.5, n == 0) / (1.0 + luma(groups[n]));
            sum += groups[n] * w;
            weights += w;
        }
        return sum / weights;
    }
    return e * 0.125 + (a + c + g0 + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
}

@fragment
fn fs_first(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(downsample(in.uv, true), 1.0);
}

@fragment
fn fs_down(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(downsample(in.uv, false), 1.0);
}

// A 3 x 3 tent over the smaller level, scaled by the spread (blended additively).
@fragment
fn fs_up(in: VsOut) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    var sum = vec3<f32>(0.0);
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let w = (2.0 - abs(f32(dx))) * (2.0 - abs(f32(dy)));
            sum += w * textureSampleLevel(src, samp, in.uv + vec2<f32>(f32(dx), f32(dy)) * t, 0.0).rgb;
        }
    }
    return vec4<f32>(sum * (1.0 / 16.0) * g.post1.z, 0.0);
}

// The glow, with the intensity; the series of levels adds up to 1 / (1 - spread), undone here
// so the radius changes where the light goes and not how much of it there is.
@fragment
fn fs_composite(in: VsOut) -> @location(0) vec4<f32> {
    let glow = textureSampleLevel(src, samp, in.uv, 0.0).rgb;
    return vec4<f32>(glow * g.post1.y * (1.0 - g.post1.z), 0.0);
}
