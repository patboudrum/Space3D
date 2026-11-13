// Value noise shared by the sky and the planets. The integer hash makes it portable; it mirrors
// `value_noise` / `fbm` of `crates/space3d-spacekit/src/sky.rs`: keep them in step.
// Prepended (after viewport_common.wgsl) to every shader that needs it.

fn hash3(p: vec3<i32>) -> u32 {
    var h = bitcast<u32>(p.x) * 0x8DA6B343u ^ bitcast<u32>(p.y) * 0xD8163841u ^ bitcast<u32>(p.z) * 0xCB1AB31Fu;
    h ^= h >> 15u;
    h *= 0x2C1B3C6Du;
    h ^= h >> 12u;
    h *= 0x297A2D39u;
    return h ^ (h >> 15u);
}

// Uniform in [0, 1] from a hash (24 bits, like the CPU version).
fn unit(h: u32) -> f32 {
    return f32(h >> 8u) / 16777215.0;
}

fn smooth3(t: vec3<f32>) -> vec3<f32> {
    return t * t * (3.0 - 2.0 * t);
}

fn value_noise(p: vec3<f32>) -> f32 {
    let f = floor(p);
    let t = smooth3(p - f);
    let c = vec3<i32>(f);
    let x00 = mix(unit(hash3(c)), unit(hash3(c + vec3<i32>(1, 0, 0))), t.x);
    let x10 = mix(unit(hash3(c + vec3<i32>(0, 1, 0))), unit(hash3(c + vec3<i32>(1, 1, 0))), t.x);
    let x01 = mix(unit(hash3(c + vec3<i32>(0, 0, 1))), unit(hash3(c + vec3<i32>(1, 0, 1))), t.x);
    let x11 = mix(unit(hash3(c + vec3<i32>(0, 1, 1))), unit(hash3(c + vec3<i32>(1, 1, 1))), t.x);
    return mix(mix(x00, x10, t.y), mix(x01, x11, t.y), t.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var freq = 1.0;
    var norm = 0.0;
    for (var i = 0; i < 5; i++) {
        sum += amp * value_noise(p * freq);
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    return sum / norm;
}
