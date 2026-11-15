// Planets, rings and stars in the path tracer: exact spheres and discs, no triangles. A planet's
// surface and a ring's bands are the viewport's own functions (`planet_surface.wgsl`,
// `ring_surface.wgsl`, joined before this file), reading the planet block of the private `obj`
// declared below instead of the viewport's object uniform. A star is an opaque, emissive sphere
// that is also sampled as a light (a cone of directions, weighed against the bounces by MIS).
// A planet is an ellipsoid when its node is scaled unevenly: everything below works in the
// "unit space" where it is the unit sphere (a world vector in the body's axes, divided by the
// semi-axes), and normals go back through the inverse transpose (`surface_normal`).
// Joined with `noise.wgsl` and `pathtrace.wgsl` (`Hit`, `Pbr`, `Layered`, `Surface`).

const NO_BODY: u32 = 0xffffffffu;
const MAX_BODIES: u32 = 32u;
// Share of the light a ring sends through itself, relative to what it reflects.
const RING_TRANSMISSION: f32 = 0.5;

// One planet or star; positions relative to the eye. `ax.w` = 1 for a star.
struct Body {
    centre: vec4<f32>, // xyz = centre, w = largest semi-axis
    ax: vec4<f32>,     // the body's own axes in the world (unit vectors); the ring is in its xz plane
    ay: vec4<f32>,
    az: vec4<f32>,
    semi: vec4<f32>,   // xyz = semi-axes along ax / ay / az (all equal for a sphere and a star)
    planet0: vec4<f32>, // the viewport's planet block (see space3d-render `planet_block`)
    planet1: vec4<f32>, // star: x = intensity, y = granulation
    planet2: vec4<f32>,
    pal0: vec4<f32>,    // star: rgb = radiance at the centre of the disc
    pal1: vec4<f32>,
    pal2: vec4<f32>,
    ring0: vec4<f32>,
    ring1: vec4<f32>,
    atmo: vec4<f32>,   // rgb = atmosphere colour (planet2.y = its strength, planet2.w = shell radius / radius)
}

@group(0) @binding(9) var<uniform> bodies: array<Body, 32>;

// The part of the viewport's object block the shared surface functions read.
struct PlanetBlock {
    planet0: vec4<f32>,
    planet1: vec4<f32>,
    planet2: vec4<f32>,
    pal0: vec4<f32>,
    pal1: vec4<f32>,
    pal2: vec4<f32>,
    ring0: vec4<f32>,
}

var<private> obj: PlanetBlock;

fn use_body(b: Body) {
    obj = PlanetBlock(b.planet0, b.planet1, b.planet2, b.pal0, b.pal1, b.pal2, b.ring0);
}

fn is_star(b: Body) -> bool {
    return b.ax.w > 0.5;
}

fn to_local(b: Body, v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(b.ax.xyz, v), dot(b.ay.xyz, v), dot(b.az.xyz, v));
}

fn to_world(b: Body, v: vec3<f32>) -> vec3<f32> {
    return b.ax.xyz * v.x + b.ay.xyz * v.y + b.az.xyz * v.z;
}

// A world vector in the body's unit space (where it is the unit sphere); no length is kept.
fn to_unit(b: Body, v: vec3<f32>) -> vec3<f32> {
    return to_local(b, v) / b.semi.xyz;
}

// The world normal of the ellipsoid where its unit-space normal is `n_unit`.
fn surface_normal(b: Body, n_unit: vec3<f32>) -> vec3<f32> {
    return normalize(to_world(b, n_unit / b.semi.xyz));
}

// ---- Intersection -----------------------------------------------------------------------

// Nearest crossing of the ellipsoid ahead of the ray (the far one from inside); -1 when missed.
// Solved in unit space, where the distance along the ray is unchanged by the stretch.
fn sphere_hit(b: Body, o: vec3<f32>, d: vec3<f32>) -> f32 {
    let ou = to_unit(b, o - b.centre.xyz);
    let du = to_unit(b, d);
    let dd = dot(du, du);
    let t_mid = -dot(ou, du) / dd;
    let q = ou + du * t_mid; // the ray's closest point to the centre: no cancellation far away
    let disc = (1.0 - dot(q, q)) / dd;
    if disc < 0.0 {
        return -1.0;
    }
    let s = sqrt(disc);
    if t_mid - s > 1e-6 {
        return t_mid - s;
    }
    if t_mid + s > 1e-6 {
        return t_mid + s;
    }
    return -1.0;
}

// Distance of a point (relative to the centre) from the planet's axis, in planet radii (the
// ring follows the equator, so it is an ellipse when the planet's `x` and `z` differ).
fn ring_radius(b: Body, rel: vec3<f32>) -> f32 {
    let local = to_local(b, rel);
    return length(vec2<f32>(local.x / b.semi.x, local.z / b.semi.z));
}

// Where the ray crosses the ring's annulus (its opacity not considered); -1 when it does not.
fn ring_hit(b: Body, o: vec3<f32>, d: vec3<f32>) -> f32 {
    let dn = dot(b.ay.xyz, d);
    if b.ring0.x <= 0.0 || abs(dn) < 1e-9 {
        return -1.0;
    }
    let t = -dot(b.ay.xyz, o - b.centre.xyz) / dn;
    if t <= 1e-6 {
        return -1.0;
    }
    let r = ring_radius(b, o + d * t - b.centre.xyz);
    if r < b.ring0.y || r > b.ring0.z {
        return -1.0;
    }
    return t;
}

// Nearest planet, ring or star closer than `t_max`: its distance, index and part (1 = ring).
struct BodyHit {
    t: f32,
    body: u32,
    part: u32,
}

fn trace_bodies(o: vec3<f32>, d: vec3<f32>, t_max: f32) -> BodyHit {
    var best = BodyHit(t_max, NO_BODY, 0u);
    for (var i = 0u; i < min(p.limits.w, MAX_BODIES); i = i + 1u) {
        let b = bodies[i];
        let ts = sphere_hit(b, o, d);
        if ts > 0.0 && ts < best.t {
            best = BodyHit(ts, i, 0u);
        }
        let tr = ring_hit(b, o, d);
        if tr > 0.0 && tr < best.t {
            best = BodyHit(tr, i, 1u);
        }
    }
    return best;
}

// ---- Shading ----------------------------------------------------------------------------

// Radiance a star's surface sends along `-d` (`d` points from the viewer to the surface point
// whose unit normal is `n`): granules and cool spots, limb darkening. Mirror of `star_emission`
// in `star.wgsl`, in radiance (no compression for the display).
fn star_emit(b: Body, n: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    let dir = to_local(b, n);
    let mu = clamp(dot(n, -d), 0.0, 1.0);
    let cells = fbm(dir * 9.0 + b.planet0.yzw);
    let slow = fbm(dir * 2.5 + b.planet0.yzw * 0.5 + 11.0);
    let spots = smoothstep(0.60, 0.70, slow);
    let surface = max(1.0 + b.planet1.y * ((cells - 0.5) * 1.3 - spots * 0.8), 0.05);
    let limb = 1.0 - 0.65 * (1.0 - mu);
    return b.pal0.rgb * (surface * limb);
}

// Direction towards the scene's main light from `x` (zero if there is none): the first lamp,
// else the first star. Only the planets' night side depends on it (city lights, cloud shadows).
fn main_light(x: vec3<f32>) -> vec3<f32> {
    return main_light_ray(x).xyz;
}

// `main_light` with the distance to its source in `w` (0 when it is at infinity or absent).
fn main_light_ray(x: vec3<f32>) -> vec4<f32> {
    if p.limits.y > 0u {
        let l = lights[0];
        if l.place.w < 0.5 {
            return vec4<f32>(normalize(l.place.xyz), 0.0);
        }
        let to = l.place.xyz - x;
        return vec4<f32>(normalize(to), length(to));
    }
    for (var i = 0u; i < min(p.limits.w, MAX_BODIES); i = i + 1u) {
        if is_star(bodies[i]) {
            let to = bodies[i].centre.xyz - x;
            return vec4<f32>(normalize(to), length(to));
        }
    }
    return vec4<f32>(0.0);
}

// The light of the settlements where the ground has density `city`, under `cloud`, on a surface
// of outward normal `n` when the main light comes from `l` (zero: none, so it is night
// everywhere). It shines on the night side only. Shared by the surface the camera and the
// bounces see (`planet_layers`) and by the glow sampled as a light (`pathtrace_glow.wgsl`).
fn city_glow(city: f32, cloud: f32, n: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    var night = 1.0;
    if dot(l, l) > 0.5 {
        night = 1.0 - smoothstep(-0.02, 0.12, dot(n, l));
    }
    return vec3<f32>(1.0, 0.72, 0.38) * (2.0 * city * night * (1.0 - cloud));
}

// A planet's surface at the world point `x`, whose geometric normal facing the ray is `n`: the
// viewport's colour, relief-bent normal, clouds and city lights. The surface is looked up by the
// point's direction in unit space (an ellipsoid wears the sphere's map, stretched with it).
fn planet_layers(b: Body, n: vec3<f32>, x: vec3<f32>) -> Layered {
    use_body(b);
    let dir = normalize(to_unit(b, x - b.centre.xyz));
    // The normals below are outward; `n` faces the ray, which comes from inside the planet when
    // it points the other way.
    let side = select(1.0, -1.0, dot(n, surface_normal(b, dir)) < 0.0);
    let s = planet_surface(dir);
    // Bend the normal along the slope of the relief (finite differences on the sphere).
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(dir.y) > 0.99);
    let t1 = normalize(cross(dir, up));
    let t2 = cross(dir, t1);
    let e = 0.01;
    let h1 = planet_surface(normalize(dir + t1 * e)).height;
    let h2 = planet_surface(normalize(dir + t2 * e)).height;
    let slope = ((h1 - s.height) * t1 + (h2 - s.height) * t2) / e;
    let bumped = surface_normal(b, normalize(dir - slope * obj.planet1.y * 0.6)) * side;
    let l = main_light(x);
    let has_light = dot(l, l) > 0.5;
    // Clouds shade the ground under them, offset towards the light, and hide the city lights.
    let cloud = cloud_density(dir);
    var shadow = 0.0;
    if obj.planet2.x > 0.0 && has_light {
        shadow = cloud_density(normalize(dir + normalize(to_unit(b, l)) * 0.04));
    }
    let albedo = mix(s.albedo * (1.0 - 0.55 * shadow), vec3<f32>(0.95), cloud);
    let rough = mix(s.roughness, 0.9, cloud);
    let city = city_glow(s.city, cloud, n, l);
    return Layered(Pbr(albedo, 0.0, rough, 0.5, 0.0, 0.0), normalize(mix(bumped, n, cloud)), city);
}

// A ring's particles at `rel` (relative to the planet's centre): a rough, dull surface of the
// ring's colour (its opacity was decided by the ray, see `trace`). `n` faces the ray.
fn ring_layers(b: Body, rel: vec3<f32>, n: vec3<f32>) -> Layered {
    use_body(b);
    let r = ring_radius(b, rel);
    let t = clamp((r - b.ring0.y) / (b.ring0.z - b.ring0.y), 0.0, 1.0);
    let colour = min(b.ring1.rgb * mix(0.8, 1.2, ring_bands(t).x), vec3<f32>(1.0));
    return Layered(Pbr(colour, 0.0, 1.0, 0.0, 0.0, 0.0), n, vec3<f32>(0.0));
}

// ---- Stars as lights --------------------------------------------------------------------

// Solid angle of a ball of radius `r` seen from `dist`, as `1 - cos` of its half angle and
// the angle itself; written without cancellation for far, small stars.
fn cone_of(r: f32, dist: f32) -> vec2<f32> {
    let sin2 = min(r * r / (dist * dist), 1.0);
    let cos_max = sqrt(1.0 - sin2);
    let one_minus = sin2 / (1.0 + cos_max);
    return vec2<f32>(one_minus, 2.0 * PI * one_minus);
}

// One shadow ray towards every star: a direction drawn inside the cone the star covers, light
// weighed against the bounce that could have found the star as well.
fn direct_star(s: Surface, x: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
    var total = vec3<f32>(0.0);
    for (var i = 0u; i < min(p.limits.w, MAX_BODIES); i = i + 1u) {
        let b = bodies[i];
        if !is_star(b) {
            continue;
        }
        let to = b.centre.xyz - x;
        let dist = length(to);
        if dist <= b.centre.w * 1.001 {
            continue;
        }
        let cone = cone_of(b.centre.w, dist);
        let cz = 1.0 - rnd() * cone.x;
        let sz = sqrt(max(1.0 - cz * cz, 0.0));
        let phi = 2.0 * PI * rnd();
        let l = frame(to / dist) * vec3<f32>(sz * cos(phi), sz * sin(phi), cz);
        if cos_term(n, l) <= 0.0 {
            continue;
        }
        let t = sphere_hit(b, x, l);
        if t <= 0.0 {
            continue;
        }
        let seen = visibility(x, n, l, t * 0.999);
        if seen <= 0.0 {
            continue;
        }
        let le = star_emit(b, normalize(x + l * t - b.centre.xyz), l);
        let pl = 1.0 / cone.y;
        let pb = sample_pdf(s, n, v, l);
        total = total + scatter(s, n, v, l) * le * (seen * air_transmit(x, l, t * 0.999)) * (pl / (pl * pl + pb * pb));
    }
    return total;
}

// Density with which `direct_star` would have drawn the direction from `o` to the star `b`.
fn star_pdf(b: Body, o: vec3<f32>) -> f32 {
    return 1.0 / cone_of(b.centre.w, length(b.centre.xyz - o)).y;
}
