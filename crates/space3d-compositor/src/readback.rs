//! Reading an evaluation's result back from the GPU.

use wgpu::{BufferUsages, Device, Extent3d, Queue, Texture};

use crate::error::CompositeError;
use crate::half::f16_to_f32;

/// The result of an evaluation, still on the GPU.
pub struct Evaluated {
    pub(crate) device: Device,
    pub(crate) queue: Queue,
    pub(crate) size: [u32; 2],
    pub(crate) texture: Texture,
}

impl Evaluated {
    /// Width and height in pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The image as linear RGBA floats, row by row from the top.
    pub fn read_linear(&self) -> Result<Vec<f32>, CompositeError> {
        let [w, h] = self.size;
        let row = w * 8;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("composite_readback"),
            size: u64::from(padded) * u64::from(h),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("composite_readback"),
            });
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = sender.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|_| CompositeError::Readback)?;
        receiver
            .recv()
            .map_err(|_| CompositeError::Readback)?
            .map_err(|_| CompositeError::Readback)?;
        let mapped = buffer
            .get_mapped_range(..)
            .map_err(|_| CompositeError::Readback)?;
        let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
        for line in mapped.chunks_exact(padded as usize) {
            pixels.extend(
                line[..row as usize]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| f16_to_f32(u16::from_le_bytes(*c))),
            );
        }
        Ok(pixels)
    }

    /// The image as 8-bit sRGB RGBA (alpha stays linear), for display.
    pub fn read_srgb8(&self) -> Result<Vec<u8>, CompositeError> {
        let pixels = self.read_linear()?;
        let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        Ok(pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                [p[0], p[1], p[2]]
                    .map(|c| to8(linear_to_srgb(c)))
                    .into_iter()
                    .chain([to8(p[3])])
            })
            .collect())
    }
}

/// The sRGB transfer curve of a linear value in `0..=1`.
fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}
