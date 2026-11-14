// Stars: the glowing body (drawn as a sphere impostor, see sphere.wgsl) and its lens flare (screen-space quads).
// The star block reuses the planet slots of the object block (a node is never both):
//   planet0 = (1, seed offset)      planet1 = (intensity, granulation, corona, flare)
//   pal0    = (light rgb, ghosts)   pal1    = (streaks, streak length, halo, dispersion)
//   pal2    = (flare phase, 0, 0, 0)
// The ghost layout mirrors `flare_ghosts` of `crates/space3d-spacekit/src/star.rs`: keep in step.
// Appended to mesh_lit.wgsl (object block, SphereVsOut) and noise.wgsl.

// The light of the star's surface at a pixel of its disc (also the star's emission pass).
fn star_emission(px: SphereHit) -> vec3<f32> {
    let dir = px.dir;
    let mu = clamp(dot(px.normal, -normalize(px.rel)), 0.0, 1.0);
    let gran = obj.planet1.y;
    // Boiling surface: granules (fast noise) and cool spots (slow noise above a threshold).
    let cells = fbm(dir * 9.0 + obj.planet0.yzw);
    let slow = fbm(dir * 2.5 + obj.planet0.yzw * 0.5 + 11.0);
    let spots = smoothstep(0.60, 0.70, slow);
    let surface = max(1.0 + gran * ((cells - 0.5) * 1.3 - spots * 0.8), 0.05);
    let limb = 1.0 - 0.65 * (1.0 - mu); // limb darkening
    // Too bright for the display: scale by the colour of the star (not of this pixel, so the
    // granules keep their contrast) keeping the hue — a red dwarf stays red — and let only a
    // little of the excess whiten the surface.
    let base = obj.pal0.rgb * obj.planet1.x;
    let k = max(max(base.r, max(base.g, base.b)), 1.0);
    var emit = base * (surface * limb / k);
    return mix(emit, vec3<f32>(max(emit.r, max(emit.g, emit.b))), clamp((k - 1.0) * 0.1, 0.0, 0.3));
}

@fragment
fn fs_star(in: SphereVsOut) -> SphereOut {
    let px = sphere_pixel(in.pos.xy);
    if !px.hit {
        discard;
    }
    return SphereOut(vec4<f32>(star_emission(px), 1.0), depth_of(px.rel));
}

// Depth of the scene, read by the flare pass to know what hides the star.
@group(3) @binding(0) var scene_depth: texture_depth_2d;

struct FlareVsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,                          // -1..1 over the quad
    @location(1) @interpolate(flat) elem: vec4<f32>,     // x = element, y = star front depth, z = star radius in uv, w = turn
    @location(2) @interpolate(flat) tint: vec4<f32>,     // rgb = light colour, a = brightness
    @location(3) @interpolate(flat) extra: vec4<f32>,    // x = hue, y = spike lines, z = dispersion
}

const FLARE_OFF = vec4<f32>(2.0, 2.0, 0.0, 1.0);

// Share of the star's disc (16 taps) that is not hidden by nearer geometry.
fn star_visibility(ndc: vec2<f32>, radius_ndc: f32, front_depth: f32) -> f32 {
    let dims = vec2<f32>(textureDimensions(scene_depth));
    let centre = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * dims;
    // The radius is in NDC of the whole image: an export tile is only a part of its height.
    let r_px = clamp(radius_ndc * 0.5 * dims.y / g.win0.y, 2.0, 64.0);
    var seen = 0.0;
    for (var i = 0; i < 16; i++) {
        let a = f32(i) * 2.399963;
        let p = centre + vec2<f32>(cos(a), sin(a)) * (sqrt((f32(i) + 0.5) / 16.0) * r_px);
        if p.x < 0.0 || p.y < 0.0 || p.x >= dims.x || p.y >= dims.y {
            seen += 1.0;
        } else if textureLoad(scene_depth, vec2<i32>(p), 0) <= front_depth * 1.002 + 1e-7 {
            seen += 1.0;
        }
    }
    return seen / 16.0;
}

// Elements of a star's flare (instances): 0 glow, 1 spikes, 2 ring, 3.. ghosts.
@vertex
fn vs_flare(@builtin(vertex_index) vi: u32, @builtin(instance_index) element: u32) -> FlareVsOut {
    var o: FlareVsOut;
    o.pos = FLARE_OFF;
    o.uv = vec2<f32>(0.0);
    o.elem = vec4<f32>(0.0);
    o.tint = vec4<f32>(0.0);
    o.extra = vec4<f32>(0.0);
    let centre = obj.model[3].xyz;
    let clip = g.view_proj * vec4<f32>(centre, 1.0);
    if clip.w <= 1e-6 {
        return o;
    }
    // `ndc_tile` finds pixels of the target; the flare itself is laid out in NDC of the whole
    // image (its ghosts mirror through the centre of the image), then moved back into the tile.
    let ndc_tile = clip.xy / clip.w;
    let ndc = full_ndc(ndc_tile);
    let radius = length(obj.model[0].xyz);
    let r_ndc = radius / (clip.w * g.up.w);
    let aspect = g.right.w / g.up.w;
    let front = g.view_proj * vec4<f32>(centre - normalize(centre) * radius, 1.0);
    var front_depth = 1.0;
    if front.w > 1e-6 {
        front_depth = front.z / front.w;
    }
    let colour = obj.pal0.rgb;
    let intensity = obj.planet1.x;
    let corona = obj.planet1.z;
    let flare = obj.planet1.w;
    let ghosts = u32(obj.pal0.w + 0.5);
    let lines = u32(obj.pal1.x + 0.5);
    let phase = obj.pal2.x;
    let lum = clamp(intensity * 0.5, 0.3, 2.0);
    let near_edge = 1.0 - smoothstep(1.2, 2.0, max(abs(ndc.x), abs(ndc.y)));

    let kind = f32(element);
    var centre_ndc = ndc;
    var half = 0.0;
    var brightness = 0.0;
    var hue = 0.0;
    if element == 0u {
        half = min(r_ndc * (1.6 + 12.0 * corona), 6.0);
        brightness = (0.3 + 0.7 * corona) * lum;
    } else if flare > 0.0 {
        let vis = star_visibility(ndc_tile, r_ndc, front_depth);
        if element == 1u && lines > 0u {
            half = min(0.1 + 0.9 * obj.pal1.y + 2.0 * r_ndc, 3.0);
            brightness = flare * lum * vis * near_edge;
        } else if element == 2u && obj.pal1.z > 0.0 {
            half = (0.3 + 2.0 * r_ndc) * 1.25;
            brightness = flare * obj.pal1.z * 0.5 * lum * vis * near_edge;
        } else if element >= 3u && element - 3u < ghosts {
            let i = element - 3u;
            let k = f32(i + 1u);
            let a = fract(0.618034 * k + phase);
            let b = fract(0.381966 * k + 7.0 * phase);
            var scale = 0.15 + 0.7 * a;
            if i % 2u == 0u {
                scale = -(0.2 + 1.3 * a);
            }
            centre_ndc = ndc * scale;
            half = 0.03 + 0.12 * b * b;
            hue = fract(a + b);
            let off_centre = 0.3 + 0.7 * smoothstep(0.0, 0.6, length(ndc));
            let edge = 1.0 - smoothstep(0.9, 1.5, max(abs(ndc.x), abs(ndc.y)));
            brightness = flare * (0.15 + 0.35 * b) * lum * vis * edge * off_centre;
        }
    }
    if half <= 0.0 || brightness <= 0.0 {
        return o;
    }
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[vi];
    let corner = (centre_ndc + vec2<f32>(c.x * half / aspect, c.y * half) - g.win0.zw) / g.win0.xy;
    o.pos = vec4<f32>(corner, 0.0, 1.0);
    o.uv = c;
    o.elem = vec4<f32>(kind, front_depth, min(r_ndc / half, 1.0), (phase - 0.5) * 0.4);
    o.tint = vec4<f32>(colour, brightness);
    o.extra = vec4<f32>(hue, f32(lines), obj.pal1.w, 0.0);
    return o;
}

fn rainbow(h: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.2831853 * (h + vec3<f32>(0.0, 0.3333, 0.6667)));
}

@fragment
fn fs_flare(in: FlareVsOut) -> @location(0) vec4<f32> {
    let element = u32(in.elem.x + 0.5);
    let r = length(in.uv);
    if r >= 1.0 {
        discard;
    }
    let window = 1.0 - smoothstep(0.6, 1.0, r);
    var shape = vec3<f32>(0.0);
    var light = in.tint.rgb;
    if element == 0u {
        // Glow: hidden where something nearer than the star covers the pixel.
        let hidden = textureLoad(scene_depth, vec2<i32>(in.pos.xy), 0) > in.elem.y * 1.002 + 1e-7;
        if hidden {
            discard;
        }
        let s = r / max(in.elem.z, 1e-4); // distance in star radii
        // Weaker over the disc itself, so the granules still show through.
        let over_disc = mix(0.3, 1.0, smoothstep(0.9, 1.4, s));
        shape = vec3<f32>(over_disc * window / (1.0 + 0.9 * pow(max(s - 0.9, 0.0), 1.5)));
    } else if element == 1u {
        let theta = atan2(in.uv.y, in.uv.x) - in.elem.w;
        let arm = mix(pow(abs(cos(in.extra.y * theta)), 80.0), 1.0, exp(-r * 18.0));
        shape = vec3<f32>(arm * pow(1.0 - r, 2.0) / (1.0 + 14.0 * r) * 1.8);
    } else if element == 2u {
        for (var c = 0; c < 3; c++) {
            let rc = r * (1.0 + in.extra.z * 0.05 * (f32(c) - 1.0));
            let d = (rc - 0.8) / 0.045;
            shape[c] = exp(-d * d);
        }
    } else {
        light = mix(light, rainbow(in.extra.x), 0.6);
        for (var c = 0; c < 3; c++) {
            let q = in.uv * (1.0 + in.extra.z * 0.08 * (f32(c) - 1.0));
            let hex = max(abs(q.x) * 0.866 + abs(q.y) * 0.5, abs(q.y));
            let rim = (hex - 0.9) / 0.08;
            shape[c] = smoothstep(1.0, 0.82, hex) * 0.35 + exp(-rim * rim) * 0.8;
        }
    }
    return vec4<f32>(shape * light * in.tint.a, 1.0);
}
