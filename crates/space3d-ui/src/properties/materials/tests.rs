//! Tests of `materials`.

use super::*;
#[test]
fn colour_encoding_round_trips() {
    for i in 0..=100 {
        let c = i as f32 / 100.0;
        assert!(
            (linear_from_srgb(srgb_from_linear(c)) - c).abs() < 1e-5,
            "{c}"
        );
    }
    assert!(
        srgb_from_linear(0.5) > 0.7,
        "mid linear grey is bright in sRGB"
    );
}
