// Depth-driven effects. Same bindings as `composite.wgsl`: `p` = parameters, `src_a` = the
// image, `src_b` = the depth pass (distance in every colour channel, alpha 0 where nothing is
// seen), `dst` = output.

struct Params {
    a: vec4<f32>,
    b: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var src_a: texture_2d<f32>;
@group(0) @binding(2) var src_b: texture_2d<f32>;
@group(0) @binding(3) var dst: texture_storage_2d<rgba16float, write>;

const FAR: f32 = 3.0e38;

// The distance at a pixel: very large where the depth pass sees nothing.
fn distance_at(at: vec2<u32>) -> f32 {
    let d = textureLoad(src_b, at, 0);
    return select(FAR, d.r, d.a > 0.5);
}

// Fog: p.a.xyz = colour, p.a.w = density, p.b.x = start, p.b.y = share on the sky,
// p.b.z = 1 when a depth image is connected.
@compute @workgroup_size(8, 8)
fn fog(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    if p.b.z < 0.5 {
        textureStore(dst, id.xy, c);
        return;
    }
    let depth = textureLoad(src_b, id.xy, 0);
    // The light that survives: exponential in the distance beyond `start`.
    var keep = exp(-p.a.w * max(depth.r - p.b.x, 0.0));
    if depth.a <= 0.5 {
        keep = 1.0 - p.b.y;
    }
    textureStore(dst, id.xy, vec4<f32>(c.rgb * keep + p.a.xyz * (1.0 - keep), c.a));
}

// Circle of confusion in pixels of a point at distance `d`: the thin-lens blur
// `aperture * |d - focus| / d`, at most `aperture`; a point that is not seen counts as
// infinitely far.
fn coc(d: f32) -> f32 {
    if d >= FAR { return p.a.y; }
    return min(p.a.y * abs(d - p.a.x) / max(d, 1.0e-6), p.a.y);
}

// Depth of field: p.a.x = focus distance, p.a.y = blur radius at infinity in pixels (also the
// reach of the gather), p.a.z = 1 when a depth image is connected.
// Every pixel gathers the pixels within `aperture` whose own blur disc reaches it, each weighted
// by the inverse of the area of its disc (and softly at the edge of the disc). A sharp pixel in
// front of a blurred background therefore does not smear onto it, and the blur of a near
// object spreads over the sharp pixels behind it. A pixel lying behind the one being computed
// cannot blur wider than that one does: a background never bleeds over a sharper foreground.
@compute @workgroup_size(8, 8)
fn dof(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(dst)) { return; }
    let c = textureLoad(src_a, id.xy, 0);
    if p.a.z < 0.5 {
        textureStore(dst, id.xy, c);
        return;
    }
    let dims = vec2<i32>(textureDimensions(dst));
    let reach = i32(ceil(p.a.y));
    let here = distance_at(id.xy);
    let here_blur = coc(here);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var dy = -reach; dy <= reach; dy++) {
        for (var dx = -reach; dx <= reach; dx++) {
            let at = vec2<i32>(id.xy) + vec2<i32>(dx, dy);
            if any(at < vec2<i32>(0)) || any(at >= dims) { continue; }
            let r = length(vec2<f32>(f32(dx), f32(dy)));
            let d = distance_at(vec2<u32>(at));
            var blur = coc(d);
            if d > here { blur = min(blur, here_blur); }
            let cover = clamp(blur - r + 0.5, 0.0, 1.0);
            if cover <= 0.0 { continue; }
            let w = cover / max(blur * blur, 1.0);
            sum += w * textureLoad(src_a, vec2<u32>(at), 0).rgb;
            total += w;
        }
    }
    // The pixel's own weight is never 0 when its blur is 0 or more; keep a safe fallback.
    let rgb = select(c.rgb, sum / max(total, 1.0e-12), total > 0.0);
    textureStore(dst, id.xy, vec4<f32>(rgb, c.a));
}
