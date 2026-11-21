//! Surface materials as the tracer understands them, and their byte layout for the shader.
//!
//! The model is the viewport's (metallic / roughness, specular, clear coat, procedural hull
//! layers, procedural emission map, test checker), so both renderers read the same project.
//! The hull and emission patterns are evaluated by the very same WGSL (`hull.wgsl`,
//! `emission.wgsl`) on the triplanar UVs of the mesh.

use crate::upload::bytes;

/// Procedural hull layers (see `space3d_core::Hull`). All strengths at zero = off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtHull {
    /// Strength of the panel lines (0 = none).
    pub plates: f32,
    /// Plate edge, in local units.
    pub plate_size: f32,
    /// Panel line width as a fraction of the plate size.
    pub line_width: f32,
    /// Per-plate tone and gloss variation.
    pub variation: f32,
    /// Paint chipped down to bare metal.
    pub wear: f32,
    /// Grime in the panel lines.
    pub dirt: f32,
    /// Pattern seed.
    pub seed: u32,
}

impl PtHull {
    /// No procedural layer.
    pub const OFF: PtHull = PtHull {
        plates: 0.0,
        plate_size: 2.0,
        line_width: 0.03,
        variation: 0.0,
        wear: 0.0,
        dirt: 0.0,
        seed: 0,
    };
}

/// How the emission is laid out on the surface (see `space3d_core::EmissionMap`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtEmissionMap {
    /// 0 = the whole surface glows, 1 = light strips, 2 = window grid.
    pub pattern: u32,
    /// Height of a window row / band period, in local units.
    pub cell_size: f32,
    /// Width / height of a window cell.
    pub aspect: f32,
    /// Window (band) size as a fraction of its cell.
    pub fill: f32,
    /// Fraction of windows (rows) that are lit.
    pub lit: f32,
    /// Brightness variation between lit windows.
    pub variation: f32,
    /// Pattern seed.
    pub seed: u32,
}

impl PtEmissionMap {
    /// Uniform glow.
    pub const SOLID: PtEmissionMap = PtEmissionMap {
        pattern: 0,
        cell_size: 0.5,
        aspect: 1.5,
        fill: 0.6,
        lit: 0.7,
        variation: 0.3,
        seed: 0,
    };

    /// Average share of the emission that shows on the surface (what the emissive-triangle
    /// list weighs a triangle by; the shader evaluates the real pattern at the sampled point).
    pub fn mean(&self) -> f32 {
        let cover = match self.pattern {
            0 => return 1.0,
            1 => self.fill,
            _ => self.fill * self.fill,
        };
        (cover * self.lit * (1.0 - self.variation * 0.4)).clamp(1e-3, 1.0)
    }
}

/// A surface material (the viewport's, minus names).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtMaterial {
    /// Linear base colour.
    pub base_color: [f32; 3],
    /// 0 = dielectric, 1 = metal.
    pub metallic: f32,
    /// 0 = mirror-like, 1 = rough (clamped to `0.05..=1` like the viewport).
    pub roughness: f32,
    /// Dielectric reflectance at normal incidence is `0.08 * specular` (0.5 = 4 %).
    pub specular: f32,
    /// Linear emitted radiance (colour times strength), before the emission map.
    pub emission: [f32; 3],
    /// Strength of the glossy clear coat (0 = none): a second dielectric layer (4 %) on top.
    pub clearcoat: f32,
    /// Roughness of the clear coat (clamped to `0.03..=1`).
    pub clearcoat_roughness: f32,
    /// Procedural hull layers.
    pub hull: PtHull,
    /// Lit areas of the emission.
    pub emission_map: PtEmissionMap,
    /// Index into [`crate::PtScene::images`] of the picture that multiplies the base colour
    /// (glTF's `baseColorTexture x baseColorFactor`; alpha ignored). An index past the list
    /// means no picture.
    pub base_map: Option<u32>,
    /// Multiply the colour by a checkerboard of the triplanar UVs.
    pub checker: bool,
    /// Checker cells per UV unit; the picture's repeats per UV unit.
    pub uv_scale: f32,
}

impl PtMaterial {
    /// The look of an object without material (palette index 0).
    pub const DEFAULT: PtMaterial = PtMaterial {
        base_color: [0.34, 0.40, 0.53],
        metallic: 0.0,
        roughness: 0.6,
        specular: 0.5,
        emission: [0.0; 3],
        clearcoat: 0.0,
        clearcoat_roughness: 0.1,
        hull: PtHull::OFF,
        emission_map: PtEmissionMap::SOLID,
        base_map: None,
        checker: false,
        uv_scale: 1.0,
    };

    /// Emitted radiance averaged over the surface (the emission map's mean applied).
    pub fn mean_emission(&self) -> [f32; 3] {
        self.emission.map(|e| e * self.emission_map.mean())
    }
}

/// Bytes per palette entry in the shader: seven `vec4`. Floats 19 (`hull1.w`) and 27
/// (`emap1.w`) are the picture's layer plus one (0 = none) and the UV scale.
pub(crate) const MATERIAL_SIZE: usize = 112;

/// The palette as the shader reads it: entry 0 is the default material, then `palette`.
pub(crate) fn material_bytes(palette: &[PtMaterial]) -> Vec<u8> {
    let mut out = Vec::with_capacity((palette.len() + 1) * MATERIAL_SIZE);
    for m in std::iter::once(&PtMaterial::DEFAULT).chain(palette) {
        let [r, g, b] = m.base_color;
        let [er, eg, eb] = m.emission;
        let (h, e) = (&m.hull, &m.emission_map);
        out.extend(bytes(&[
            r,
            g,
            b,
            m.metallic,
            er,
            eg,
            eb,
            m.roughness,
            m.specular,
            m.clearcoat,
            m.clearcoat_roughness,
            if m.checker { m.uv_scale } else { 0.0 },
            h.plates,
            h.plate_size,
            h.line_width,
            h.variation,
            h.wear,
            h.dirt,
            h.seed as f32,
            m.base_map.map_or(0.0, |layer| layer as f32 + 1.0),
            e.pattern as f32,
            e.cell_size,
            e.aspect,
            e.fill,
            e.lit,
            e.variation,
            e.seed as f32,
            m.uv_scale,
        ]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_has_the_declared_size_and_layout() {
        let m = PtMaterial {
            base_color: [0.1, 0.2, 0.3],
            metallic: 0.4,
            roughness: 0.5,
            specular: 0.25,
            emission: [0.6, 0.7, 0.8],
            clearcoat: 0.75,
            clearcoat_roughness: 0.125,
            hull: PtHull {
                plates: 0.1,
                plate_size: 0.2,
                line_width: 0.3,
                variation: 0.4,
                wear: 0.5,
                dirt: 0.6,
                seed: 7,
            },
            emission_map: PtEmissionMap {
                pattern: 2,
                cell_size: 0.7,
                aspect: 0.8,
                fill: 0.9,
                lit: 0.6,
                variation: 0.5,
                seed: 11,
            },
            base_map: Some(3),
            checker: true,
            uv_scale: 2.0,
        };
        let out = material_bytes(&[m]);
        assert_eq!(out.len(), 2 * MATERIAL_SIZE, "default + one entry");
        let f = |i: usize| {
            let at = MATERIAL_SIZE + i * 4;
            f32::from_le_bytes(out[at..at + 4].try_into().unwrap())
        };
        assert_eq!([f(0), f(1), f(2), f(3)], [0.1, 0.2, 0.3, 0.4]);
        assert_eq!([f(4), f(5), f(6), f(7)], [0.6, 0.7, 0.8, 0.5]);
        assert_eq!([f(8), f(9), f(10), f(11)], [0.25, 0.75, 0.125, 2.0]);
        assert_eq!([f(12), f(13), f(14), f(15)], [0.1, 0.2, 0.3, 0.4]);
        assert_eq!([f(16), f(17), f(18), f(19)], [0.5, 0.6, 7.0, 4.0]);
        assert_eq!([f(20), f(21), f(22), f(23)], [2.0, 0.7, 0.8, 0.9]);
        assert_eq!([f(24), f(25), f(26), f(27)], [0.6, 0.5, 11.0, 2.0]);
    }

    #[test]
    fn the_emission_map_mean_matches_the_pattern() {
        let mut map = PtEmissionMap::SOLID;
        assert_eq!(map.mean(), 1.0);
        map.pattern = 2;
        map.fill = 0.5;
        map.lit = 0.8;
        map.variation = 0.0;
        assert!((map.mean() - 0.2).abs() < 1e-6);
        map.pattern = 1;
        assert!((map.mean() - 0.4).abs() < 1e-6);
    }
}
