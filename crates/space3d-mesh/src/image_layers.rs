//! Pictures prepared as the layers of one texture array: the sizing and resampling the real-time
//! renderer and the path tracer share (both upload a square layer per image).
//!
//! Every layer has the same square side (a power of two chosen from the largest image, cut down
//! to keep the whole array under a byte budget), so an image of another size is resampled onto
//! it. Material UVs always span 0..1 over an image, so the stretch is undone when it is sampled.

use std::sync::Arc;

/// Largest layer side.
pub const MAX_LAYER_SIDE: u32 = 2048;
/// Most bytes (mips included) the texture array may take.
const BUDGET: u64 = 256 << 20;

/// A picture for the base maps of the materials: sRGB RGBA, rows from the top.
#[derive(Debug, Clone)]
pub struct ImageData {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// `4 × width × height` bytes.
    pub rgba: Arc<[u8]>,
}

/// Side of the layers for these images on a device that allows `limit` pixels (a power of two).
pub fn layer_side(images: &[ImageData], limit: u32) -> u32 {
    let widest = images.iter().flat_map(|i| i.size).max().unwrap_or(1);
    let mut side = widest
        .next_power_of_two()
        .min(MAX_LAYER_SIDE)
        .min(limit.max(1));
    side = 1 << (31 - side.leading_zeros());
    let layers = images.len().max(1) as u64;
    while side > 1 && layers * u64::from(side) * u64::from(side) * 4 * 4 / 3 > BUDGET {
        side /= 2;
    }
    side
}

/// Per output index: the source indices and weights that make it (area average when shrinking,
/// linear interpolation when growing).
fn axis_weights(src: usize, dst: usize) -> Vec<Vec<(usize, f32)>> {
    let scale = src as f32 / dst as f32;
    (0..dst)
        .map(|d| {
            if scale <= 1.0 {
                let at = ((d as f32 + 0.5) * scale - 0.5).clamp(0.0, (src - 1) as f32);
                let lo = at.floor() as usize;
                let hi = (lo + 1).min(src - 1);
                let t = at - lo as f32;
                vec![(lo, 1.0 - t), (hi, t)]
            } else {
                let (from, to) = (d as f32 * scale, (d + 1) as f32 * scale);
                let first = from.floor() as usize;
                let last = (to.ceil() as usize).min(src);
                (first..last)
                    .map(|s| {
                        let overlap = (to.min(s as f32 + 1.0) - from.max(s as f32)).max(0.0);
                        (s, overlap / scale)
                    })
                    .collect()
            }
        })
        .collect()
}

/// `image` resampled onto `side × side` pixels (the colour channels are averaged as stored, which
/// is fine for a resize that stays close to the original).
pub fn resample(image: &ImageData, side: u32) -> Vec<u8> {
    let [sw, sh] = image.size.map(|v| v as usize);
    let side = side as usize;
    if sw == side && sh == side {
        return image.rgba.to_vec();
    }
    let (wx, wy) = (axis_weights(sw, side), axis_weights(sh, side));
    // Horizontal pass into floats, then vertical.
    let mut rows = vec![0.0f32; side * sh * 4];
    for y in 0..sh {
        for (x, taps) in wx.iter().enumerate() {
            for c in 0..4 {
                rows[(y * side + x) * 4 + c] = taps
                    .iter()
                    .map(|&(s, w)| f32::from(image.rgba[(y * sw + s) * 4 + c]) * w)
                    .sum();
            }
        }
    }
    let mut out = vec![0u8; side * side * 4];
    for (y, taps) in wy.iter().enumerate() {
        for x in 0..side {
            for c in 0..4 {
                let v: f32 = taps
                    .iter()
                    .map(|&(s, w)| rows[(s * side + x) * 4 + c] * w)
                    .sum();
                out[(y * side + x) * 4 + c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> ImageData {
        let f = &f;
        let rgba: Vec<u8> = (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| f(x, y)))
            .collect();
        ImageData {
            size: [w, h],
            rgba: rgba.into(),
        }
    }

    #[test]
    fn the_side_is_a_power_of_two_that_fits_the_largest_image_and_the_budget() {
        let big = image(1500, 20, |_, _| [0; 4]);
        assert_eq!(layer_side(std::slice::from_ref(&big), 8192), 2048);
        assert_eq!(layer_side(std::slice::from_ref(&big), 1024), 1024);
        assert_eq!(layer_side(&[image(3, 3, |_, _| [0; 4])], 8192), 4);
        assert_eq!(layer_side(&[], 8192), 1);
        let many = vec![image(2048, 4, |_, _| [0; 4]); 32];
        assert!(
            layer_side(&many, 8192) < 2048,
            "32 layers must not take 2048 each"
        );
    }

    #[test]
    fn resampling_keeps_flat_colours_and_halves_by_area() {
        let flat = image(5, 3, |_, _| [10, 20, 30, 255]);
        let out = resample(&flat, 4);
        assert!(out.chunks(4).all(|p| p == [10, 20, 30, 255]));
        // Two columns black / white shrunk to one column: the middle grey.
        let bars = image(4, 4, |x, _| {
            if x < 2 {
                [0, 0, 0, 255]
            } else {
                [200, 200, 200, 255]
            }
        });
        let out = resample(&bars, 2);
        assert_eq!(&out[..8], &[0, 0, 0, 255, 200, 200, 200, 255]);
        let quarter = resample(&bars, 1);
        assert_eq!(&quarter[..4], &[100, 100, 100, 255]);
    }

    #[test]
    fn growing_interpolates_and_stays_in_range() {
        let two = image(2, 1, |x, _| {
            if x == 0 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        let out = resample(&two, 4);
        let reds: Vec<u8> = out
            .chunks(16)
            .next()
            .unwrap()
            .chunks(4)
            .map(|p| p[0])
            .collect();
        assert_eq!(reds[0], 0);
        assert_eq!(reds[3], 255);
        assert!(reds.windows(2).all(|w| w[0] <= w[1]));
    }
}
