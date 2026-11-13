// Atmosphere halo of a planet: the shell (the planet's sphere scaled by the shell radius) is an
// analytic impostor (see sphere.wgsl) whose pixels march a camera ray through the air between
// the planet and the shell, adding single scattering of the key light. Premultiplied alpha:
// colour = in-scattered light, alpha = 1 - transmittance. Works from outside the shell and from
// inside it (the camera in the air): the ray then starts at the eye.
// `atmosphere_shell` of `crates/space3d-spacekit/src/atmosphere.rs` gives the shell radius.
// Drawn in the second pass (`flare.rs`), which reads the scene depth (`scene_depth`, star.wgsl).
// Appended to mesh_lit.wgsl (object block), sphere.wgsl and noise.wgsl.

@fragment
fn fs_atmosphere(in: SphereVsOut) -> @location(0) vec4<f32> {
    let rp = sphere_radius();
    let ra = rp * obj.planet2.w;
    let thickness = ra - rp;
    let alt_shell = obj.params.w - thickness; // < 0 inside the shell
    let centre = obj.model[3].xyz;
    let dir = pixel_ray(in.pos.xy);
    let b = dot(centre, dir);
    let h = length(cross(centre, dir));
    let disc = (ra - h) * (ra + h);
    if disc <= 0.0 || (alt_shell > 0.0 && b <= 0.0) {
        discard;
    }
    let root = sqrt(disc);
    let q = alt_shell * (2.0 * ra + alt_shell); // |centre|^2 - ra^2, exact
    var t0 = 0.0;
    if alt_shell > 0.0 {
        t0 = q / (b + root);
    }
    // Far side of the shell: b + root, written without cancelling when b < 0.
    var t1 = b + root;
    if b < 0.0 {
        t1 = -q / (root - b);
    }
    // The planet cuts the ray short.
    let tp = sphere_near(centre, rp, obj.params.w, dir);
    if tp > 0.0 {
        t1 = min(t1, tp);
    }
    // Nearer geometry (a ship in the air, a planet in front) cuts the ray short; the sky
    // (cleared depth 0) does not.
    let scene = textureLoad(scene_depth, vec2<i32>(in.pos.xy), 0);
    if scene > 0.0 {
        t1 = min(t1, g.forward.w / (scene * dot(dir, g.forward.xyz)));
    }
    if t1 <= t0 {
        discard;
    }
    let oc = -centre; // eye relative to the planet's centre
    let l = normalize(g.light.xyz);
    let steps = 14;
    let ds = (t1 - t0) / f32(steps);
    let kappa = 2.5 / thickness;
    let cos_view = dot(dir, l);
    let phase = 0.6 + 0.4 * cos_view * cos_view;
    let sun = g.key_color.rgb * 1.3;
    var transmittance = 1.0;
    var light = vec3<f32>(0.0);
    for (var i = 0; i < steps; i++) {
        let p = oc + dir * (t0 + (f32(i) + 0.5) * ds);
        let r = length(p);
        let alt = clamp((r - rp) / thickness, 0.0, 1.0);
        let density = exp(-alt * 5.0) * (1.0 - alt);
        let mu = dot(p / r, l);
        // Sunlit side, reaching a little past the terminator, reddened right at the terminator.
        let lit = smoothstep(-0.25, 0.35, mu);
        let twilight = exp(-mu * mu * 18.0);
        let tint = mix(obj.atmo.rgb, vec3<f32>(1.0, 0.45, 0.2), twilight * 0.55);
        let optical = density * ds * kappa;
        light += tint * sun * (lit * phase * optical * transmittance);
        transmittance *= exp(-optical);
    }
    return vec4<f32>(light, 1.0 - transmittance);
}
