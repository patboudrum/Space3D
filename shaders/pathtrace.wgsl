// Progressive path tracer: one sample per pixel of one tile per dispatch, added to an
// accumulation buffer of three `vec4` per pixel: (sum of radiance, number of samples), then the
// sums of the first hit's albedo and of its shading normal (the denoiser's guides). The unused
// `w` of the albedo holds the sum of the squared luminance of the samples (their variance).
//
// Conventions follow the viewport so both renderers agree: a light's colour is a Lambert
// radiance (no 1/pi), so the irradiance it brings is `PI * radiance`; the sky's radiance is what
// a diffuse white surface shows; emission is the radiance leaving the surface.

const PI: f32 = 3.14159265;
const MAX_STACK: u32 = 64u;
const NO_PARENT: u32 = 0xffffffffu; // the root of the light tree
const MAX_BOUNCES: u32 = 8u;

struct Node {
    lo: vec3<f32>,
    first: u32,
    hi: vec3<f32>,
    count: u32,
}

struct Tri {
    v0: vec4<f32>, // xyz = corner, w = material index (as a float)
    e1: vec4<f32>, // w = 1-based position in the glowing-triangle list (0 = not listed)
    e2: vec3<f32>,
    n2: u32,             // packed smooth normal of the third corner (octahedral; see oct_decode)
    uv0: vec4<f32>,      // corner UVs (u0, v0, u1, v1)
    uv1: vec2<f32>,      // (u2, v2)
    n0: u32,             // packed smooth normals of the first two corners (all three 0 = flat)
    n1: u32,
}

struct Material {
    base: vec4<f32>,     // rgb = base colour, w = metallic
    emission: vec4<f32>, // rgb = emitted radiance, w = roughness
    extra: vec4<f32>,    // x = specular, y = clear coat, z = its roughness, w = checker scale (0 = off)
    hull0: vec4<f32>,    // the viewport's hull and emission-map blocks (hull.wgsl, emission.wgsl)
    hull1: vec4<f32>,    // w = base colour picture: layer + 1 (0 = none)
    emap0: vec4<f32>,
    emap1: vec4<f32>,    // w = UV scale of the picture
}

struct Light {
    place: vec4<f32>,    // sun: xyz = direction towards it; else position; w = kind (0 sun, 1 point, 2 area)
    radiance: vec4<f32>, // rgb = colour times intensity, w = size (sun: diameter in degrees)
    shine: vec4<f32>,    // xyz = shine axis, w = area height
    width: vec4<f32>,    // xyz = area width axis
}

struct Params {
    right: vec4<f32>,   // xyz = right, w = tan(fov / 2) * aspect
    up: vec4<f32>,      // xyz = up, w = tan(fov / 2)
    forward: vec4<f32>,
    sky: vec4<f32>,
    env0: vec4<f32>,    // xyz = nebula seed offset, w = how strongly the nebula lights the scene
    env1: vec4<f32>,    // x = nebula amount (0 = none), y = scale, z = glow
    pal0: vec4<f32>,    // nebula palette
    pal1: vec4<f32>,
    pal2: vec4<f32>,
    fog0: vec4<f32>,    // rgb = fog albedo, w = phase asymmetry (see pathtrace_fog.wgsl)
    fog1: vec4<f32>,    // x = density at the eye, y = 1 / height, z = sky share, w = on
    fog2: vec4<f32>,    // x = fog noise amount (0 = none), y = 1 / scale, z = octaves, w = largest factor
    fog3: vec4<f32>,    // xyz = noise coordinates of the camera
    vols: vec4<f32>,    // x = number of local volumes (see pathtrace_volumes.wgsl)
    vol: array<vec4<f32>, 56>, // the volumes, seven vec4 each
    tile: vec4<u32>,    // x, y, width, height of the tile in pixels
    image: vec4<u32>,   // width, height, sample index, seed
    limits: vec4<u32>,  // x = bounces, y = light count, z = node count
    extra: vec4<u32>,   // x = glowing triangles, y / z = sky sampling cells (0 = none), w = lamps in the lamp tree
    ao: vec4<f32>,      // x = radius of the ambient occlusion pass (see pathtrace_ao.wgsl)
}

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<storage, read> nodes: array<Node>;
@group(0) @binding(2) var<storage, read> tris: array<Tri>;
@group(0) @binding(3) var<storage, read> materials: array<Material>;
// A uniform, not a storage buffer: the eight storage bindings a device must offer are all taken
// (the triangles' identifiers, binding 11, needed the ninth).
@group(0) @binding(4) var<uniform> lights: array<Light, 64>;
@group(0) @binding(5) var<storage, read_write> accum: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read> env_cdf: array<f32>;
@group(0) @binding(7) var<storage, read> emitters: array<LNode>; // the light tree
@group(0) @binding(10) var<storage, read> instances: array<Instance>;
@group(0) @binding(12) var base_maps: texture_2d_array<f32>;  // base colour pictures, one per layer
@group(0) @binding(13) var base_map_sampler: sampler;

var<private> rng: u32;
// A ring is crossed or stopped by a roll against its density: a fixed roll in `0..1` makes that
// decision exact (the data passes use 0.5: a ring counts where it is denser than a half); a
// negative one draws a random number.
var<private> ring_roll: f32 = -1.0;
// What the camera ray sees first, for the denoiser: reflectance and shading normal (zero when
// there is no surface, as for the sky). `feat_set` is false until the first hit is recorded.
// A mirror is not what the camera sees: the guides follow its sharp reflections to the first
// surface that is not one (`feat_set` stays false there, so the next hit overwrites the mirror's
// own values), and the albedo is tinted by what the mirrors reflect (`feat_tint`).
var<private> feat_albedo: vec3<f32>;
var<private> feat_normal: vec3<f32>;
var<private> feat_set: bool;
var<private> feat_tint: vec3<f32>;
// True while the guides may still move on to a mirror's reflection; false once they have landed.
var<private> feat_open: bool;

fn record_features(albedo: vec3<f32>, normal: vec3<f32>) {
    if !feat_set {
        feat_set = true;
        feat_albedo = clamp(albedo * feat_tint, vec3<f32>(0.0), vec3<f32>(1.0));
        feat_normal = normal;
    }
}

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn rnd() -> f32 {
    rng = pcg(rng);
    return f32(rng >> 8u) * (1.0 / 16777216.0);
}

fn finite3(c: vec3<f32>) -> bool {
    let b = bitcast<vec3<u32>>(c);
    let e = b & vec3<u32>(0x7f800000u);
    return all(e != vec3<u32>(0x7f800000u));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// ---- Geometry ---------------------------------------------------------------------------

struct Hit {
    t: f32,
    tri: u32,  // the triangle hit (global index), 0xffffffff for none
    body: u32, // the planet, ring or star hit (`NO_BODY` for none), see pathtrace_bodies.wgsl
    part: u32, // 1 = the body's ring
    inst: u32, // the instance that holds the triangle (see pathtrace_instances.wgsl)
}

fn is_miss(h: Hit) -> bool {
    return h.tri == 0xffffffffu && h.body == NO_BODY;
}

fn safe_dir(d: vec3<f32>) -> vec3<f32> {
    // Keep components off zero so the slab test never multiplies 0 by infinity.
    let s = select(vec3<f32>(-1.0), vec3<f32>(1.0), d >= vec3<f32>(0.0));
    return select(d, s * 1e-20, abs(d) < vec3<f32>(1e-20));
}

fn hit_box(n: Node, o: vec3<f32>, inv: vec3<f32>, t_max: f32) -> bool {
    let a = (n.lo - o) * inv;
    let b = (n.hi - o) * inv;
    let t0 = max(max(min(a.x, b.x), max(min(a.y, b.y), min(a.z, b.z))), 0.0);
    let t1 = min(t_max, min(max(a.x, b.x), min(max(a.y, b.y), max(a.z, b.z))));
    return t0 <= t1;
}

// Moller-Trumbore, both sides; -1 when missed.
fn hit_tri(t: Tri, o: vec3<f32>, d: vec3<f32>) -> f32 {
    let pv = cross(d, t.e2);
    let det = dot(t.e1.xyz, pv);
    if abs(det) < 1e-12 {
        return -1.0;
    }
    let s = (o - t.v0.xyz) / det;
    let u = dot(s, pv);
    let q = cross(s, t.e1.xyz);
    let w = dot(d, q);
    if u < 0.0 || w < 0.0 || u + w > 1.0 {
        return -1.0;
    }
    return dot(t.e2, q);
}

// Nearest hit of the scene: triangles, planets, stars and rings (any_hit = true: any blocker,
// for shadow rays). A ring is a cloud of particles seen as a translucent disc: the ray goes
// through it with the probability that its opacity leaves, so camera, bounces and shadow rays
// all see (and are shadowed by) a ring in proportion to its density.
fn trace(o: vec3<f32>, d: vec3<f32>, t_max: f32, any_hit: bool) -> Hit {
    var base = 0.0;
    for (var k = 0u; k < 8u; k = k + 1u) {
        let start = o + d * base;
        var h = trace_tris(start, d, t_max - base, any_hit);
        let nearer = trace_bodies(start, d, h.t);
        if nearer.body != NO_BODY {
            h = Hit(nearer.t, 0xffffffffu, nearer.body, nearer.part, 0u);
            if nearer.part == 1u && k < 7u {
                let b = bodies[nearer.body];
                use_body(b);
                let roll = rnd();
                if select(roll, ring_roll, ring_roll >= 0.0) >= ring_density(ring_radius(b, start + d * nearer.t - b.centre.xyz)) {
                    base = base + nearer.t + 1e-5 * (1.0 + length(start + d * nearer.t));
                    continue;
                }
            }
        }
        h.t = h.t + base;
        return h;
    }
    return Hit(t_max, 0xffffffffu, NO_BODY, 0u, 0u);
}

fn frame(n: vec3<f32>) -> mat3x3<f32> {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x);
    let bt = vec3<f32>(b, s + n.y * n.y * a, -n.y);
    return mat3x3<f32>(t, bt, n);
}

// ---- Surface ----------------------------------------------------------------------------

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
    return f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vdh, 5.0);
}

fn lambda_smith(x: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    return 0.5 * (sqrt(1.0 + a2 * (1.0 - x * x) / max(x * x, 1e-6)) - 1.0);
}

// Split-sum environment BRDF, analytic fit (Karis), as in the viewport.
fn env_brdf(ndv: f32, roughness: f32) -> vec2<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
    return vec2<f32>(-1.04, 1.04) * a004 + r.zw;
}

struct Surface {
    f0: vec3<f32>,
    diffuse: vec3<f32>, // weight of the Lambert lobe, already dimmed by the specular reflectance
    spec_albedo: vec3<f32>,
    ms: vec3<f32>,        // weight of the multiple-scattering lobe, F_ms (1 - E(mu_o)) / (1 - E_avg)
    ms_albedo: vec3<f32>, // what that lobe returns in all: F_ms (1 - E(mu_o))
    alpha: f32,
    roughness: f32,
    under: f32,    // share of the light that gets through the clear coat to the base (1 = none)
    coat: f32,     // clear-coat strength (0 = none)
    c_alpha: f32,  // its GGX alpha
    c_albedo: f32, // what the coat lobe returns in all, coat * (0.04 E + F90 term)
}

fn surface(s_in: Pbr, ndv: f32) -> Surface {
    let roughness = clamp(s_in.roughness, 0.05, 1.0);
    let f0 = mix(vec3<f32>(0.08 * s_in.specular), s_in.albedo, s_in.metallic);
    let eb = env_brdf(ndv, roughness);
    // Clear coat: a second dielectric layer (F0 = 4 %) on top; the base gets what it lets by.
    var coat = clamp(s_in.coat, 0.0, 1.0);
    var c_rough = 1.0;
    var c_albedo = 0.0;
    if coat > 0.0 {
        c_rough = clamp(s_in.coat_roughness, 0.03, 1.0);
        let ceb = env_brdf(ndv, c_rough);
        c_albedo = clamp(coat * (0.04 * ceb.x + ceb.y), 0.0, 1.0);
    }
    let under = 1.0 - c_albedo;
    let spec_albedo = clamp(f0 * eb.x + eb.y, vec3<f32>(0.0), vec3<f32>(1.0)) * under;
    // Light that bounced several times between microfacets (Kulla-Conty): F_avg is the Fresnel
    // term averaged over the hemisphere (Schlick), F_ms what survives the extra bounces.
    let e_o = lobe_albedo(ndv, roughness);
    let e_avg = lobe_albedo_mean(roughness);
    let f_avg = f0 + (vec3<f32>(1.0) - f0) / 21.0;
    let f_ms = f_avg * f_avg * e_avg / (vec3<f32>(1.0) - f_avg * (1.0 - e_avg));
    let ms_albedo = f_ms * (1.0 - e_o) * under;
    let ms = ms_albedo / max(1.0 - e_avg, 1e-3);
    // The diffuse layer gets what neither the single nor the multiple scattering returned
    // (nor the coat).
    let diffuse = s_in.albedo * (1.0 - s_in.metallic)
        * max(vec3<f32>(under) - spec_albedo - ms_albedo, vec3<f32>(0.0));
    return Surface(
        f0, diffuse, spec_albedo, ms, ms_albedo, roughness * roughness, roughness,
        under, coat, c_rough * c_rough, c_albedo,
    );
}

// The BRDF (without the cosine) for the light direction `l`.
fn brdf(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 1e-3);
    let h = normalize(l + v);
    let ndh = max(dot(n, h), 0.0);
    let vdh = max(dot(v, h), 0.0);
    let multiple = s.ms * (1.0 - lobe_albedo(ndl, s.roughness));
    var f = (s.diffuse + multiple) / PI
        + d_ggx(ndh, s.alpha) * v_smith(ndl, ndv, s.alpha) * fresnel(s.f0, vdh) * s.under;
    if s.coat > 0.0 {
        f = f + vec3<f32>(d_ggx(ndh, s.c_alpha) * v_smith(ndl, ndv, s.c_alpha) * coat_fresnel(s, vdh));
    }
    return f;
}

// Fresnel reflectance of the clear coat (4 % at normal incidence), times its strength.
fn coat_fresnel(s: Surface, vdh: f32) -> f32 {
    return s.coat * (0.04 + 0.96 * pow(1.0 - vdh, 5.0));
}

// ---- Path -------------------------------------------------------------------------------

struct Bounce {
    dir: vec3<f32>,
    weight: vec3<f32>, // BRDF * cosine / pdf, including the lobe choice; zero = absorbed
    sharp: bool,       // a specular lobe narrow enough to show the sky's stars (a reflection)
}

// Widest GGX alpha whose reflection still shows the stars: a point source seen through a
// broader lobe is hit so rarely that it would only add fireflies.
const STAR_ALPHA: f32 = 0.08;

// Picks the Lambert, the GGX or the clear-coat lobe and samples it.
fn bounce(s: Surface, n: vec3<f32>, v: vec3<f32>) -> Bounce {
    if luma(s.spec_albedo) + luma(s.diffuse) + luma(s.ms_albedo) + s.c_albedo <= 1e-6 {
        return Bounce(n, vec3<f32>(0.0), false);
    }
    let picks = lobe_prob(s);
    let p_spec = picks.x;
    let p_coat = picks.y;
    let tbn = frame(n);
    let r_lobe = rnd();
    if r_lobe >= p_spec + p_coat {
        // Cosine-weighted hemisphere: BRDF * cosine / pdf = diffuse weight (+ the multiple-
        // scattering lobe, which depends on the direction chosen).
        let r = sqrt(rnd());
        let phi = 2.0 * PI * rnd();
        let local = vec3<f32>(r * cos(phi), r * sin(phi), sqrt(max(1.0 - r * r, 0.0)));
        let multiple = s.ms * (1.0 - lobe_albedo(local.z, s.roughness));
        return Bounce(tbn * local, (s.diffuse + multiple) / (1.0 - p_spec - p_coat), false);
    }
    // Visible-normal sampling of GGX (Heitz 2018), for the coat's lobe or the base's.
    let coated = r_lobe < p_coat;
    let alpha = select(s.alpha, s.c_alpha, coated);
    let vl = transpose(tbn) * v;
    let vh = normalize(vec3<f32>(alpha * vl.x, alpha * vl.y, vl.z));
    let lensq = vh.x * vh.x + vh.y * vh.y;
    var t1v = vec3<f32>(1.0, 0.0, 0.0);
    if lensq > 0.0 {
        t1v = vec3<f32>(-vh.y, vh.x, 0.0) / sqrt(lensq);
    }
    let t2v = cross(vh, t1v);
    let r = sqrt(rnd());
    let phi = 2.0 * PI * rnd();
    let a = r * cos(phi);
    let k = 0.5 * (1.0 + vh.z);
    let b = (1.0 - k) * sqrt(max(1.0 - a * a, 0.0)) + k * r * sin(phi);
    let nh = a * t1v + b * t2v + sqrt(max(1.0 - a * a - b * b, 0.0)) * vh;
    let hl = normalize(vec3<f32>(alpha * nh.x, alpha * nh.y, max(nh.z, 0.0)));
    let h = tbn * hl;
    let l = reflect(-v, h);
    let ndl = dot(n, l);
    let ndv = max(dot(n, v), 1e-3);
    if ndl <= 0.0 {
        return Bounce(n, vec3<f32>(0.0), false);
    }
    let vdh = max(dot(v, h), 0.0);
    let lv = lambda_smith(ndv, alpha);
    let ll = lambda_smith(ndl, alpha);
    let g = (1.0 + lv) / (1.0 + lv + ll); // G2 / G1
    if coated {
        return Bounce(l, vec3<f32>(coat_fresnel(s, vdh) * g / p_coat), alpha <= STAR_ALPHA);
    }
    return Bounce(l, fresnel(s.f0, vdh) * (s.under * g / p_spec), alpha <= STAR_ALPHA);
}

// The surface is (nearly) all sharp reflection: a mirror, a polished metal. Its look is what it
// reflects, so the denoiser's guides must come from there. Decided from the surface alone (not
// from the lobe this sample drew), so a coated diffuse surface keeps its own guides.
fn is_mirror(s: Surface) -> bool {
    let total = luma(s.spec_albedo) + luma(s.diffuse) + luma(s.ms_albedo) + s.c_albedo;
    var sharp = 0.0;
    if s.alpha <= STAR_ALPHA {
        sharp = sharp + luma(s.spec_albedo);
    }
    if s.coat > 0.0 && s.c_alpha <= STAR_ALPHA {
        sharp = sharp + s.c_albedo;
    }
    return total > 1e-6 && sharp >= 0.9 * total;
}

// Ends dim paths and, from the fourth bounce on, thins the others out by Russian roulette
// (the survivors' weight grows to compensate). False = the path stops here.
fn survives(depth: u32, through: ptr<function, vec3<f32>>) -> bool {
    let peak = max((*through).x, max((*through).y, (*through).z));
    if peak <= 1e-4 {
        return false;
    }
    if depth >= 3u {
        let q = clamp(peak, 0.05, 1.0);
        if rnd() > q {
            return false;
        }
        *through = *through / q;
    }
    return true;
}

fn radiance(o_in: vec3<f32>, d_in: vec3<f32>) -> vec3<f32> {
    var o = o_in;
    var d = d_in;
    var through = vec3<f32>(1.0);
    var sum = vec3<f32>(0.0);
    // Density with which the last bounce chose its direction (for weighing it against the
    // explicit light sampling); unused for the camera ray.
    var prev_pb = 0.0;
    // The normal at the last vertex (zero in the fog): what the light tree's importance saw.
    var prev_n = vec3<f32>(0.0);
    // The sky sampled from the last surface (for weighing the halo its bounce finds).
    var prev_sky = Sky(false, vec3<f32>(0.0, 1.0, 0.0));
    // Length of the path so far: how wide a pixel's cone has grown (for the patterns' filtering).
    var travel = 0.0;
    // Every bounce so far was a sharp reflection (or there was none): the stars show.
    var mirror = true;
    let pixel = 2.0 * p.up.w / f32(p.image.y);
    for (var depth = 0u; depth <= p.limits.x; depth = depth + 1u) {
        let hit = trace(o, d, 1e30, false);
        let escaped = is_miss(hit);
        if medium_on() {
            // Does the ray scatter in the fog or a volume before it gets to the surface (or the sky)?
            let share = select(1.0, p.fog1.z, escaped);
            let reach = select(hit.t, 1e30, escaped);
            let event = fog_event(o, d, reach, share);
            if event.w > 0.5 {
                let x = event.xyz;
                let s = no_surface();
                record_features(med_rgb, vec3<f32>(0.0));
                feat_open = false;
                in_medium = true;
                air_lit = true;
                sum = sum + through * (direct(s, x, vec3<f32>(0.0), -d)
                    + direct_env(s, x, vec3<f32>(0.0), -d)
                    + direct_emissive(s, x, vec3<f32>(0.0), -d) + direct_star(s, x, vec3<f32>(0.0), -d)
                    + direct_glow(s, x, vec3<f32>(0.0), -d));
                in_medium = false;
                if depth == p.limits.x {
                    break;
                }
                through = through * med_rgb;
                if !survives(depth, &through) {
                    break;
                }
                let bent = hg_sample(d);
                prev_pb = hg(dot(bent, d));
                prev_n = vec3<f32>(0.0);
                prev_sky.on = false;
                mirror = false;
                d = bent;
                o = x;
                continue;
            }
        }
        // The planets' atmospheres along the segment: they add their halo and dim what lies beyond.
        let air = atmosphere_pass(o, d, select(hit.t, 1e30, escaped));
        var w_air = 1.0;
        if depth > 0u && prev_sky.on {
            let ps = sky_pdf(prev_sky, d);
            w_air = prev_pb * prev_pb / (prev_pb * prev_pb + ps * ps);
        }
        sum = sum + through * air.light * w_air;
        through = through * air.trans;
        if escaped {
            var w = 1.0;
            if depth > 0u && p.extra.y > 0u {
                let pl = env_pdf(d);
                w = prev_pb * prev_pb / (prev_pb * prev_pb + pl * pl);
            }
            // The stars are not sampled as light: they count in full, and only when the camera
            // sees them directly or through mirrors.
            let stars = select(vec3<f32>(0.0), star_field(d), mirror);
            let sky = env_radiance(d, depth > 0u);
            record_features(sky + stars, vec3<f32>(0.0));
            sum = sum + through * (sky * w + stars);
            break;
        }
        let x = o + d * hit.t;
        var ng: vec3<f32>;
        lift = vec3<f32>(0.0);
        var lay: Layered;
        var tag = 0u;
        var we = 1.0;
        var ring_far = false;
        if hit.body != NO_BODY {
            let b = bodies[hit.body];
            let rel = x - b.centre.xyz;
            if is_star(b) {
                // A star only emits; found by a bounce, it is weighed against `direct_star`.
                var ws = 1.0;
                if depth > 0u {
                    let pl = star_pdf(b, o);
                    ws = prev_pb * prev_pb / (prev_pb * prev_pb + pl * pl);
                }
                let glow = star_emit(b, normalize(rel), d);
                record_features(glow, vec3<f32>(0.0));
                sum = sum + through * glow * ws;
                break;
            }
            ng = select(surface_normal(b, normalize(to_unit(b, rel))), b.ay.xyz, hit.part == 1u);
            if dot(ng, d) > 0.0 {
                ng = -ng;
            }
            if hit.part == 1u {
                lay = ring_layers(b, rel, ng);
                // A ring is a thin sheet of particles that scatters light through itself as
                // well: now and then the path takes the far side, where the light that comes
                // from behind the ring (as seen from the camera) lands. The weights keep the
                // lit side as it was and give the far side `RING_TRANSMISSION` of it.
                if rnd() * (1.0 + RING_TRANSMISSION) > 1.0 {
                    ng = -ng;
                    lay.normal = -lay.normal;
                    ring_far = true;
                }
                through = through * (1.0 + RING_TRANSMISSION);
            } else {
                lay = planet_layers(b, ng, x);
                if depth > 0u {
                    // Its settlements are also sampled as a light: weigh the two strategies.
                    let pl = glow_pdf(hit.body, o, prev_n, x, ng, d, hit.t);
                    we = prev_pb * prev_pb / (prev_pb * prev_pb + pl * pl);
                }
            }
            cut_n = ng;
        } else {
            let tri = world_tri(hit.inst, hit.tri);
            let m = materials[u32(tri.v0.w)];
            ng = normalize(cross(tri.e1.xyz, tri.e2));
            let bary = hit_bary(tri, o, d);
            // The shading normal: smooth where the mesh asks for it, on the geometric normal's
            // side (a mirrored instance reverses the winding), else the geometric normal.
            var ns = smooth_normal(hit.inst, tri, bary);
            let curved = dot(ns, ns) > 0.0;
            if dot(ng, d) > 0.0 {
                ng = -ng;
            }
            // The corner normals follow the winding, not the ray: `side` turns them to face it.
            let side = select(1.0, -1.0, dot(ns, ng) < 0.0);
            ns = select(ng, ns * side, curved);
            lift = shadow_lift(hit.inst, tri, bary, side);
            cut_n = ns;
            // The material's layers at this point: colour, coat, grooves (bent normal), emission.
            lay = layers(m, tri, bary, ns, pixel * (travel + hit.t), abs(dot(ng, d)));
            tag = u32(tri.e1.w);
        }
        let n = lay.normal;
        record_features(lay.pbr.albedo, n);
        geo_n = ng;
        travel = travel + hit.t;
        if depth > 0u && tag > 0u {
            // A glowing triangle that is also sampled as a light: weigh the two strategies.
            let e = emitters[p.extra.x - 2u + tag];
            let pick = tree_pick(tag - 1u, o, prev_n);
            let pl = pick * hit.t * hit.t / (e.area * max(abs(dot(ng, d)), 1e-6));
            we = prev_pb * prev_pb / (prev_pb * prev_pb + pl * pl);
        }
        sum = sum + through * lay.emission * we;
        var v = -d;
        if ring_far {
            // Lit as if seen from the side of the normal (a Lambert sheet looks the same).
            v = v - 2.0 * n * dot(n, v);
        }
        let s = surface(lay.pbr, max(dot(n, v), 1e-3));
        air_lit = hit.body == NO_BODY;
        prev_sky = sky_of(x);
        sum = sum + through * (direct(s, x, n, v) + direct_env(s, x, n, v) + direct_emissive(s, x, n, v)
            + direct_star(s, x, n, v) + direct_glow(s, x, n, v) + direct_sky(s, x, n, v, prev_sky));
        if depth == p.limits.x {
            break;
        }
        let b = bounce(s, n, v);
        // Grooves can bend the normal so far that the new direction points into the surface.
        if dot(b.dir, ng) <= 0.0 {
            break;
        }
        through = through * b.weight;
        mirror = mirror && b.sharp;
        if feat_open {
            if b.sharp && is_mirror(s) {
                // Not the guides' last word: what the mirror shows comes next.
                feat_set = false;
                feat_tint = feat_tint * min(b.weight, vec3<f32>(1.0));
            } else {
                feat_open = false;
            }
        }
        if !survives(depth, &through) {
            break;
        }
        prev_pb = bsdf_pdf(s, n, v, b.dir);
        prev_n = n;
        o = x + ng * 2e-5 * (1.0 + length(x));
        d = b.dir;
    }
    return sum;
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= p.tile.z || gid.y >= p.tile.w {
        return;
    }
    let px = p.tile.x + gid.x;
    let py = p.tile.y + gid.y;
    let width = p.image.x;
    // Seeded by pixel, sample and seed only: the picture does not depend on the tiling.
    rng = pcg(pcg(px + py * width) ^ pcg(p.image.z * 0x9e3779b9u + p.image.w));
    let jx = rnd();
    let jy = rnd();
    let ndc = vec2<f32>(
        (f32(px) + jx) / f32(width) * 2.0 - 1.0,
        1.0 - (f32(py) + jy) / f32(p.image.y) * 2.0,
    );
    let dir = normalize(p.forward.xyz + p.right.xyz * (ndc.x * p.right.w) + p.up.xyz * (ndc.y * p.up.w));
    feat_set = false;
    feat_albedo = vec3<f32>(0.0);
    feat_normal = vec3<f32>(0.0);
    feat_tint = vec3<f32>(1.0);
    feat_open = true;
    var c = radiance(vec3<f32>(0.0), dir);
    if !finite3(c) {
        c = vec3<f32>(0.0);
    }
    let i = (py * width + px) * 3u;
    accum[i] = accum[i] + vec4<f32>(c, 1.0);
    let luma = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    accum[i + 1u] = accum[i + 1u] + vec4<f32>(feat_albedo, luma * luma);
    accum[i + 2u] = accum[i + 2u] + vec4<f32>(feat_normal, 0.0);
}
