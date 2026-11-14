// Infinite ground grid on the world XZ plane (y = 0): three decades blended by zoom level,
// anti-aliased with screen-space derivatives, coloured world axes, distance fade.
// Ray-plane intersection is done per pixel, depth is written so geometry occludes the grid.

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

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// 1 on a grid line of the given spacing, 0 between lines; vanishes when lines get denser than
// ~2 px so distant cells do not shimmer.
fn lines(coord: vec2<f32>, spacing: f32) -> f32 {
    let c = coord / spacing;
    let w = max(fwidth(c), vec2<f32>(1e-7));
    let d = abs(fract(c - 0.5) - 0.5) / w;
    let line = 1.0 - min(min(d.x, d.y), 1.0);
    return line * (1.0 - smoothstep(0.25, 0.5, max(w.x, w.y)));
}

@fragment
fn fs_main(in: VsOut) -> FsOut {
    let dir = g.forward.xyz + g.right.xyz * (full_ndc(in.ndc).x * g.right.w) + g.up.xyz * (full_ndc(in.ndc).y * g.up.w);
    let dy = select(dir.y, 1e-6, abs(dir.y) < 1e-6);
    let t = g.plane.x / dy;
    let hit = dir * t;

    // Position modulo the coarsest line period; line positions stay exact in f32.
    let coord = hit.xz + g.grid.yz;
    let s = g.grid.x;
    let blend = g.grid.w;
    let fine = lines(coord, s) * (1.0 - blend);
    let mid = lines(coord, s * 10.0);
    let coarse = lines(coord, s * 100.0) * blend;
    var alpha = max(max(fine * 0.22, mid * 0.38), coarse * 0.6);

    // World axes: X (red) lies on z = 0, Z (blue) on x = 0.
    let wx = max(fwidth(hit.xz), vec2<f32>(1e-7));
    let ax = 1.0 - min(abs(hit.z - g.plane.z) / wx.y, 1.0); // X axis
    let az = 1.0 - min(abs(hit.x - g.plane.y) / wx.x, 1.0); // Z axis
    var rgb = vec3<f32>(0.62, 0.68, 0.80);
    if ax > 0.0 || az > 0.0 {
        let axis_color = select(vec3<f32>(0.30, 0.45, 1.0), vec3<f32>(1.0, 0.28, 0.30), ax >= az);
        let axis_alpha = max(ax, az) * 0.9;
        rgb = mix(rgb, axis_color, axis_alpha / max(axis_alpha + alpha, 1e-4));
        alpha = max(alpha, axis_alpha);
    }

    let fade = 1.0 - smoothstep(0.4, 1.0, length(hit) / g.plane.w);
    let view_depth = dot(hit, g.forward.xyz);
    let valid = t > 0.0 && view_depth > g.forward.w;

    var out: FsOut;
    out.color = vec4<f32>(rgb, select(0.0, alpha * fade, valid));
    out.depth = select(0.0, clamp(g.forward.w / max(view_depth, 1e-12), 0.0, 1.0), valid);
    return out;
}
