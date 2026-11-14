// Atmosphere halo of a planet: the shell (the planet's sphere scaled by the shell radius) is an
// analytic impostor (see sphere.wgsl) whose pixels march a camera ray through the air between
// the planet and the shell (both ellipsoids when the node is stretched), adding single scattering
// of the key light. Premultiplied alpha:
// colour = in-scattered light, alpha = 1 - transmittance. Works from outside the shell and from
// inside it (the camera in the air): the ray then starts at the eye.
// `atmosphere_shell` of `crates/space3d-spacekit/src/atmosphere.rs` gives the shell radius.
// Drawn in the second pass (`flare.rs`), which reads the scene depth (`scene_depth`, star.wgsl).
// The planet's own ring shades the air under it (`ring_light`, the same mean opacity as the path
// tracer's `ring_shadow`); the other bodies of the scene shade it too (`eclipse`: their sphere and
// their ring), those listed in `g.casters` that the object's mask (`obj.atmo.w`) selects.
// Appended to mesh_lit.wgsl (object block), sphere.wgsl, noise.wgsl and ring_surface.wgsl.

// The share of the key light that reaches `pu` (a point in the planet's unit space) through the
// planet's ring: the line towards the light (`to_light`, unit space) crosses the ring's plane
// (`y = 0`) once, and the ring lets through what its opacity there leaves. A light in the plane
// sees the ring edge on: no shadow. The light is at infinity, so there is no distance limit.
fn ring_light(pu: vec3<f32>, to_light: vec3<f32>) -> f32 {
    if obj.ring0.x <= 0.0 || abs(to_light.y) < 1e-4 {
        return 1.0;
    }
    let t = -pu.y / to_light.y;
    if t <= 0.0 {
        return 1.0;
    }
    return 1.0 - ring_density(length((pu + to_light * t).xz));
}

// The apparent radius of the key light (a Sun: half a degree across), whose disc blurs the edge of
// the shadows the other bodies cast.
const LIGHT_RADIUS: f32 = 0.0047;

// A camera-relative vector in the unit space of the caster `c` (it is the unit sphere there).
fn caster_unit(c: Caster, v: vec3<f32>) -> vec3<f32> {
    let s = vec3<f32>(length(c.axis0.xyz), length(c.axis1.xyz), length(c.axis2.xyz));
    return vec3<f32>(dot(c.axis0.xyz, v), dot(c.axis1.xyz, v), dot(c.axis2.xyz, v)) / (s * s);
}

// The share of the key light (`l`, towards the light, at infinity) that reaches the camera-relative
// point `x` past the bodies of `mask` (a bit per entry of `g.casters`). Each is an ellipsoid, the
// unit sphere in its own space: the line from `x` to the light passes at `|q|` from its centre
// there, and the disc of the light blurs the edge of the shadow over `LIGHT_RADIUS * distance`,
// so the share goes smoothly from 0 (|q| < 1 - w) to 1 (|q| > 1 + w). A ring the body carries
// shades the point too: the line crosses the ring's plane once and lets through what the ring's
// opacity there leaves (the same mean opacity as the path tracer's `ring_shadow`).
fn eclipse(x: vec3<f32>, l: vec3<f32>, mask: u32) -> f32 {
    var seen = 1.0;
    var m = mask;
    while m != 0u {
        let j = firstTrailingBit(m);
        m = m & (m - 1u);
        let c = g.casters[j];
        let ou = caster_unit(c, x - c.centre.xyz);
        let du = caster_unit(c, l);
        let t = max(-dot(ou, du) / dot(du, du), 0.0);
        let sum = length(c.axis0.xyz) + length(c.axis1.xyz) + length(c.axis2.xyz);
        let width = max(LIGHT_RADIUS * t * 3.0 / sum, 0.02);
        seen = seen * smoothstep(1.0 - width, 1.0 + width, length(ou + du * t));
        let up = normalize(c.axis1.xyz);
        let along = dot(up, l);
        if c.ring.x > 0.0 && abs(along) >= 1e-4 {
            let rel = x - c.centre.xyz;
            let s = -dot(up, rel) / along;
            if s > 0.0 {
                let hit = caster_unit(c, rel + l * s);
                seen = seen * (1.0 - ring_density_at(length(hit.xz), c.ring, c.seed));
            }
        }
    }
    return seen;
}

@fragment
fn fs_atmosphere(in: SphereVsOut) -> @location(0) vec4<f32> {
    if is_flat() {
        discard;
    }
    // Everything the shell is made of is worked out in the body's unit space (see sphere.wgsl):
    // the planet is the unit sphere, the shell a sphere of radius `shell`; distances along the
    // ray are the world's.
    let shell = obj.planet2.w;
    let alt_shell = obj.params.w - (shell - 1.0); // < 0 inside the shell
    let centre = obj.model[3].xyz;
    let dir = pixel_ray(in.pos.xy);
    let ou = to_unit(-centre);
    let du = to_unit(dir);
    let dd = dot(du, du);
    let b = -dot(ou, du);
    let h = length(cross(ou, du));
    let disc = (shell * sqrt(dd) - h) * (shell * sqrt(dd) + h);
    if disc <= 0.0 || (alt_shell > 0.0 && b <= 0.0) {
        discard;
    }
    let root = sqrt(disc);
    let q = alt_shell * (2.0 * shell + alt_shell); // |eye|^2 - shell^2 in unit space, exact
    var t0 = 0.0;
    if alt_shell > 0.0 {
        t0 = q / (b + root);
    }
    // Far side of the shell: (b + root) / dd, written without cancelling when b < 0.
    var t1 = (b + root) / dd;
    if b < 0.0 {
        t1 = -q / (root - b);
    }
    // The planet cuts the ray short.
    let tp = sphere_near(centre, obj.params.w, dir);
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
    let to_light = normalize(to_unit(l));
    let shaded_by = u32(obj.atmo.w);
    let steps = 14;
    let ds = (t1 - t0) / f32(steps);
    let cos_view = dot(dir, l);
    let phase = 0.6 + 0.4 * cos_view * cos_view;
    let sun = g.key_color.rgb * 1.3;
    let semi = semi_axes();
    var transmittance = 1.0;
    var light = vec3<f32>(0.0);
    for (var i = 0; i < steps; i++) {
        let pu = to_unit(oc + dir * (t0 + (f32(i) + 0.5) * ds));
        let r = length(pu);
        let alt = clamp((r - 1.0) / (shell - 1.0), 0.0, 1.0);
        let density = exp(-alt * 5.0) * (1.0 - alt);
        let mu = dot(normalize(world_normal(pu / r)), l);
        // The shell is as thick as `shell - 1` planet radii towards this point.
        let kappa = 2.5 / ((shell - 1.0) * length(semi * pu) / r);
        // Sunlit side, reaching a little past the terminator, reddened right at the terminator.
        var lit = smoothstep(-0.25, 0.35, mu) * ring_light(pu, to_light);
        if shaded_by != 0u {
            lit = lit * eclipse(dir * (t0 + (f32(i) + 0.5) * ds), l, shaded_by);
        }
        let twilight = exp(-mu * mu * 18.0);
        let tint = mix(obj.atmo.rgb, vec3<f32>(1.0, 0.45, 0.2), twilight * 0.55);
        let optical = density * ds * kappa;
        light += tint * sun * (lit * phase * optical * transmittance);
        transmittance *= exp(-optical);
    }
    return vec4<f32>(light, 1.0 - transmittance);
}
