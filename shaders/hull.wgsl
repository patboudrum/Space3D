// Procedural hull layers of a material (panel plating, panel lines, wear, dirt), evaluated on the
// object's triplanar UVs. Appended after `mesh_lit.wgsl` (uses its `Material`, `Pbr`) and `noise.wgsl`.
//
// Plates: the UV plane is cut into cells of `plate_size`; each cell is left whole or split in two
// halves (by a hash of the cell and the seed), which gives an irregular but tidy panel layout.

struct Plate {
    edge: f32, // distance to the nearest plate edge, in plate units
    id: u32,   // hash identifying the plate
}

fn plate_at(q: vec2<f32>, seed: u32) -> Plate {
    let cell = floor(q);
    let f = q - cell;
    let c = vec2<i32>(cell);
    let r = unit(hash3(vec3<i32>(c, i32(seed))));
    var lo = vec2<f32>(0.0);
    var hi = vec2<f32>(1.0);
    var sub = 0;
    if r < 0.3 {
        sub = select(0, 1, f.x >= 0.5);
        lo.x = select(0.0, 0.5, sub == 1);
        hi.x = select(0.5, 1.0, sub == 1);
    } else if r < 0.6 {
        sub = select(2, 3, f.y >= 0.5);
        lo.y = select(0.0, 0.5, sub == 3);
        hi.y = select(0.5, 1.0, sub == 3);
    }
    let d = min(min(f.x - lo.x, hi.x - f.x), min(f.y - lo.y, hi.y - f.y));
    return Plate(d, hash3(vec3<i32>(c.x + sub * 4099, c.y, i32(seed) + 77)));
}

// Depth of the groove at plate-edge distance `edge`: 1 on the line, 0 beyond 1.5 line widths.
fn groove(edge: f32, width: f32) -> f32 {
    return 1.0 - smoothstep(0.0, max(width * 1.5, 1e-4), edge);
}

// Height of the surface (local units) from the groove, used to bend the normal.
fn hull_height(uv: vec2<f32>, m: Material) -> f32 {
    let size = m.hull0.y;
    let edge = plate_at(uv / size, u32(m.hull1.z)).edge;
    return -groove(edge, m.hull0.z) * m.hull0.x * m.hull0.z * size * 0.35;
}

struct HullOut {
    surface: Pbr,
    normal: vec3<f32>,
}

fn hull_active(m: Material) -> bool {
    return m.hull0.x > 0.0 || m.hull0.w > 0.0 || m.hull1.x > 0.0 || m.hull1.y > 0.0;
}

// `dpx` / `dpy`: screen derivatives of the position; `dux` / `duy`: those of the UV (computed by
// the caller in uniform control flow).
fn hull_apply(
    m: Material, s_in: Pbr, n: vec3<f32>, uv: vec2<f32>,
    dpx: vec3<f32>, dpy: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>,
) -> HullOut {
    var s = s_in;
    let plates = m.hull0.x;
    let size = m.hull0.y;
    let width = m.hull0.z;
    let variation = m.hull0.w;
    let wear = m.hull1.x;
    let dirt = m.hull1.y;
    let seed = u32(m.hull1.z);
    let q = uv / size;
    let plate = plate_at(q, seed);
    let seed_off = f32(seed) * 0.173;

    // Panel line: dark and rough, faded out once thinner than a pixel.
    let footprint = max(length(dux), length(duy)) / size;
    let line_fade = 1.0 - smoothstep(0.5, 1.5, footprint / max(width, 1e-4));
    let aa = max(footprint, 1e-5);
    let line = (1.0 - smoothstep(width * 0.5 - aa, width * 0.5 + aa, plate.edge)) * line_fade * plates;
    s.albedo = s.albedo * (1.0 - 0.75 * line);
    s.roughness = mix(s.roughness, 0.9, 0.5 * line);
    s.coat = s.coat * (1.0 - line);

    // Per-plate tone and gloss.
    let tone = unit(plate.id) - 0.5;
    let gloss = unit(plate.id * 2654435761u + 12345u) - 0.5;
    s.albedo = s.albedo * (1.0 + tone * variation * 0.6);
    s.roughness = clamp(s.roughness + gloss * variation * 0.4, 0.05, 1.0);

    // Wear: paint chipped to bare metal, more along plate edges.
    let chips = fbm(vec3<f32>(q * 1.7, seed_off + 3.0));
    let edge_wear = 1.0 - smoothstep(0.0, 0.18, plate.edge);
    let worn_x = 0.65 * chips + 0.45 * edge_wear;
    let threshold = 1.0 - wear * 0.85;
    let worn = smoothstep(threshold, threshold + 0.08, worn_x) * smoothstep(0.0, 0.05, wear);
    s.albedo = mix(s.albedo, vec3<f32>(0.55, 0.56, 0.58), worn * 0.9);
    s.metallic = mix(s.metallic, 1.0, worn);
    s.roughness = mix(s.roughness, 0.45 + 0.25 * chips, worn);
    s.coat = s.coat * (1.0 - worn);

    // Dirt: blotchy grime, streaks running along the UV's second axis, piled up in the lines.
    let grime = fbm(vec3<f32>(q * 0.9, seed_off + 7.0));
    let streak = value_noise(vec3<f32>(q.x * 5.0, q.y * 0.4, seed_off + 11.0));
    let crevice = groove(plate.edge, width) * plates;
    let amount = clamp(dirt * (1.4 * smoothstep(0.35, 0.8, grime) + 0.7 * streak + 0.9 * crevice) * 0.7, 0.0, 1.0);
    s.albedo = mix(s.albedo, s.albedo * 0.2 + vec3<f32>(0.025, 0.02, 0.014), amount);
    s.roughness = mix(s.roughness, 0.95, amount);
    s.metallic = s.metallic * (1.0 - 0.8 * amount);
    s.coat = s.coat * (1.0 - amount);

    // Grooves bend the normal (bump mapping on screen-space derivatives of the height).
    var bent = n;
    if plates > 0.0 {
        let h = hull_height(uv, m);
        let dhx = hull_height(uv + dux, m) - h;
        let dhy = hull_height(uv + duy, m) - h;
        let r1 = cross(dpy, n);
        let r2 = cross(n, dpx);
        let det = dot(dpx, r1);
        if abs(det) > 1e-20 {
            let grad = sign(det) * (dhx * r1 + dhy * r2);
            bent = normalize(abs(det) * n - grad);
        }
    }
    return HullOut(s, bent);
}
