// The world behind the scene: a procedural starfield and nebula, drawn as one full-screen
// triangle before everything else (no depth). `value_noise` / `fbm` / `nebula` mirror
// `crates/space3d-spacekit/src/sky.rs` (which lights the scene with the same sky): keep them
// in step.

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VsOut;
    o.ndc = p * 2.0 - 1.0;
    o.pos = vec4<f32>(o.ndc, 0.0, 1.0);
    return o;
}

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

fn nebula(dir: vec3<f32>) -> vec3<f32> {
    let p = dir * g.sky1.z + g.sky0.xyz;
    let warp = vec3<f32>(
        fbm(p + vec3<f32>(31.7, 0.0, 0.0)),
        fbm(p + vec3<f32>(0.0, 17.1, 0.0)),
        fbm(p + vec3<f32>(0.0, 0.0, 43.3)),
    );
    let q = p + (warp - 0.5) * 1.5;
    let density = fbm(q);
    let cloud = smoothstep(0.38, 0.78, density);
    let core = smoothstep(0.62, 0.9, density);
    let t = fbm(q * 0.5 + 9.0);
    var colour = mix(g.pal0.rgb, g.pal1.rgb, t * 2.0);
    if t >= 0.5 {
        colour = mix(g.pal1.rgb, g.pal2.rgb, (t - 0.5) * 2.0);
    }
    return colour * (g.sky1.y * (cloud * 0.6 + g.sky1.w * core));
}

// One layer of stars: the sky is cut into cells (a 3D grid hit by the unit sphere); a cell may
// hold one star, placed at a random point of the cell and pushed onto the sphere. A star whose
// direction leaves its cell (or comes near its border) is dropped, so every pixel only has to look at its own cell.
fn star_layer(dir: vec3<f32>, scale: f32, salt: i32, size: f32) -> vec3<f32> {
    let p = dir * scale;
    // Derivatives need uniform control flow: take them before any early return.
    let pixel = length(dpdx(p)) + length(dpdy(p));
    let cell = vec3<i32>(floor(p));
    // The seed shifts the hashed lattice, so another seed gives another sky.
    let key = cell + vec3<i32>(g.sky0.xyz * 1000.0) + vec3<i32>(salt * 7919, salt * 104729, salt * 1299709);
    if unit(hash3(key)) > g.sky0.w * 0.5 {
        return vec3<f32>(0.0);
    }
    let q = vec3<f32>(cell) + 0.15 + 0.7 * vec3<f32>(
        unit(hash3(key + vec3<i32>(11, 0, 0))),
        unit(hash3(key + vec3<i32>(0, 13, 0))),
        unit(hash3(key + vec3<i32>(0, 0, 17))),
    );
    let star = normalize(q) * scale;
    // Keep a margin to the cell border so the glow is never cut by the neighbouring cell.
    let inside = fract(star);
    if any(vec3<i32>(floor(star)) != cell) || any(inside < vec3<f32>(0.12)) || any(inside > vec3<f32>(0.88)) {
        return vec3<f32>(0.0);
    }
    // Radius of about `size` pixels, whatever the zoom.
    let radius = max(pixel * size, 1e-5);
    let d = length(star - p) / radius;
    let power = unit(hash3(key + vec3<i32>(3, 5, 9)));
    let brightness = (0.15 + 4.0 * power * power * power) * g.sky1.x;
    let tint = mix(vec3<f32>(1.0, 0.75, 0.55), vec3<f32>(0.65, 0.8, 1.0), unit(hash3(key + vec3<i32>(21, 4, 2))));
    return tint * brightness * exp(-d * d);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dir = normalize(g.forward.xyz + g.right.xyz * (in.ndc.x * g.right.w) + g.up.xyz * (in.ndc.y * g.up.w));
    var rgb = vec3<f32>(0.0056, 0.0065, 0.0098);
    rgb += nebula(dir);
    rgb += star_layer(dir, 70.0, 0, 0.9) + star_layer(dir, 24.0, 1, 1.3);
    return vec4<f32>(rgb, 1.0);
}
