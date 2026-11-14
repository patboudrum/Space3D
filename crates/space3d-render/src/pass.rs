//! Render passes: the images besides the finished picture that an export can write, and how
//! their pixels are encoded in the file (see ADR-0044).
//!
//! Every pass is a PNG of the same size as the beauty. The colour passes (beauty, emission,
//! occlusion) are sRGB-encoded and anti-aliased like the picture; the data passes (depth,
//! normal, ID) are drawn once, without the sub-pixel shifts, so that no pixel mixes two objects.

/// Nearest depth the depth pass can tell apart, in scene units; anything nearer reads as this.
pub const DEPTH_MIN: f32 = 1.0e-3;
/// Farthest depth the depth pass can tell apart, in scene units.
pub const DEPTH_MAX: f32 = 1.0e12;
/// The depth pass code of a pixel where nothing is drawn.
pub const DEPTH_NONE: u16 = u16::MAX;

/// One image of a render.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Pass {
    /// The finished picture: sky, lighting, effects (8-bit sRGB RGBA).
    #[default]
    Beauty,
    /// Distance of the surface along the view axis, in scene units (16-bit grey, logarithmic:
    /// see [`encode_depth`]).
    Depth,
    /// World-space normal, `n * 0.5 + 0.5` in RGB; alpha 0 where nothing is drawn.
    Normal,
    /// The light the surfaces emit alone (lit windows, light strips, stars, city lights), sRGB.
    Emission,
    /// Identifier of the object: 24 bits across RGB, see [`encode_id`]; alpha 0 where nothing
    /// is drawn.
    Id,
    /// Ambient occlusion alone: white where nothing is occluded (sRGB-encoded grey).
    Ao,
}

impl Pass {
    /// Every pass, beauty first.
    pub const ALL: [Self; 6] = [
        Self::Beauty,
        Self::Depth,
        Self::Normal,
        Self::Emission,
        Self::Id,
        Self::Ao,
    ];

    /// Short name, used in file names (`image.depth.png`).
    pub fn name(self) -> &'static str {
        match self {
            Self::Beauty => "beauty",
            Self::Depth => "depth",
            Self::Normal => "normal",
            Self::Emission => "emission",
            Self::Id => "id",
            Self::Ao => "ao",
        }
    }

    /// `true` for the passes that are anti-aliased by averaging samples; the others are drawn
    /// once and exactly.
    pub fn averaged(self) -> bool {
        matches!(self, Self::Beauty | Self::Emission | Self::Ao)
    }

    /// Samples per pixel that this pass draws when `requested` were asked for.
    pub fn samples(self, requested: u32) -> u32 {
        if self.averaged() { requested } else { 1 }
    }

    /// Bytes of a pixel in the written image: 2 for the depth (16-bit grey, big-endian), else 4
    /// (8-bit RGBA).
    pub fn bytes_per_pixel(self) -> usize {
        if self == Self::Depth { 2 } else { 4 }
    }

    /// Number the shader switches on (`g.pass0.x`): 0 normal, 1 ID, 2 emission; the depth
    /// reads the depth buffer of the normal pass.
    pub(crate) fn shader_mode(self) -> f32 {
        match self {
            Self::Id => 1.0,
            Self::Emission => 2.0,
            _ => 0.0,
        }
    }
}

/// The 16-bit code of a depth `z` in scene units: its logarithm between [`DEPTH_MIN`] and
/// [`DEPTH_MAX`] (about 1300 steps per octave), so near and far things keep their precision.
/// Non-finite or non-positive depths (nothing drawn) give [`DEPTH_NONE`].
pub fn encode_depth(z: f32) -> u16 {
    if !(z.is_finite() && z > 0.0) {
        return DEPTH_NONE;
    }
    let t = (z / DEPTH_MIN).log2() / (DEPTH_MAX / DEPTH_MIN).log2();
    (t.clamp(0.0, 1.0) * f32::from(DEPTH_NONE - 1) + 0.5) as u16
}

/// The depth in scene units of a code of [`encode_depth`]; infinite for [`DEPTH_NONE`].
pub fn decode_depth(code: u16) -> f32 {
    if code == DEPTH_NONE {
        return f32::INFINITY;
    }
    let t = f32::from(code) / f32::from(DEPTH_NONE - 1);
    DEPTH_MIN * (t * (DEPTH_MAX / DEPTH_MIN).log2()).exp2()
}

/// The RGB bytes of an object identifier (the low 24 bits; red is the lowest byte).
pub fn encode_id(id: u32) -> [u8; 3] {
    let [r, g, b, _] = id.to_le_bytes();
    [r, g, b]
}

/// The identifier of an RGB triple of the ID pass (0 = nothing drawn).
pub fn decode_id([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

/// Big-endian 16-bit codes (as PNG stores them) of the reversed-Z depth values `raw` (native
/// `f32` bytes, as read back from the GPU) of a camera whose near plane is `near`.
pub(crate) fn depth_codes(raw: &[u8], near: f32) -> Vec<u8> {
    raw.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|b| {
            let depth = f32::from_ne_bytes(*b);
            // Reversed Z with an infinite far plane: depth = near / z.
            let code = if depth > 0.0 {
                encode_depth(near / depth)
            } else {
                DEPTH_NONE
            };
            code.to_be_bytes()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_codes_round_trip_within_a_tenth_of_a_percent() {
        for z in [0.01, 1.0, 5.0, 123.4, 1.0e5, 3.0e9] {
            let back = decode_depth(encode_depth(z));
            assert!((back / z - 1.0).abs() < 1.0e-3, "{z} -> {back}");
        }
        assert_eq!(encode_depth(f32::INFINITY), DEPTH_NONE);
        assert_eq!(encode_depth(0.0), DEPTH_NONE);
        assert!(decode_depth(DEPTH_NONE).is_infinite());
        // Nearer is a smaller code, and the range clamps instead of wrapping.
        assert!(encode_depth(1.0) < encode_depth(2.0));
        assert_eq!(encode_depth(1.0e-9), 0);
        assert_eq!(encode_depth(1.0e30), DEPTH_NONE - 1);
    }

    #[test]
    fn ids_round_trip_over_24_bits() {
        for id in [0, 1, 255, 256, 65_537, 0x00ab_cdef] {
            assert_eq!(decode_id(encode_id(id)), id);
        }
        assert_eq!(decode_id(encode_id(0x0100_0001)), 1, "only 24 bits");
    }

    #[test]
    fn data_passes_are_drawn_once() {
        for pass in Pass::ALL {
            assert_eq!(pass.samples(8), if pass.averaged() { 8 } else { 1 });
        }
        assert_eq!(Pass::Depth.bytes_per_pixel(), 2);
        assert_eq!(Pass::Normal.bytes_per_pixel(), 4);
    }

    #[test]
    fn depth_buffer_values_become_big_endian_codes() {
        let near = 0.1_f32;
        let raw: Vec<u8> = [0.0_f32, near / 5.0]
            .iter()
            .flat_map(|v| v.to_ne_bytes())
            .collect();
        let codes = depth_codes(&raw, near);
        assert_eq!(u16::from_be_bytes([codes[0], codes[1]]), DEPTH_NONE);
        let z = decode_depth(u16::from_be_bytes([codes[2], codes[3]]));
        assert!((z - 5.0).abs() < 0.01, "{z}");
    }
}
