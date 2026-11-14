// Rings of a planet: a flat quad in the planet's equatorial plane (y = 0 in planet space, units of
// the planet's radius), blended over the scene. Opacity and colour come from the radius alone
// (`ring_surface.wgsl`, shared with the path tracer); the planet blocks the light on the ring and
// the ring blocks it on the planet, and the other bodies of the scene eclipse it.
// Appended to mesh_lit.wgsl (object block), noise.wgsl, ring_surface.wgsl and eclipse.wgsl.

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
    let l = body_light();
    let v = normalize(-in.rel);
    let to_light = normalize(to_unit(l));
    var sun = planet_shadow_on_ring(in.local, to_light);
    // So does another body in the way of the light (a moon, the ring of a neighbour).
    let shaded_by = u32(obj.atmo.w);
    if shaded_by != 0u {
        sun = sun * eclipse(in.rel, l, shaded_by, body_light_radius());
    }
    let t = clamp((r - obj.ring0.y) / (obj.ring0.z - obj.ring0.y), 0.0, 1.0);
    let colour = min(obj.ring1.rgb * mix(0.8, 1.2, ring_bands(t).x), vec3<f32>(1.0));
    // A cloud of particles lit from either side; seen from the unlit side it is only translucent.
    let ndl = dot(n, l);
    let same_side = ndl * dot(n, v) > 0.0;
    let lit = (0.15 + 0.85 * sqrt(abs(ndl))) * select(0.4 * (1.0 - alpha), 1.0, same_side);
    let light = g.ambient_up.rgb * 0.8 + g.key_color.rgb * (lit * sun);
    return vec4<f32>(colour * light, alpha);
}
