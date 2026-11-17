//! The LUT node: reads the `.cube` file, uploads it as a 3D texture, applies it.

use std::path::Path;

use wgpu::{Extent3d, Texture, TextureUsages};

use super::Run;
use crate::error::CompositeError;
use crate::gpu::{Compositor, params};
use crate::graph::NodeId;
use crate::half::f32_to_f16;
use crate::kind::NodeKind;
use crate::lut::Lut3d;

impl Compositor {
    /// A 3D `rgba16float` texture holding the table (x = red, y = green, z = blue).
    fn upload_lut(&self, lut: &Lut3d) -> Texture {
        let n = lut.size;
        let extent = Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: n,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("composite_lut"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bytes: Vec<u8> = lut
            .data
            .iter()
            .flat_map(|[r, g, b]| [*r, *g, *b, 1.0])
            .flat_map(|v| f32_to_f16(v).to_le_bytes())
            .collect();
        self.queue.write_texture(
            texture.as_image_copy(),
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(n * 8),
                rows_per_image: Some(n),
            },
            extent,
        );
        texture
    }
}

impl Run<'_> {
    /// The image of `from` run through the table of the node (unchanged without a file).
    pub(crate) fn lut(
        &mut self,
        kind: &NodeKind,
        from: Option<NodeId>,
    ) -> Result<Texture, CompositeError> {
        let NodeKind::Lut { path, strength } = kind else {
            unreachable!("only LUT nodes come here");
        };
        let lut = if path.trim().is_empty() {
            Lut3d::identity(2)
        } else {
            Lut3d::read(Path::new(path.trim())).map_err(|reason| CompositeError::Lut {
                path: path.clone(),
                reason,
            })?
        };
        let limit = self.compositor.device.limits().max_texture_dimension_3d;
        if lut.size > limit {
            return Err(CompositeError::Lut {
                path: path.clone(),
                reason: crate::lut::LutError::BadSize(lut.size),
            });
        }
        let table = self.compositor.upload_lut(&lut);
        let image = self.input(from);
        let [x0, y0, z0] = lut.domain_min;
        let [x1, y1, z1] = lut.domain_max;
        let values = params([x0, y0, z0, strength.clamp(0.0, 1.0), x1, y1, z1]);
        let pipeline = self.compositor.lut.clone();
        let out = self.dispatch_with(&pipeline, values, &image, &image, Some(&table));
        self.release(from);
        Ok(out)
    }
}
