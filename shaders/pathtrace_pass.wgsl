// Data passes of the path tracer (P7.5): what the camera ray meets first, written as data rather
// than light. One ray through the centre of each pixel, no jitter and no averaging, so no pixel
// ever mixes two objects (the viewport's data passes do the same, `aov.wgsl`). Joined with
// `pathtrace.wgsl` and its companions; entry point `pass_main` shares the tracer's bindings and
// writes `accum` as three `vec4` per pixel:
//   (world normal, depth), (emitted radiance, 0), (object identifier as a float, 0, 0, 0).
//
// Conventions follow the viewport's passes: the normal is the surface's, in the world, without
// the hull's grooves (a single sample per pixel would alias them) but smooth where the mesh is
// shaded smooth; depth is the distance along the camera's axis; a ring counts where it is
// denser than a half, and its normal is the ring plane's (not turned to face the ray); no sky,
// fog or halo. Nothing hit: normal 0, emission 0, depth 1e30.

@compute @workgroup_size(8, 8)
fn pass_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= p.tile.z || gid.y >= p.tile.w {
        return;
    }
    let px = p.tile.x + gid.x;
    let py = p.tile.y + gid.y;
    let width = p.image.x;
    let ndc = vec2<f32>(
        (f32(px) + 0.5) / f32(width) * 2.0 - 1.0,
        1.0 - (f32(py) + 0.5) / f32(p.image.y) * 2.0,
    );
    let d = normalize(p.forward.xyz + p.right.xyz * (ndc.x * p.right.w) + p.up.xyz * (ndc.y * p.up.w));
    ring_roll = 0.5;
    let hit = trace(vec3<f32>(0.0), d, 1e30, false);
    var normal = vec3<f32>(0.0);
    var emission = vec3<f32>(0.0);
    var depth = 1e30;
    var id = 0u;
    if !is_miss(hit) {
        depth = hit.t * dot(d, p.forward.xyz);
        let x = d * hit.t;
        if hit.body != NO_BODY {
            let b = bodies[hit.body];
            id = u32(b.az.w);
            let rel = x - b.centre.xyz;
            if hit.part == 1u {
                normal = b.ay.xyz;
            } else {
                var ng = surface_normal(b, normalize(to_unit(b, rel)));
                if dot(ng, d) > 0.0 {
                    ng = -ng;
                }
                normal = ng;
                if is_star(b) {
                    emission = star_emit(b, ng, d);
                } else {
                    emission = planet_layers(b, ng, x).emission;
                }
            }
        } else {
            let tri = world_tri(hit.inst, hit.tri);
            id = hit_id(hit.inst, hit.tri);
            let bary = hit_bary(tri, vec3<f32>(0.0), d);
            var ng = normalize(cross(tri.e1.xyz, tri.e2));
            let ns = smooth_normal(hit.inst, tri, bary);
            if dot(ng, d) > 0.0 {
                ng = -ng;
            }
            // The corner normals follow the winding, not the ray: turn them to face it.
            let side = select(1.0, -1.0, dot(ns, ng) < 0.0);
            normal = select(ng, ns * side, dot(ns, ns) > 0.0);
            emission = emitted_at(materials[u32(tri.v0.w)], tri, bary.x, bary.y);
        }
    }
    let i = (py * width + px) * 3u;
    accum[i] = vec4<f32>(normal, depth);
    accum[i + 1u] = vec4<f32>(emission, 0.0);
    // Exact: identifiers have 24 bits, which a float holds.
    accum[i + 2u] = vec4<f32>(f32(id), 0.0, 0.0, 0.0);
}
