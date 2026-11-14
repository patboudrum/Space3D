// Spheres and ellipsoids as analytic impostors: planets, stars and atmosphere shells are not
// drawn from a mesh (whose facets sag below a huge sphere and clip close to its surface) but as
// one full-screen triangle whose pixels cast a ray from the eye against the exact surface. The
// node's matrix columns are the body's axes and their lengths its semi-axes (a uniform scale is
// a sphere, a non-uniform one an ellipsoid); the ray is solved in the body's "unit space" (the
// world vector projected on the axes and divided by the semi-axes), where the body is the unit
// sphere and distances along the ray are unchanged. Precision at any scale comes from
// `obj.params.w`: the eye's altitude above the body in that space (`|eye| - 1`, computed in f64
// on the CPU), so the near hit is `q / (b + sqrt(disc))` with `q = alt * (2 + alt)` exact and
// never a difference of two huge numbers.
// Appended to mesh_lit.wgsl (globals, object block); used by planet / star / atmosphere / ring.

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

// The semi-axes of the node's ellipsoid: the lengths of the model's columns.
fn semi_axes() -> vec3<f32> {
    return vec3<f32>(length(obj.model[0].xyz), length(obj.model[1].xyz), length(obj.model[2].xyz));
}

// Whether the node has collapsed on an axis (nothing to draw).
fn is_flat() -> bool {
    return !all(semi_axes() > vec3<f32>(0.0));
}

// A camera-relative world vector in the ellipsoid's unit space, where the body is the unit sphere.
fn to_unit(v: vec3<f32>) -> vec3<f32> {
    let s = semi_axes();
    return vec3<f32>(dot(obj.model[0].xyz, v), dot(obj.model[1].xyz, v), dot(obj.model[2].xyz, v)) / (s * s);
}

// Reversed-Z depth of a camera-relative position (infinite far plane: near / view depth).
fn depth_of(rel: vec3<f32>) -> f32 {
    return min(g.forward.w / max(dot(rel, g.forward.xyz), g.forward.w), 1.0);
}

// Distance along the unit ray `d` to the near side of the ellipsoid whose centre is `c` (relative
// to the eye) and above which the eye is at `alt` > 0 (in unit space); -1 when the ray misses it.
fn sphere_near(c: vec3<f32>, alt: f32, d: vec3<f32>) -> f32 {
    let ou = to_unit(-c);
    let du = to_unit(d);
    let dd = dot(du, du);
    let b = -dot(ou, du);
    if alt <= 0.0 || b <= 0.0 {
        return -1.0;
    }
    // `|cross|^2 / dd` is the squared distance of the ray from the centre; the discriminant is
    // `dd - |cross|^2`.
    let h = length(cross(ou, du));
    let r = sqrt(dd);
    let disc = (r - h) * (r + h);
    if disc <= 0.0 {
        return -1.0;
    }
    return alt * (2.0 + alt) / (b + sqrt(disc));
}

struct SphereHit {
    hit: bool,
    rel: vec3<f32>,    // camera-relative position of the hit
    normal: vec3<f32>, // world-space unit normal
    dir: vec3<f32>,    // unit direction from the centre, in the body's unit space (its own axes)
}

// The visible surface of the node's ellipsoid at the pixel `frag`.
fn sphere_pixel(frag: vec2<f32>) -> SphereHit {
    var s: SphereHit;
    s.hit = false;
    if is_flat() {
        return s;
    }
    let d = pixel_ray(frag);
    let c = obj.model[3].xyz;
    let t = sphere_near(c, obj.params.w, d);
    if t < 0.0 {
        return s;
    }
    s.hit = true;
    s.rel = d * t;
    s.dir = normalize(to_unit(s.rel - c));
    s.normal = normalize(world_normal(s.dir));
    return s;
}
