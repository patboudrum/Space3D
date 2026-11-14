// Multiple scattering of the GGX lobe (Kulla & Conty 2017). The CPU tabulates, with the same
// visible-normal estimator `bounce` uses (`multiscatter.rs`), the albedo E(mu) of the lobe for
// every roughness and the cosine-weighted mean E_avg; the shader adds the lost energy back as
// a diffuse-like lobe, f_ms = F_ms (1 - E(mu_o)) (1 - E(mu_i)) / (pi (1 - E_avg)).

const MS_MU: u32 = 32u;
const MS_ROUGH: u32 = 32u;
const MS_ROUGH_MIN: f32 = 0.05;

// MS_ROUGH * MS_MU values of E (row = roughness), then E_avg per roughness row.
@group(0) @binding(8) var<uniform> ms_table: array<vec4<f32>, 264>;

fn ms_at(i: u32) -> f32 {
    return ms_table[i >> 2u][i & 3u];
}

// E(mu): albedo of the lobe (Fresnel 1) seen at the cosine `mu`, bilinear in the table.
fn lobe_albedo(mu: f32, roughness: f32) -> f32 {
    let r = clamp((roughness - MS_ROUGH_MIN) / (1.0 - MS_ROUGH_MIN), 0.0, 1.0) * f32(MS_ROUGH - 1u);
    let u = clamp(mu * f32(MS_MU) - 0.5, 0.0, f32(MS_MU - 1u));
    let r0 = u32(floor(r));
    let u0 = u32(floor(u));
    let r1 = min(r0 + 1u, MS_ROUGH - 1u);
    let u1 = min(u0 + 1u, MS_MU - 1u);
    let fr = r - floor(r);
    let fu = u - floor(u);
    let a = mix(ms_at(r0 * MS_MU + u0), ms_at(r0 * MS_MU + u1), fu);
    let b = mix(ms_at(r1 * MS_MU + u0), ms_at(r1 * MS_MU + u1), fu);
    return mix(a, b, fr);
}

// E_avg: the cosine-weighted mean of E.
fn lobe_albedo_mean(roughness: f32) -> f32 {
    let r = clamp((roughness - MS_ROUGH_MIN) / (1.0 - MS_ROUGH_MIN), 0.0, 1.0) * f32(MS_ROUGH - 1u);
    let r0 = u32(floor(r));
    let r1 = min(r0 + 1u, MS_ROUGH - 1u);
    return mix(ms_at(MS_ROUGH * MS_MU + r0), ms_at(MS_ROUGH * MS_MU + r1), r - floor(r));
}
