//! The fog as the shader reads it: a participating medium whose density falls off exponentially
//! with height (the viewport's [`FogParams`]), traced for real (`shaders/pathtrace_fog.wgsl`).

use space3d_spacekit::FogParams;

use crate::scene::PtCamera;

/// Henyey-Greenstein asymmetry for a `glow` of 1; the viewport's glow term uses a fixed 0.55.
const ANISOTROPY_PER_GLOW: f32 = 0.45;
/// Most asymmetric phase function (a strictly forward one cannot be sampled).
const MAX_ANISOTROPY: f32 = 0.9;

/// Asymmetry `g` of the Henyey-Greenstein phase function for a fog's `glow`: 0 scatters evenly
/// in every direction, towards 1 the haze throws its light on along the ray (a halo around the
/// sun). The path tracer has no separate glow term: this *is* the glow.
pub(crate) fn anisotropy(glow: f32) -> f32 {
    (glow * ANISOTROPY_PER_GLOW).clamp(0.0, MAX_ANISOTROPY)
}

/// Two `vec4` for the density noise (`fog2`, `fog3` in `Params`): `fog2` = amount (0 = none),
/// 1 / scale, octaves, the largest factor; `fog3` = the noise coordinates of the camera, so that
/// a camera-relative position `x` samples the noise at `x / scale + fog3.xyz`.
pub(crate) fn noise_params(fog: &FogParams, camera: &PtCamera) -> [f32; 8] {
    let noise = &fog.noise;
    if !noise.is_active() || !fog.enabled || fog.validate().is_err() || !camera.eye.is_finite() {
        return [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    }
    let (scale, o) = (f64::from(noise.scale), noise.offset());
    let at = |i: usize| (camera.eye[i] / scale + o[i]) as f32;
    [
        noise.amount,
        1.0 / noise.scale,
        noise.octaves as f32,
        noise.max_factor(),
        at(0),
        at(1),
        at(2),
        0.0,
    ]
}

/// Two `vec4` (see `Params` in `pathtrace.wgsl`): `fog0` = scattering albedo (the fog's colour)
/// and anisotropy, `fog1` = density at the eye's altitude, 1 / height, share of the sky the fog
/// covers, on / off. Everything is zero when the fog is off or invalid.
pub(crate) fn params(fog: &FogParams, camera: &PtCamera) -> [f32; 8] {
    if !fog.enabled || fog.validate().is_err() || !camera.eye.is_finite() {
        return [0.0; 8];
    }
    let [r, g, b] = fog.color;
    let density = fog.density_at(camera.eye.y) as f32;
    [
        r,
        g,
        b,
        anisotropy(fog.glow),
        density,
        1.0 / fog.height,
        fog.sky,
        1.0,
    ]
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use space3d_spacekit::FogNoise;

    use super::*;

    fn camera(y: f64) -> PtCamera {
        PtCamera::look_at(DVec3::new(5.0, y, 5.0), DVec3::ZERO, DVec3::Y, 1.0)
    }

    #[test]
    fn a_fog_that_is_off_or_invalid_sends_nothing() {
        let mut fog = FogParams::default();
        assert_eq!(params(&fog, &camera(0.0)), [0.0; 8]);
        fog.enabled = true;
        fog.visibility = f32::NAN;
        assert_eq!(params(&fog, &camera(0.0)), [0.0; 8]);
    }

    #[test]
    fn the_density_is_taken_at_the_eye_and_the_phase_follows_the_glow() {
        let fog = FogParams {
            enabled: true,
            color: [0.1, 0.2, 0.3],
            visibility: 100.0,
            height: 10.0,
            base: 0.0,
            glow: 1.0,
            sky: 0.5,
            rays: 0.0,
            noise: FogNoise::default(),
        };
        let at_base = params(&fog, &camera(0.0));
        assert!((at_base[4] - (3.912_023 / 100.0)).abs() < 1e-5);
        let high = params(&fog, &camera(10.0));
        assert!((high[4] / at_base[4] - (-1.0f32).exp()).abs() < 1e-4);
        assert_eq!(&high[..4], &[0.1, 0.2, 0.3, 0.45]);
        assert_eq!(&high[5..], &[0.1, 0.5, 1.0]);
        assert_eq!(anisotropy(2.0), 0.9);
        assert_eq!(anisotropy(0.0), 0.0);
    }

    fn noisy(amount: f32) -> FogParams {
        FogParams {
            enabled: true,
            noise: FogNoise {
                amount,
                ..FogNoise::default()
            },
            ..FogParams::default()
        }
    }

    #[test]
    fn the_noise_sends_nothing_when_it_is_off_or_invalid() {
        let off = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        assert_eq!(noise_params(&noisy(0.0), &camera(0.0)), off);
        assert_eq!(noise_params(&noisy(2.0), &camera(0.0)), off);
        let mut bad = noisy(0.5);
        bad.noise.octaves = 6;
        assert_eq!(noise_params(&bad, &camera(0.0)), off);
        let on = noise_params(&noisy(0.5), &camera(3.0));
        assert_eq!(&on[..4], &[0.5, 1.0 / 40.0, 4.0, 2.0]);
        let mut fog = noisy(0.5);
        fog.enabled = false;
        assert_eq!(noise_params(&fog, &camera(0.0)), off);
    }
}
