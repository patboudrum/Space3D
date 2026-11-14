// The surface of a planet as a pure function of the direction from its centre (no viewport
// state besides the `obj` planet block), shared by the viewport (`planet.wgsl`) and the path
// tracer (`pathtrace_bodies.wgsl`, which declares its own `obj`). Mirror of
// `crates/space3d-spacekit/src/planet.rs`: keep them in step.
// Needs noise.wgsl and an `obj` with the fields planet0..2 and pal0..2.

struct PlanetSurface {
    albedo: vec3<f32>,
    roughness: f32,
    height: f32,
    city: f32,
}

fn shifted(p: vec3<f32>, k: f32, salt: f32) -> vec3<f32> {
    return p * k + obj.planet0.yzw + salt;
}

fn terrestrial(dir: vec3<f32>) -> PlanetSurface {
    let scale = obj.planet1.x;
    let coverage = obj.planet1.z;
    let caps = obj.planet1.w;
    let q = shifted(dir, scale, 0.0);
    let h = fbm(q);
    let detail = fbm(q * 4.0 + 17.0);
    let level = 0.34 + 0.32 * coverage;
    let elev = clamp((h - level) / (0.72 - level), 0.0, 1.0);
    let sea_depth = smoothstep(0.0, 0.25, level - h);
    let ocean = mix(mix(obj.pal0.rgb, obj.pal1.rgb, 0.3), obj.pal0.rgb * 0.5, sea_depth);
    let tone = 0.85 + 0.3 * detail;
    let land = min(mix(obj.pal1.rgb, obj.pal2.rgb, smoothstep(0.2, 0.8, elev + (detail - 0.5) * 0.6)) * tone, vec3<f32>(1.0));
    let is_land = smoothstep(level - 0.012, level + 0.012, h);
    let ground = mix(ocean, land, is_land);
    let edge = 1.0 - 0.45 * caps;
    var polar = 0.0;
    if caps > 0.0 {
        polar = smoothstep(edge - 0.05, edge + 0.05, abs(dir.y) + (detail - 0.5) * 0.2);
    }
    var s: PlanetSurface;
    s.albedo = mix(ground, vec3<f32>(0.88, 0.91, 0.95), polar);
    s.roughness = mix(mix(0.15, 0.85, is_land), 0.55, polar);
    s.height = max(h - level, 0.0) / (1.0 - level) * (1.0 - polar * 0.7);
    let urban = smoothstep(0.55, 0.7, fbm(q * 1.5 + 41.0));
    let grain = 0.35 + 0.65 * smoothstep(0.45, 0.65, fbm(q * 14.0 + 53.0));
    let lowland = 1.0 - smoothstep(0.3, 0.8, elev);
    s.city = clamp(is_land * (1.0 - polar) * lowland * urban * grain * obj.planet2.z, 0.0, 1.0);
    return s;
}

fn gas(dir: vec3<f32>) -> PlanetSurface {
    let scale = obj.planet1.x;
    let relief = obj.planet1.y;
    let coverage = obj.planet1.z;
    let off = obj.planet0.yzw;
    let q = shifted(dir, scale, 0.0);
    let warp = (fbm(q * 0.6 + 5.0) - 0.5) * relief * 2.0;
    let band_pos = dir.y * scale * 2.5 + warp * 1.5;
    let band = 0.65 * value_noise(vec3<f32>(band_pos, off.x, off.z))
        + 0.35 * value_noise(vec3<f32>(band_pos * 2.3, off.x + 5.0, off.z + 9.0));
    let stripe = smoothstep(0.25, 0.75, band);
    let tone = 0.9 + 0.2 * fbm(q * 3.0 + 11.0);
    let body = min(mix(obj.pal0.rgb, obj.pal1.rgb, stripe) * tone, vec3<f32>(1.0));
    let stretched = vec3<f32>(dir.x * scale * 1.6, dir.y * scale * 4.0, dir.z * scale * 1.6) + off + 20.0;
    let thr = 0.78 - 0.18 * coverage;
    let spot = smoothstep(thr, thr + 0.05, fbm(stretched));
    var s: PlanetSurface;
    s.albedo = mix(body, obj.pal2.rgb, spot * 0.85);
    s.roughness = 0.75;
    s.height = 0.0;
    s.city = 0.0;
    return s;
}

fn ice(dir: vec3<f32>) -> PlanetSurface {
    let scale = obj.planet1.x;
    let coverage = obj.planet1.z;
    let q = shifted(dir, scale, 0.0);
    let h = fbm(q);
    let base = mix(obj.pal0.rgb, obj.pal2.rgb, smoothstep(0.35, 0.65, h));
    let ridge = 1.0 - abs(2.0 * fbm(q * 1.5 + 7.0) - 1.0);
    let thr = 0.975 - 0.05 * coverage;
    let crack = smoothstep(thr, thr + 0.015, ridge) * min(coverage * 4.0, 1.0);
    let frost = 0.92 + 0.16 * fbm(q * 8.0 + 3.0);
    var s: PlanetSurface;
    s.albedo = mix(min(base * frost, vec3<f32>(1.0)), obj.pal1.rgb, crack * 0.9);
    s.roughness = mix(0.2, 0.5, crack);
    s.height = clamp(h * 0.6 - crack * 0.5 + 0.4, 0.0, 1.0);
    s.city = 0.0;
    return s;
}

// Moon: craters of two sizes on a jittered grid, mirror of `moon_surface` in
// `crates/space3d-spacekit/src/moon.rs`. Returns (height, rim brightness).
fn halves(h: u32) -> vec2<f32> {
    return vec2<f32>(f32(h & 0xFFFFu), f32(h >> 16u)) / 65535.0;
}

fn craters(q: vec3<f32>) -> vec2<f32> {
    let base = vec3<i32>(floor(q - 0.5));
    var height = 0.0;
    var rim = 0.0;
    for (var corner = 0; corner < 8; corner++) {
        let cell = base + vec3<i32>(corner & 1, (corner >> 1u) & 1, (corner >> 2u) & 1);
        let xy = halves(hash3(cell));
        let zw = halves(hash3(cell + vec3<i32>(101, 211, 307)));
        let centre = vec3<f32>(xy.x, xy.y, zw.x) * 0.6 + 0.2;
        let radius = 0.1 + 0.32 * zw.y * zw.y;
        let d = length(q - (vec3<f32>(cell) + centre)) / radius;
        if d < 1.0 {
            height -= 0.9 * (1.0 - d * d);
        }
        let ring = (d - 1.0) / 0.25;
        let bump = exp(-ring * ring);
        height += 0.35 * bump;
        rim += bump;
    }
    return vec2<f32>(height, min(rim, 1.0));
}

fn moon(dir: vec3<f32>) -> PlanetSurface {
    let scale = obj.planet1.x;
    let coverage = obj.planet1.z;
    let big = craters(shifted(dir, scale * 3.0, 0.0));
    let small = craters(shifted(dir, scale * 9.0, 23.0));
    let threshold = 0.72 - 0.4 * coverage;
    let maria = smoothstep(threshold, threshold + 0.08, fbm(shifted(dir, scale * 0.6, 5.0)));
    let bumps = big.x + 0.4 * small.x;
    let tone = clamp(1.0 + 0.5 * bumps, 0.6, 1.15);
    let rim = min(big.y + 0.5 * small.y, 1.0);
    let ground = mix(obj.pal0.rgb, obj.pal1.rgb, maria);
    var s: PlanetSurface;
    s.albedo = min(mix(ground, obj.pal2.rgb, rim * 0.5) * tone, vec3<f32>(1.0));
    s.roughness = 0.9;
    s.height = clamp(0.55 + 0.45 * bumps - 0.05 * maria, 0.0, 1.0);
    s.city = 0.0;
    return s;
}

fn planet_surface(dir: vec3<f32>) -> PlanetSurface {
    let kind = i32(obj.planet0.x + 0.5);
    if kind == 2 {
        return gas(dir);
    }
    if kind == 3 {
        return ice(dir);
    }
    if kind == 4 {
        return moon(dir);
    }
    return terrestrial(dir);
}

// Clouds: mirror of `cloud_density` in `crates/space3d-spacekit/src/atmosphere.rs`.
fn cloud_density(dir: vec3<f32>) -> f32 {
    let clouds = obj.planet2.x;
    let kind = i32(obj.planet0.x + 0.5);
    if clouds <= 0.0 || kind == 2 || kind == 4 {
        return 0.0;
    }
    let q = shifted(dir, obj.planet1.x * 1.4, 31.0);
    let warp = (fbm(q * 0.7 + 9.0) - 0.5) * 3.0;
    let n = fbm(q + vec3<f32>(warp));
    let threshold = 0.64 - 0.30 * clouds;
    return smoothstep(threshold, threshold + 0.18, n);
}

