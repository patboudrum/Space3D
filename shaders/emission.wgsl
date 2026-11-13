// Procedural emission map of a material (lit window grid, light strips), evaluated on the object's
// triplanar UVs. Appended after `mesh_lit.wgsl` (uses its `Material`, `Pbr`) and `noise.wgsl`.
//
// emap0 = (pattern, cell size, aspect, fill), emap1 = (lit fraction, variation, seed). Pattern 0
// is the plain uniform glow: the shader then never calls into this file.
//   1 = bands: rows repeating every cell, continuous along the first UV axis;
//   2 = windows: a grid of cells of (cell * aspect) x cell, one centred window per cell.
// Each window (or band row) is on or off by a hash of its cell and the seed.

struct Emit {
    mask: f32,  // 0..1 share of the emission that is shown here
    glass: f32, // 0..1 how much this pixel is window glass (lit or not)
}

fn emission_active(m: Material) -> bool {
    return m.emap0.x > 0.5;
}

// Coverage (0..1) of a window of half size `half` centred in a cell, for a cell position `f` in
// -0.5..0.5 and a pixel footprint `fw`, both in cell units: a box-filtered edge.
fn window_cover(f: f32, half: f32, fw: f32) -> f32 {
    let w = max(fw, 1e-4);
    return smoothstep(-w, w, half - abs(f));
}

fn emission_cell(m: Material, uv: vec2<f32>, dux: vec2<f32>, duy: vec2<f32>) -> Emit {
    let bands = m.emap0.x < 1.5;
    let size = m.emap0.y;
    let dims = vec2<f32>(select(size * m.emap0.z, 1e9, bands), size);
    let fill = m.emap0.w;
    let lit = m.emap1.x;
    let variation = m.emap1.y;
    let seed = i32(m.emap1.z);

    let q = uv / dims;
    let cell = floor(q);
    let f = q - cell - vec2<f32>(0.5);
    let fw = (abs(dux) + abs(duy)) / dims;
    let half = fill * 0.5;
    let cover_x = select(window_cover(f.x, half, fw.x), 1.0, bands);
    var cover = cover_x * window_cover(f.y, half, fw.y);

    // On / off and brightness per window; bands use one value per row.
    let c = vec2<i32>(select(i32(cell.x), 0, bands), i32(cell.y));
    let on = select(0.0, 1.0, unit(hash3(vec3<i32>(c, seed))) < lit);
    let bright = 1.0 - variation * 0.8 * unit(hash3(vec3<i32>(c, seed + 7919)));
    var mask = cover * on * bright;
    var glass = cover;

    // Far away the cells are thinner than a pixel: fade to the average instead of aliasing.
    let mean_cover = select(fill * fill, fill, bands);
    let mean_mask = mean_cover * lit * (1.0 - variation * 0.4);
    let far = smoothstep(0.4, 1.0, max(select(fw.x, 0.0, bands), fw.y));
    mask = mix(mask, mean_mask, far);
    glass = mix(glass, mean_cover, far);
    return Emit(mask, glass);
}

// Window glass: dark, smooth and glossy, so unlit windows still read as windows.
fn emission_glass(s_in: Pbr, glass: f32) -> Pbr {
    var s = s_in;
    s.albedo = s.albedo * (1.0 - 0.85 * glass);
    s.metallic = s.metallic * (1.0 - glass);
    s.roughness = mix(s.roughness, 0.12, glass);
    s.coat = mix(s.coat, 0.8, glass);
    s.coat_roughness = mix(s.coat_roughness, 0.05, glass);
    return s;
}

// Hue-preserving soft clip of the emitted light. The frame is not HDR, so a plain clamp turns a
// strong orange into pale yellow; instead keep the hue and let only the brightest cores whiten.
fn emission_soft(e: vec3<f32>) -> vec3<f32> {
    let peak = max(max(e.r, e.g), e.b);
    if peak <= 1.0 {
        return e;
    }
    let over = 1.0 - 1.0 / peak;
    return mix(e / peak, vec3<f32>(1.0), 0.25 * over * over);
}
