//! Base colour maps of the materials: the scene's images as the layers of one texture array.
//!
//! Every layer has the same square side (a power of two chosen from the largest image, cut down
//! to keep the whole array under a byte budget, see `space3d_mesh::layer_side`), so an image of another size is resampled onto
//! it; the UVs always span 0..1, so the stretch is undone when it is sampled. The mip chain is
//! built here on the CPU, averaging in linear light. The array is rebuilt when an image is
//! added, removed or replaced (told by the identity of its pixels), never per frame.

use std::sync::Arc;

use space3d_mesh::{ImageData, layer_side, resample};
use wgpu::{
    AddressMode, Device, Extent3d, FilterMode, Queue, Sampler, SamplerDescriptor,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor, TextureViewDimension,
};

/// The texture array, its view and its sampler.
pub(crate) struct BaseMaps {
    keys: Vec<Arc<[u8]>>,
    view: TextureView,
    sampler: Sampler,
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
