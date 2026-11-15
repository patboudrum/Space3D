//! Scene data as the shader reads it: byte layouts of the lights and the image.

use space3d_spacekit::LightKind;

use crate::scene::{MAX_LIGHTS, PtCamera, PtLight};

pub(crate) fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn vec3(v: glam::DVec3) -> [f32; 3] {
    v.as_vec3().to_array()
}

/// Bytes of the light array the shader declares: [`MAX_LIGHTS`] lights of four `vec4`.
pub(crate) const LIGHTS_SIZE: usize = MAX_LIGHTS * 64;

/// Four `vec4` per light (see `pathtrace.wgsl`), positions relative to the camera.
pub(crate) fn light_bytes(lights: &[PtLight], camera: &PtCamera) -> Vec<u8> {
    let unit = |v: glam::DVec3, fallback: glam::DVec3| {
        let n = v.normalize_or_zero();
        if n == glam::DVec3::ZERO { fallback } else { n }
    };
    let mut out = Vec::new();
    for l in lights
        .iter()
        .filter(|l| l.light.validate().is_ok() && l.world.is_finite())
    {
        let shine = unit(-l.world.z_axis.truncate(), glam::DVec3::NEG_Z);
        let width = unit(l.world.x_axis.truncate(), glam::DVec3::X);
        let (place, kind) = match l.light.kind {
            LightKind::Sun => (-shine, 0.0),
            LightKind::Point => (l.world.w_axis.truncate() - camera.eye, 1.0),
            LightKind::Area => (l.world.w_axis.truncate() - camera.eye, 2.0),
        };
        let [r, g, b] = l.light.radiance();
        let p = vec3(place);
        let s = vec3(shine);
        let x = vec3(width);
        out.extend(bytes(&[
            p[0],
            p[1],
            p[2],
            kind,
            r,
            g,
            b,
            l.light.size,
            s[0],
            s[1],
            s[2],
            l.light.height,
            x[0],
            x[1],
            x[2],
            0.0,
        ]));
    }
    // A uniform array: always whole (`array<Light, 64>`), the unused lights are never read.
    out.resize(LIGHTS_SIZE, 0);
    out
}

/// Linear RGBA to 8-bit sRGB RGBA (values outside `0..=1` are clipped, alpha is 255).
pub(crate) fn srgb8(image: &[[f32; 4]]) -> Vec<u8> {
    let encode = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0 + 0.5) as u8
    };
    image
        .iter()
        .flat_map(|p| [encode(p[0]), encode(p[1]), encode(p[2]), 255])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_encoding_hits_the_known_points() {
        let out = srgb8(&[[0.0, 0.5, 1.0, 1.0], [-3.0, 9.0, 0.25, 0.0]]);
        assert_eq!(out, [0, 188, 255, 255, 0, 255, 137, 255]);
    }
}
