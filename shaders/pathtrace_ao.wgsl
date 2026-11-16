// Ambient occlusion of the path tracer (P7.5): how much of the sky above a point the nearby
// geometry leaves open, measured with rays instead of the viewport's depth buffer. Joined with
// `pathtrace.wgsl` and its companions; entry point `ao_main` shares the tracer's bindings.
//
// Each dispatch is one sample per pixel: a camera ray through a jittered point of the pixel (so
// edges are anti-aliased and the passes are averaged, like the viewport's AO export), and from
// what it hits one ray with a cosine-weighted direction on the hemisphere of the *facet's*
// normal (the viewport's AO reads the normal from the depth buffer, so it is flat too: the
// smooth normal would send rays under the facets of a coarse mesh and darken it). The ray is
// `p.ao.x` long: a blocker beyond it does not count, a ring blocks in proportion to its density.
// The sum of the visibilities (1 = open) goes in `accum.x` and the sample count in `accum.y`;
// a pixel that sees nothing is open (the viewport's AO is white on the background).

@compute @workgroup_size(8, 8)
fn ao_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= p.tile.z || gid.y >= p.tile.w {
        return;
    }
    let px = p.tile.x + gid.x;
    let py = p.tile.y + gid.y;
    let width = p.image.x;
    // Seeded by pixel, sample and seed only: the picture does not depend on the tiling.
    rng = pcg(pcg(px + py * width) ^ pcg(p.image.z * 0x9e3779b9u + p.image.w));
    let ndc = vec2<f32>(
        (f32(px) + rnd()) / f32(width) * 2.0 - 1.0,
        1.0 - (f32(py) + rnd()) / f32(p.image.y) * 2.0,
    );
    let d = normalize(p.forward.xyz + p.right.xyz * (ndc.x * p.right.w) + p.up.xyz * (ndc.y * p.up.w));
    ring_roll = -1.0;
    let hit = trace(vec3<f32>(0.0), d, 1e30, false);
    var visibility = 1.0;
    if !is_miss(hit) {
        let x = d * hit.t;
        var n: vec3<f32>;
        if hit.body != NO_BODY {
            let b = bodies[hit.body];
            if hit.part == 1u {
                n = b.ay.xyz;
            } else {
                n = surface_normal(b, normalize(to_unit(b, x - b.centre.xyz)));
            }
        } else {
            let tri = world_tri(hit.inst, hit.tri);
            n = normalize(cross(tri.e1.xyz, tri.e2));
        }
        if dot(n, d) > 0.0 {
            n = -n;
        }
        // Cosine-weighted direction (Malley: a point of the disc lifted onto the hemisphere).
        let r = sqrt(rnd());
        let phi = 6.2831853 * rnd();
        let local = vec3<f32>(r * cos(phi), r * sin(phi), sqrt(max(1.0 - r * r, 0.0)));
        let o = x + n * 2e-5 * (1.0 + length(x));
        let blocker = trace(o, frame(n) * local, p.ao.x, true);
        if !is_miss(blocker) {
            visibility = 0.0;
        }
    }
    let i = (py * width + px) * 3u;
    accum[i] = accum[i] + vec4<f32>(visibility, 1.0, 0.0, 0.0);
}
