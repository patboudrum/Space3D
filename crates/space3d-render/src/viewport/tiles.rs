//! The tiling of an export and the pieces of it that touch pixels: the plan of the tiles, the
//! sRGB conversions of the averaging, and the read-back of a tile from the GPU.

use wgpu::{Extent3d, MapMode, Texture, TextureAspect};

use super::export::{ExportError, GRID};

/// The tiles of the image: how many, how big, and their margin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Plan {
    pub full: [u32; 2],
    /// Tiles across and down.
    pub count: [u32; 2],
    /// Pixels of the image one tile covers.
    pub tile: [u32; 2],
    /// Margin around a tile (0 along an axis with a single tile).
    pub margin: [u32; 2],
}

impl Plan {
    pub fn new(full: [u32; 2], tile: u32, margin: u32, limit: u32) -> Result<Self, ExportError> {
        let t0 = tile.min(limit.saturating_sub(2 * margin)) / GRID * GRID;
        if t0 < GRID {
            return Err(ExportError::Limits(limit));
        }
        // One tile along an axis needs no margin; else equal tiles on the grid.
        let axis = |side: u32| {
            let n = side.div_ceil(t0);
            if n == 1 {
                (1, side, 0)
            } else {
                (n, side.div_ceil(n).next_multiple_of(GRID), margin)
            }
        };
        let (x, y) = (axis(full[0]), axis(full[1]));
        Ok(Self {
            full,
            count: [x.0, y.0],
            tile: [x.1, y.1],
            margin: [x.2, y.2],
        })
    }

    /// Size of the render target.
    pub fn target(&self) -> [u32; 2] {
        [
            self.tile[0] + 2 * self.margin[0],
            self.tile[1] + 2 * self.margin[1],
        ]
    }

    /// Top-left pixel of tile `i` of the image, and the pixels of it that are the image's.
    pub fn rect(&self, i: [u32; 2]) -> ([u32; 2], [u32; 2]) {
        let origin = [i[0] * self.tile[0], i[1] * self.tile[1]];
        let size = [0, 1].map(|a| self.tile[a].min(self.full[a] - origin[a]));
        (origin, size)
    }
}

/// Linear value (`0..1`) of every 8-bit sRGB code.
pub(super) fn srgb_to_linear() -> [f32; 256] {
    std::array::from_fn(|i| {
        let c = i as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// The 8-bit sRGB code of a linear value.
pub(super) fn linear_to_srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let c = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0 + 0.5) as u8
}

/// The 4-byte pixels of `size` at `from` of `texture` (read as `aspect`: the colour, or the depth
/// of a depth texture), as tightly packed rows. A depth texture can only be copied whole, so it
/// is, and the rectangle is cut out of the copy.
pub(super) fn read_back(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    (texture, aspect): (&Texture, TextureAspect),
    (from, size): ([u32; 2], [u32; 2]),
) -> Result<Vec<u8>, ExportError> {
    let whole = aspect == TextureAspect::DepthOnly;
    let (copy_from, copy_size) = if whole {
        ([0, 0], [texture.width(), texture.height()])
    } else {
        (from, size)
    };
    let row = copy_size[0] * 4;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("export_readback"),
        size: u64::from(padded) * u64::from(copy_size[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("export_copy"),
    });
    let mut source = texture.as_image_copy();
    source.aspect = aspect;
    source.origin = wgpu::Origin3d {
        x: copy_from[0],
        y: copy_from[1],
        z: 0,
    };
    encoder.copy_texture_to_buffer(
        source,
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(copy_size[1]),
            },
        },
        Extent3d {
            width: copy_size[0],
            height: copy_size[1],
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let (sender, receiver) = std::sync::mpsc::channel();
    buffer.map_async(MapMode::Read, .., move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|_| ExportError::Readback)?;
    receiver
        .recv()
        .map_err(|_| ExportError::Readback)?
        .map_err(|_| ExportError::Readback)?;
    let mapped = buffer
        .get_mapped_range(..)
        .map_err(|_| ExportError::Readback)?;
    let (skip, width) = if whole {
        (from[1] as usize, from[0] as usize * 4)
    } else {
        (0, 0)
    };
    let mut pixels = Vec::with_capacity(size[0] as usize * size[1] as usize * 4);
    for line in mapped
        .chunks_exact(padded as usize)
        .skip(skip)
        .take(size[1] as usize)
    {
        pixels.extend_from_slice(&line[width..width + size[0] as usize * 4]);
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_image_is_one_tile_without_margin() {
        let plan = Plan::new([1920, 1080], 2048, 128, 8192).unwrap();
        assert_eq!(
            (plan.count, plan.tile, plan.margin),
            ([1, 1], [1920, 1080], [0, 0])
        );
        assert_eq!(plan.target(), [1920, 1080]);
    }

    #[test]
    fn an_8k_image_is_cut_into_equal_tiles_on_the_grid() {
        let plan = Plan::new([7680, 4320], 2048, 128, 8192).unwrap();
        assert_eq!(plan.count, [4, 3]);
        assert_eq!(plan.tile, [1920, 1472]);
        assert!(plan.tile.iter().all(|t| t % GRID == 0));
        assert_eq!(plan.margin, [128, 128]);
        // Every pixel is covered by a tile, and the last tiles end at the image.
        assert!(plan.count[0] * plan.tile[0] >= 7680 && plan.count[1] * plan.tile[1] >= 4320);
        let (origin, size) = plan.rect([3, 2]);
        assert_eq!([origin[0] + size[0], origin[1] + size[1]], [7680, 4320]);
        assert!(plan.target().iter().all(|&t| t <= 8192));
    }

    #[test]
    fn tiles_with_their_margin_fit_the_texture_limit() {
        let plan = Plan::new([16384, 16384], 8192, 128, 4096).unwrap();
        assert!(plan.target().iter().all(|&t| t <= 4096), "{plan:?}");
        assert!(Plan::new([4096, 4096], 2048, 128, 256).is_err());
    }

    #[test]
    fn srgb_codes_round_trip() {
        let table = srgb_to_linear();
        for code in 0..=255u8 {
            assert_eq!(linear_to_srgb(table[usize::from(code)]), code);
        }
    }
}
