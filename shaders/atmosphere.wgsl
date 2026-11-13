// Atmosphere halo of a planet: a shell sphere (the planet's sphere scaled by the shell radius)
// whose pixels march a camera ray through the air between the planet and the shell, adding
// single scattering of the key light. Premultiplied alpha: colour = in-scattered light,
// alpha = 1 - transmittance. Only drawn from outside the shell (front faces).
// `atmosphere_shell` of `crates/space3d-spacekit/src/atmosphere.rs` gives the shell radius.
// Appended to mesh_lit.wgsl (object block) and noise.wgsl.

struct AtmoVsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>, // camera-relative world position of the shell
}

@vertex
fn vs_atmosphere(in: VsIn) -> AtmoVsOut {
    var o: AtmoVsOut;
    let rel = obj.model * vec4<f32>(in.pos * obj.planet2.w, 1.0);
    o.pos = g.view_proj * rel;
    o.rel = rel.xyz;
    return o;
}

@fragment
fn fs_atmosphere(in: AtmoVsOut) -> @location(0) vec4<f32> {
    let centre = obj.model[3].xyz;
    let rp = length(obj.model[0].xyz);
    let ra = rp * obj.planet2.w;
    let thickness = ra - rp;
    let dir = normalize(in.rel);
    let oc = -centre; // eye relative to the planet's centre
    let b = dot(oc, dir);
    let disc = b * b - (dot(oc, oc) - ra * ra);
    if disc <= 0.0 {
        discard;
    }
    let root = sqrt(disc);
    let t0 = max(-b - root, 0.0);
    var t1 = -b + root;
    let hit = b * b - (dot(oc, oc) - rp * rp);
    if hit > 0.0 {
        let tp = -b - sqrt(hit);
        if tp > 0.0 {
            t1 = min(t1, tp);
        }
    }
    if t1 <= t0 {
        discard;
    }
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
