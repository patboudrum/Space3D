// Rings of a planet: a flat quad in the planet's equatorial plane (y = 0 in planet space, units of
// the planet's radius), blended over the scene. Opacity and colour come from the radius alone;
// the planet blocks the light on the ring and the ring blocks it on the planet. Mirror of
// `crates/space3d-spacekit/src/ring.rs`: keep them in step.
// Appended to mesh_lit.wgsl (object block) and noise.wgsl.

fn ring_bands(t: f32) -> vec2<f32> {
    let off = obj.planet0.yzw;
    let fine = value_noise(vec3<f32>(t * 16.0 + off.x, off.y, off.z));
    let coarse = value_noise(vec3<f32>(t * 5.0 + off.x + 11.0, off.y + 3.0, off.z + 5.0));
    return vec2<f32>(fine, coarse);
}

fn ring_density(r: f32) -> f32 {
    let t = (r - obj.ring0.y) / (obj.ring0.z - obj.ring0.y);
    if obj.ring0.x <= 0.0 || t < 0.0 || t > 1.0 {
        return 0.0;
    }
    let b = ring_bands(t);
    let edge = smoothstep(0.0, 0.04, t) * (1.0 - smoothstep(0.94, 1.0, t));
    let body = smoothstep(0.15, 0.85, 0.6 * b.y + 0.4 * b.x);
    let gap_at = 0.4 + 0.35 * obj.planet0.y / 64.0;
    let gap = 1.0 - smoothstep(0.012, 0.03, abs(t - gap_at));
    return clamp(edge * (0.3 + 0.7 * body) * (1.0 - 0.95 * gap) * obj.ring0.x * 1.25, 0.0, 1.0);
}

fn planet_shadow_on_ring(p: vec3<f32>, to_light: vec3<f32>) -> f32 {
    let along = dot(p, to_light);
    if along >= 0.0 {
        return 1.0;
    }
    let dist2 = dot(p, p) - along * along;
    return smoothstep(0.94, 1.04, sqrt(max(dist2, 0.0)));
}

fn ring_shadow_on_planet(dir: vec3<f32>, to_light: vec3<f32>) -> f32 {
    if abs(to_light.y) < 1e-4 {
        return 0.0;
    }
    let t = -dir.y / to_light.y;
    if t <= 0.0 {
        return 0.0;
    }
    let hit = dir + to_light * t;
    let lit = smoothstep(0.0, 0.2, dot(dir, to_light));
    return ring_density(length(hit.xz)) * lit;
}

struct RingVsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec3<f32>, // planet space
    @location(1) rel: vec3<f32>,   // camera-relative world position
}

@vertex
fn vs_ring(@builtin(vertex_index) i: u32) -> RingVsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[i] * obj.ring0.z;
    var o: RingVsOut;
    o.local = vec3<f32>(c.x, 0.0, c.y);
    let rel = obj.model * vec4<f32>(o.local, 1.0);
    o.pos = g.view_proj * rel;
    o.rel = rel.xyz;
    return o;
}

@fragment
fn fs_ring(in: RingVsOut) -> @location(0) vec4<f32> {
    let r = length(in.local.xz);
    let alpha = ring_density(r);
    if alpha <= 0.002 {
        discard;
    }
    let n = normalize(world_normal(vec3<f32>(0.0, 1.0, 0.0)));
    let l = normalize(g.light.xyz);
    let v = normalize(-in.rel);
    let to_light = normalize(transpose(mat3x3<f32>(obj.model[0].xyz, obj.model[1].xyz, obj.model[2].xyz)) * l);
    let sun = planet_shadow_on_ring(in.local, to_light);
    let t = clamp((r - obj.ring0.y) / (obj.ring0.z - obj.ring0.y), 0.0, 1.0);
    let colour = min(obj.ring1.rgb * mix(0.8, 1.2, ring_bands(t).x), vec3<f32>(1.0));
    // A cloud of particles lit from either side; seen from the unlit side it is only translucent.
    let ndl = dot(n, l);
    let same_side = ndl * dot(n, v) > 0.0;
    let lit = (0.15 + 0.85 * sqrt(abs(ndl))) * select(0.4 * (1.0 - alpha), 1.0, same_side);
    let light = g.ambient_up.rgb * 0.8 + g.key_color.rgb * (lit * sun);
    return vec4<f32>(colour * light, alpha);
}
