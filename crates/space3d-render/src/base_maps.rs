//! Base colour maps of the materials: the scene's images as the layers of one texture array.
//!
//! Every layer has the same square side (a power of two chosen from the largest image, cut down
//! to keep the whole array under [`BUDGET`] bytes), so an image of another size is resampled onto
//! it; the UVs always span 0..1, so the stretch is undone when it is sampled. The mip chain is
//! built here on the CPU, averaging in linear light. The array is rebuilt when an image is
//! added, removed or replaced (told by the identity of its pixels), never per frame.

use std::sync::Arc;

use wgpu::{
    AddressMode, Device, Extent3d, FilterMode, Queue, Sampler, SamplerDescriptor,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor, TextureViewDimension,
};

/// Largest layer side.
pub const MAX_LAYER_SIDE: u32 = 2048;
/// Most bytes (mips included) the texture array may take.
const BUDGET: u64 = 256 << 20;

/// A picture for the base maps: sRGB RGBA, rows from the top.
#[derive(Debug, Clone)]
pub struct ImageData {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// `4 × width × height` bytes.
    pub rgba: Arc<[u8]>,
}

/// The texture array, its view and its sampler.
pub(crate) struct BaseMaps {
    keys: Vec<Arc<[u8]>>,
    view: TextureView,
    sampler: Sampler,
}

/// Side of the layers for these images on a device that allows `limit` pixels (a power of two).
pub(crate) fn layer_side(images: &[ImageData], limit: u32) -> u32 {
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
pub(crate) fn resample(image: &ImageData, side: u32) -> Vec<u8> {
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

fn to_linear(byte: u8) -> f32 {
    let c = f32::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(linear: f32) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let v = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round() as u8
}

/// The next mip level of a `side × side` image: 2 × 2 averages (alpha is averaged as is).
pub(crate) fn next_mip(level: &[u8], side: u32) -> Vec<u8> {
    let half = (side / 2).max(1) as usize;
    let side = side as usize;
    let table: Vec<f32> = (0..=255u8).map(to_linear).collect();
    let mut out = vec![0u8; half * half * 4];
    for y in 0..half {
        for x in 0..half {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| {
                    let (sx, sy) = ((2 * x + dx).min(side - 1), (2 * y + dy).min(side - 1));
                    level[(sy * side + sx) * 4 + c]
                };
                let taps = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                out[(y * half + x) * 4 + c] = if c == 3 {
                    ((taps.iter().map(|&t| u32::from(t)).sum::<u32>() + 2) / 4) as u8
                } else {
                    to_srgb(taps.iter().map(|&t| table[usize::from(t)]).sum::<f32>() / 4.0)
                };
            }
        }
    }
    out
}

impl BaseMaps {
    /// An array with no picture (a white 1 × 1 layer), which keeps the binding valid.
    pub(crate) fn empty(device: &Device, queue: &Queue) -> Self {
        Self::build(device, queue, &[])
    }

    /// The identity of the pixels the array was built from, in layer order.
    pub(crate) fn is_for(&self, images: &[ImageData]) -> bool {
        self.keys.len() == images.len()
            && self
                .keys
                .iter()
                .zip(images)
                .all(|(k, i)| Arc::ptr_eq(k, &i.rgba))
    }

    pub(crate) fn view(&self) -> &TextureView {
        &self.view
    }

    pub(crate) fn sampler(&self) -> &Sampler {
        &self.sampler
    }

    /// Uploads `images` as the layers of a new array.
    pub(crate) fn build(device: &Device, queue: &Queue, images: &[ImageData]) -> Self {
        let side = if images.is_empty() {
            1
        } else {
            layer_side(images, device.limits().max_texture_dimension_2d)
        };
        let layers = images.len().max(1) as u32;
        let mips = 32 - side.leading_zeros();
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("viewport_base_maps"),
            size: Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let white = [ImageData {
            size: [1, 1],
            rgba: Arc::from(vec![255u8; 4]),
        }];
        for (layer, image) in if images.is_empty() {
            &white[..]
        } else {
            images
        }
        .iter()
        .enumerate()
        {
            let mut pixels = resample(image, side);
            let mut level_side = side;
            for mip in 0..mips {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: mip,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: layer as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &pixels,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(level_side * 4),
                        rows_per_image: Some(level_side),
                    },
                    Extent3d {
                        width: level_side,
                        height: level_side,
                        depth_or_array_layers: 1,
                    },
                );
                if mip + 1 < mips {
                    pixels = next_mip(&pixels, level_side);
                    level_side = (level_side / 2).max(1);
                }
            }
        }
        let view = texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("viewport_base_map_sampler"),
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        Self {
            keys: images.iter().map(|i| i.rgba.clone()).collect(),
            view,
            sampler,
        }
    }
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

    #[test]
    fn mips_average_in_linear_light() {
        let level = image(2, 2, |x, y| {
            if (x + y) % 2 == 0 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        let mip = next_mip(&level.rgba, 2);
        // Half black, half white in linear light is 188 in sRGB, not 128.
        assert!((i32::from(mip[0]) - 188).abs() <= 1, "got {}", mip[0]);
        assert_eq!(mip[3], 255);
        assert_eq!(next_mip(&[7, 8, 9, 10], 1).len(), 4);
    }
}
