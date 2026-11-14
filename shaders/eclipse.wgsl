// The shadow the other bodies of the scene cast in the viewport (an eclipse): a moon in front of
// the light darkens the air, the ground and the ring behind it, and the ring of another planet
// shades them like the planet's own. The bodies are those of `g.casters` (see `casters.rs`) that
// a mask picks, a bit for each; the light is at infinity.
// Used by atmosphere.wgsl (the halo), planet.wgsl (the ground) and ring.wgsl (the ring).
// Appended to viewport_common.wgsl (`Caster`) and ring_surface.wgsl (`ring_density_at`).

// A camera-relative vector in the unit space of the caster `c` (it is the unit sphere there).
fn caster_unit(c: Caster, v: vec3<f32>) -> vec3<f32> {
    let s = vec3<f32>(length(c.axis0.xyz), length(c.axis1.xyz), length(c.axis2.xyz));
    return vec3<f32>(dot(c.axis0.xyz, v), dot(c.axis1.xyz, v), dot(c.axis2.xyz, v)) / (s * s);
}

// The share of the key light (`l`, towards the light, at infinity) that reaches the camera-relative
// point `x` past the bodies of `mask` (a bit per entry of `g.casters`). Each is an ellipsoid, the
// unit sphere in its own space: the line from `x` to the light passes at `|q|` from its centre
// there, and the disc of the light blurs the edge of the shadow over `light_radius * distance`,
// so the share goes smoothly from 0 (|q| < 1 - w) to 1 (|q| > 1 + w). A ring the body carries
// shades the point too: the line crosses the ring's plane once and lets through what the ring's
// opacity there leaves (the same mean opacity as the path tracer's `ring_shadow`).
fn eclipse(x: vec3<f32>, l: vec3<f32>, mask: u32, light_radius: f32) -> f32 {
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
        let width = max(light_radius * t * 3.0 / sum, 0.02);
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
