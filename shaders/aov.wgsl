// Render passes (P6.5): the same geometry as the picture, written as data. Appended to
// `mesh_lit.wgsl` and the sphere, planet, star and ring files; drawn into an 8-bit target that is
// not gamma-encoded, so the shader writes the final code itself. `g.pass0.x` picks what:
// 0 = world normal, 1 = object ID (24 bits over RGB), 2 = emitted light (sRGB-encoded).
// The depth pass is the depth buffer of the normal pass; the occlusion pass is the occlusion
// shader over white. No sky, grid, outline or halo: only what the objects are.

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let v = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3<f32>(0.0031308));
}

// The object's identifier, one byte per channel (exact: k / 255 is stored as k).
fn aov_id() -> vec3<f32> {
    let id = obj.slots.w;
    return vec3<f32>(f32(id & 255u), f32((id >> 8u) & 255u), f32((id >> 16u) & 255u)) / 255.0;
}

fn aov_out(normal: vec3<f32>, emitted: vec3<f32>) -> vec4<f32> {
    if g.pass0.x < 0.5 {
        return vec4<f32>(normal * 0.5 + 0.5, 1.0);
    }
    if g.pass0.x < 1.5 {
        return vec4<f32>(aov_id(), 1.0);
    }
    return vec4<f32>(srgb_encode(emitted), 1.0);
}

// Meshes, plain and instanced.
@fragment
fn fs_aov(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let n = normalize(select(-in.normal, in.normal, front));
    let dux = dpdx(in.uv);
    let duy = dpdy(in.uv);
    let m = material_of_face(in.face);
    var emitted = m.emission.rgb * m.emission.w;
    if emission_active(m) {
        emitted = emitted * emission_cell(m, in.uv, dux, duy).mask;
    }
    return aov_out(n, emission_soft(emitted));
}

// Planets: the smooth sphere; the only light they emit is their cities, on the night side and
// under the clear sky.
@fragment
fn fs_aov_planet(in: SphereVsOut) -> SphereOut {
    let px = sphere_pixel(in.pos.xy);
    if !px.hit {
        discard;
    }
    var emitted = vec3<f32>(0.0);
    if g.pass0.x > 1.5 {
        let s = planet_surface(px.dir);
        let night = 1.0 - smoothstep(-0.02, 0.12, dot(px.normal, normalize(g.light.xyz)));
        emitted = vec3<f32>(1.0, 0.72, 0.38) * (2.0 * s.city * night) * (1.0 - cloud_density(px.dir));
    }
    return SphereOut(aov_out(px.normal, emitted), depth_of(px.rel));
}

@fragment
fn fs_aov_star(in: SphereVsOut) -> SphereOut {
    let px = sphere_pixel(in.pos.xy);
    if !px.hit {
        discard;
    }
    var emitted = vec3<f32>(0.0);
    if g.pass0.x > 1.5 {
        emitted = star_emission(px);
    }
    return SphereOut(aov_out(px.normal, emitted), depth_of(px.rel));
}

// Rings are translucent in the picture; here they are in or out (opaque where denser than a
// half), so that they have a depth, a normal and an identifier of their own.
@fragment
fn fs_aov_ring(in: RingVsOut) -> @location(0) vec4<f32> {
    if ring_density(length(in.local.xz)) < 0.5 {
        discard;
    }
    return aov_out(normalize(world_normal(vec3<f32>(0.0, 1.0, 0.0))), vec3<f32>(0.0));
}
