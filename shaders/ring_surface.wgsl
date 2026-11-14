// Rings of a planet seen as a function of the radius (opacity, colour bands) and the shadows they
// and the planet cast. Shared by the viewport (`ring.wgsl`) and the path tracer. Mirror of
// `crates/space3d-spacekit/src/ring.rs`: keep them in step.
// Needs noise.wgsl and an `obj` with the fields planet0 (seed offset in yzw) and ring0.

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
