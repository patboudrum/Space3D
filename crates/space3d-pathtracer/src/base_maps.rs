//! Base colour maps on the GPU: the scene's images as the layers of one `Rgba8UnormSrgb` texture
//! array (see `space3d_mesh::layer_side`: square layers of one common side).
//!
//! There are no mips: a path tracer averages many jittered samples per pixel, which filters a
//! minified image better than any prefiltered chain (and without blurring it). With no image the
//! array is one white 1 x 1 layer, so the binding stays valid.

use std::sync::Arc;

use space3d_mesh::{ImageData, layer_side, resample};
use wgpu::{
    AddressMode, Device, Extent3d, FilterMode, Queue, Sampler, SamplerDescriptor,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor, TextureViewDimension,
};

/// The texture array and its sampler.
pub(crate) struct BaseMaps {
    pub view: TextureView,
    pub sampler: Sampler,
}

impl BaseMaps {
    /// Uploads `images` (at most the device's array layers; the rest read as "no image").
    pub(crate) fn build(device: &Device, queue: &Queue, images: &[ImageData]) -> Self {
        let limits = device.limits();
        let used = &images[..images.len().min(limits.max_texture_array_layers as usize)];
        let white = [ImageData {
            size: [1, 1],
            rgba: Arc::from(vec![255u8; 4]),
        }];
        let layers = if used.is_empty() { &white[..] } else { used };
        let side = if used.is_empty() {
            1
        } else {
            layer_side(used, limits.max_texture_dimension_2d)
        };
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("pt_base_maps"),
            size: Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers.len() as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (layer, image) in layers.iter().enumerate() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &resample(image, side),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: Some(side),
                },
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
        Self {
            view: texture.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                ..Default::default()
            }),
            sampler: device.create_sampler(&SamplerDescriptor {
                label: Some("pt_base_map_sampler"),
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
        }
    }
}
