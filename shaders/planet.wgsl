// Procedural planets, drawn on a smooth unit sphere mesh scaled by the node (the radius is the
// node's scale). The surface is a pure function of the direction from the planet's centre in its
// own space; `planet_surface` mirrors `crates/space3d-spacekit/src/planet.rs`: keep them in step.
// Appended to mesh_lit.wgsl (object block, `shade`, `world_normal`) and noise.wgsl.

struct Surface {
    albedo: vec3<f32>,
    roughness: f32,
    height: f32,
    city: f32,
}

fn shifted(p: vec3<f32>, k: f32, salt: f32) -> vec3<f32> {
    return p * k + obj.planet0.yzw + salt;
}

fn terrestrial(dir: vec3<f32>) -> Surface {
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
    var s: Surface;
    s.albedo = mix(ground, vec3<f32>(0.88, 0.91, 0.95), polar);
    s.roughness = mix(mix(0.15, 0.85, is_land), 0.55, polar);
    s.height = max(h - level, 0.0) / (1.0 - level) * (1.0 - polar * 0.7);
    let urban = smoothstep(0.55, 0.7, fbm(q * 1.5 + 41.0));
    let grain = 0.35 + 0.65 * smoothstep(0.45, 0.65, fbm(q * 14.0 + 53.0));
    let lowland = 1.0 - smoothstep(0.3, 0.8, elev);
    s.city = clamp(is_land * (1.0 - polar) * lowland * urban * grain * obj.planet2.z, 0.0, 1.0);
    return s;
}

fn gas(dir: vec3<f32>) -> Surface {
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
    var s: Surface;
    s.albedo = mix(body, obj.pal2.rgb, spot * 0.85);
    s.roughness = 0.75;
    s.height = 0.0;
    s.city = 0.0;
    return s;
}

fn ice(dir: vec3<f32>) -> Surface {
    let scale = obj.planet1.x;
    let coverage = obj.planet1.z;
    let q = shifted(dir, scale, 0.0);
    let h = fbm(q);
    let base = mix(obj.pal0.rgb, obj.pal2.rgb, smoothstep(0.35, 0.65, h));
    let ridge = 1.0 - abs(2.0 * fbm(q * 1.5 + 7.0) - 1.0);
    let thr = 0.975 - 0.05 * coverage;
    let crack = smoothstep(thr, thr + 0.015, ridge) * min(coverage * 4.0, 1.0);
    let frost = 0.92 + 0.16 * fbm(q * 8.0 + 3.0);
    var s: Surface;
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

fn moon(dir: vec3<f32>) -> Surface {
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
    var s: Surface;
    s.albedo = min(mix(ground, obj.pal2.rgb, rim * 0.5) * tone, vec3<f32>(1.0));
    s.roughness = 0.9;
    s.height = clamp(0.55 + 0.45 * bumps - 0.05 * maria, 0.0, 1.0);
    s.city = 0.0;
    return s;
}

fn planet_surface(dir: vec3<f32>) -> Surface {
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

struct PlanetVsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) dir: vec3<f32>, // direction from the centre, planet space
    @location(1) rel: vec3<f32>, // camera-relative world position
}

@vertex
fn vs_planet(in: VsIn) -> PlanetVsOut {
    var o: PlanetVsOut;
    let rel = obj.model * vec4<f32>(in.pos, 1.0);
    o.pos = g.view_proj * rel;
    o.dir = normalize(in.pos);
    o.rel = rel.xyz;
    return o;
}

@fragment
fn fs_planet(in: PlanetVsOut) -> @location(0) vec4<f32> {
    let dir = normalize(in.dir);
    let s = planet_surface(dir);
    // Bend the normal along the slope of the relief (finite differences on the sphere).
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(dir.y) > 0.99);
    let t1 = normalize(cross(dir, up));
    let t2 = cross(dir, t1);
    let e = 0.01;
    let h1 = planet_surface(normalize(dir + t1 * e)).height;
    let h2 = planet_surface(normalize(dir + t2 * e)).height;
    let slope = ((h1 - s.height) * t1 + (h2 - s.height) * t2) / e;
    let local = normalize(dir - slope * obj.planet1.y * 0.6);
    let n = normalize(world_normal(local));
    let flat_n = normalize(world_normal(dir));
    let l = normalize(g.light.xyz);
    // Clouds shade the ground under them, offset towards the light, and hide the city lights.
    let to_light = normalize(transpose(mat3x3<f32>(obj.model[0].xyz, obj.model[1].xyz, obj.model[2].xyz)) * l);
    let cloud = cloud_density(dir);
    var shadow = 0.0;
    if obj.planet2.x > 0.0 {
        shadow = cloud_density(normalize(dir + to_light * 0.04));
    }
    var albedo = s.albedo * (1.0 - 0.55 * shadow);
    if obj.params.x > 0.5 {
        albedo = mix(albedo, vec3<f32>(0.80, 0.52, 0.28), 0.18);
    }
    // The ring blocks part of the light on the lit side.
    var sun = 1.0;
    if obj.ring0.x > 0.0 {
        sun = 1.0 - 0.85 * ring_shadow_on_planet(dir, to_light);
    }
    let ground = shade(n, albedo, 0.0, s.roughness, in.rel) * sun;
    let night = 1.0 - smoothstep(-0.02, 0.12, dot(flat_n, l));
    let lights = vec3<f32>(1.0, 0.72, 0.38) * (2.0 * s.city * night);
    let cloud_lit = shade(flat_n, vec3<f32>(0.95), 0.0, 0.9, in.rel) * sun;
    return vec4<f32>(mix(ground + lights, cloud_lit, cloud), 1.0);
}
