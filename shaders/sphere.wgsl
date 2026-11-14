// Spheres as analytic impostors: planets, stars and atmosphere shells are not drawn from a mesh
// (whose facets sag below a huge sphere and clip close to its surface) but as one full-screen
// triangle whose pixels cast a ray from the eye against the exact sphere. Precision at any scale
// comes from `obj.params.w`: the eye's altitude above the sphere, computed in f64 on the CPU, so
// the near hit is `alt * (2r + alt) / (b + sqrt(disc))` and never a difference of two huge numbers.
// Appended to mesh_lit.wgsl (globals, object block); used by planet / star / atmosphere.

struct SphereVsOut {
    @builtin(position) pos: vec4<f32>,
}

struct SphereOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@vertex
fn vs_sphere(@builtin(vertex_index) i: u32) -> SphereVsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: SphereVsOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

// Unit direction of the camera ray through the pixel at `frag` (framebuffer coordinates).
fn pixel_ray(frag: vec2<f32>) -> vec3<f32> {
    // The projection is shifted by the TAA jitter: the ray goes through the shifted point.
    let ndc = full_ndc(vec2<f32>(frag.x * g.screen.x - 1.0, 1.0 - frag.y * g.screen.y) - g.post0.xy);
    return normalize(g.forward.xyz + g.right.xyz * (ndc.x * g.right.w) + g.up.xyz * (ndc.y * g.up.w));
}

// Radius of the sphere (the node's uniform scale) and the eye's altitude above it.
fn sphere_radius() -> f32 {
    return length(obj.model[0].xyz);
}

// Reversed-Z depth of a camera-relative position (infinite far plane: near / view depth).
fn depth_of(rel: vec3<f32>) -> f32 {
    return min(g.forward.w / max(dot(rel, g.forward.xyz), g.forward.w), 1.0);
}

// Distance along the unit ray `d` to the near side of a sphere of radius `r` whose centre is `c`
// (relative to the eye) and above which the eye is at `alt` > 0; -1 when the ray misses it.
fn sphere_near(c: vec3<f32>, r: f32, alt: f32, d: vec3<f32>) -> f32 {
    let b = dot(c, d);
    if alt <= 0.0 || b <= 0.0 {
        return -1.0;
    }
    let h = length(cross(c, d));
    let disc = (r - h) * (r + h);
    if disc <= 0.0 {
        return -1.0;
    }
    return alt * (2.0 * r + alt) / (b + sqrt(disc));
}

struct SphereHit {
    hit: bool,
    rel: vec3<f32>,    // camera-relative position of the hit
    normal: vec3<f32>, // world-space unit normal
    dir: vec3<f32>,    // unit direction from the centre, in the sphere's own space
}

// The visible surface of the node's sphere at the pixel `frag`.
fn sphere_pixel(frag: vec2<f32>) -> SphereHit {
    var s: SphereHit;
    s.hit = false;
    let d = pixel_ray(frag);
    let c = obj.model[3].xyz;
    let t = sphere_near(c, sphere_radius(), obj.params.w, d);
    if t < 0.0 {
        return s;
    }
    s.hit = true;
    s.rel = d * t;
    s.normal = normalize(s.rel - c);
    let rotation = mat3x3<f32>(obj.model[0].xyz, obj.model[1].xyz, obj.model[2].xyz);
    s.dir = normalize(transpose(rotation) * s.normal);
    return s;
}
