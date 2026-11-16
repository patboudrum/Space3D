//! IEEE 754 half floats (the GPU images are `rgba16float`), converted by hand to avoid a crate.

/// `value` as the bits of a half float, rounded to nearest even; overflow gives infinity.
pub(crate) fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x007f_ffff;
    if exponent == 0xff {
        // Infinity or NaN (keep a payload bit so NaN stays NaN).
        return sign | 0x7c00 | if mantissa != 0 { 0x0200 } else { 0 };
    }
    let unbiased = exponent - 127;
    if unbiased > 15 {
        return sign | 0x7c00;
    }
    if unbiased >= -14 {
        // Normal half: round the 13 dropped bits; a carry may bump the exponent (correctly).
        let half = (((unbiased + 15) as u32) << 10) | (mantissa >> 13);
        let dropped = mantissa & 0x1fff;
        let up = dropped > 0x1000 || (dropped == 0x1000 && half & 1 == 1);
        return sign | (half + u32::from(up)) as u16;
    }
    if unbiased < -25 {
        return sign;
    }
    // Subnormal half: the implicit bit joins the mantissa, then it shifts into place.
    let full = mantissa | 0x0080_0000;
    let shift = (-unbiased - 1) as u32;
    let half = full >> shift;
    let dropped = full & ((1 << shift) - 1);
    let middle = 1 << (shift - 1);
    let up = dropped > middle || (dropped == middle && half & 1 == 1);
    sign | (half + u32::from(up)) as u16
}

/// The value of the half float with these bits.
pub(crate) fn f16_to_f32(bits: u16) -> f32 {
    let sign = u32::from(bits & 0x8000) << 16;
    let exponent = u32::from((bits >> 10) & 0x1f);
    let mantissa = u32::from(bits & 0x03ff);
    let out = match (exponent, mantissa) {
        (0, 0) => sign,
        (0, m) => {
            // Subnormal: the top set bit becomes the implicit one.
            let zeros = m.leading_zeros();
            sign | ((134 - zeros) << 23) | (((m << (zeros - 21)) & 0x03ff) << 13)
        }
        (0x1f, m) => sign | 0x7f80_0000 | (m << 13),
        (e, m) => sign | ((e + 112) << 23) | (m << 13),
    };
    f32::from_bits(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_half_survives_a_round_trip() {
        for bits in 0..=u16::MAX {
            let value = f16_to_f32(bits);
            if value.is_nan() {
                assert!(f16_to_f32(f32_to_f16(value)).is_nan());
            } else {
                assert_eq!(f32_to_f16(value), bits, "{bits:#06x} = {value}");
            }
        }
    }

    #[test]
    fn known_values_and_rounding() {
        assert_eq!(f32_to_f16(1.0), 0x3c00);
        assert_eq!(f32_to_f16(-2.0), 0xc000);
        assert_eq!(f32_to_f16(65504.0), 0x7bff);
        assert_eq!(f32_to_f16(1.0e6), 0x7c00);
        assert_eq!(f32_to_f16(1.0e-9), 0);
        // Halfway between 1.0 and the next half (1 + 2^-10) rounds to the even one.
        assert_eq!(f32_to_f16(1.0 + 2.0f32.powi(-11)), 0x3c00);
        assert_eq!(f32_to_f16(1.0 + 3.0 * 2.0f32.powi(-11)), 0x3c02);
        assert_eq!(f16_to_f32(0x0001), 2.0f32.powi(-24));
    }
}
