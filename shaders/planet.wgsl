// Procedural planets, drawn on a smooth unit sphere mesh scaled by the node (the radius is the
// node's scale). The surface itself (`planet_surface`, `cloud_density`) lives in
// `planet_surface.wgsl`, shared with the path tracer.
// Appended to mesh_lit.wgsl (object block, `shade`, `world_normal`), noise.wgsl, planet_surface.wgsl
// and eclipse.wgsl.

@fragment
fn fs_planet(in: SphereVsOut) -> SphereOut {
    let px = sphere_pixel(in.pos.xy);
    if !px.hit {
        discard;
    }
    let dir = px.dir;
    let s = planet_surface(dir);
    // Bend the normal along the slope of the relief (finite differences on the sphere).
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(dir.y) > 0.99);
    let t1 = normalize(cross(dir, up));
    let t2 = cross(dir, t1);
    let e = 0.01;
    let h1 = planet_surface(normalize(dir + t1 * e)).height;
    let h2 = planet_surface(normalize(dir + t2 * e)).height;
    let slope = ((h1 - s.height) * t1 + (h2 - s.height) * t2) / e;
    let local = normalize(dir - slope * obj.planet1.y * 0.6);
    let n = normalize(world_normal(local));
    let flat_n = normalize(world_normal(dir));
    let l = body_light();
    // Clouds shade the ground under them, offset towards the light, and hide the city lights.
    let to_light = normalize(to_unit(l));
    let cloud = cloud_density(dir);
    var shadow = 0.0;
    if obj.planet2.x > 0.0 {
        shadow = cloud_density(normalize(dir + to_light * 0.04));
    }
    var albedo = s.albedo * (1.0 - 0.55 * shadow);
    if obj.params.x > 0.5 {
        albedo = mix(albedo, vec3<f32>(0.80, 0.52, 0.28), 0.18);
    }
    // The ring blocks part of the light on the lit side.
    var sun = 1.0;
    if obj.ring0.x > 0.0 {
        sun = 1.0 - 0.85 * ring_shadow_on_planet(dir, to_light);
    }
    // Another body in the way of the light (a moon, the ring of a neighbour) shades the ground.
    let shaded_by = u32(obj.atmo.w);
    if shaded_by != 0u {
        sun = sun * eclipse(px.rel, l, shaded_by, body_light_radius());
    }
    let ground = shade(n, albedo, 0.0, s.roughness, px.rel) * sun;
    let night = 1.0 - smoothstep(-0.02, 0.12, dot(flat_n, l));
    let lights = vec3<f32>(1.0, 0.72, 0.38) * (2.0 * s.city * night);
    let cloud_lit = shade(flat_n, vec3<f32>(0.95), 0.0, 0.9, px.rel) * sun;
    return SphereOut(vec4<f32>(mix(ground + lights, cloud_lit, cloud), 1.0), depth_of(px.rel));
}
