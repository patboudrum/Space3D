//! Writing and reading pictures: OpenEXR (16-bit half or 32-bit float), PNG (8 or 16 bits) and
//! JPEG. Pictures are linear RGBA floats, rows from the top; the file is complete or absent.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use exr::prelude::{ReadChannels, ReadLayers, f16};

/// The largest side of a picture, in pixels (the 16-bit sizes of PNG and JPEG are the limit).
pub const MAX_IMAGE_SIDE: u32 = 65_535;

/// What a picture is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImageFormat {
    /// OpenEXR, half floats: linear light, HDR kept (up to 65504), 11 bits of precision.
    #[default]
    Exr16,
    /// OpenEXR, 32-bit floats: linear light, nothing lost.
    Exr32,
    /// PNG, 8 bits per channel.
    Png8,
    /// PNG, 16 bits per channel.
    Png16,
    /// JPEG (lossy, no alpha).
    Jpeg,
}

impl ImageFormat {
    /// Every format, in the order a menu shows them.
    pub const ALL: [Self; 5] = [
        Self::Exr16,
        Self::Exr32,
        Self::Png8,
        Self::Png16,
        Self::Jpeg,
    ];

    /// The extension of its files, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Exr16 | Self::Exr32 => "exr",
            Self::Png8 | Self::Png16 => "png",
            Self::Jpeg => "jpg",
        }
    }

    /// Whether the file keeps linear floating-point values (so it needs no tone mapping).
    pub fn is_float(self) -> bool {
        matches!(self, Self::Exr16 | Self::Exr32)
    }
}

/// How the linear values become the integers of a PNG or JPEG (EXR is always linear).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Transfer {
    /// The sRGB curve: what a picture to look at needs.
    #[default]
    Srgb,
    /// The values as they are, clipped to `0..=1`: what a data pass (normals, identifiers) needs.
    Linear,
}

/// How [`write_image`] writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageOptions {
    /// The file format.
    pub format: ImageFormat,
    /// The curve of PNG and JPEG colour.
    pub transfer: Transfer,
    /// JPEG quality, `1..=100`.
    pub quality: u8,
}

impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            format: ImageFormat::default(),
            transfer: Transfer::default(),
            quality: 92,
        }
    }
}

/// Why a picture could not be written or read.
#[derive(Debug, thiserror::Error)]
pub enum ImageIoError {
    /// The pixel buffer does not match the size, or the size is empty or too large.
    #[error("a picture of {width} x {height} pixels needs {expected} values, got {got}")]
    Size {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
        /// Values expected (4 per pixel).
        expected: usize,
        /// Values given.
        got: usize,
    },
    /// The file or its folder could not be created.
    #[error("cannot write {path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// What the system said.
        source: std::io::Error,
    },
    /// The encoder or decoder refused.
    #[error("{format} error on {path}: {message}")]
    Codec {
        /// The format involved.
        format: &'static str,
        /// The file.
        path: PathBuf,
        /// What the codec said.
        message: String,
    },
}

/// Writes `rgba` (linear RGBA, `4 × width × height` floats, rows from the top) to `path`,
/// creating its folder. A failure removes what was written. NaN becomes 0; an EXR in half floats
/// clips at ±65504. A JPEG has no alpha: the colour is laid over black.
pub fn write_image(
    path: &Path,
    size: [u32; 2],
    rgba: &[f32],
    options: ImageOptions,
) -> Result<(), ImageIoError> {
    let [width, height] = size;
    let expected = width as usize * height as usize * 4;
    if width == 0 || height == 0 || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
        return Err(ImageIoError::Size {
            width,
            height,
            expected,
            got: rgba.len(),
        });
    }
    if rgba.len() != expected {
        return Err(ImageIoError::Size {
            width,
            height,
            expected,
            got: rgba.len(),
        });
    }
    let io = |source| ImageIoError::Io {
        path: path.to_path_buf(),
        source,
    };
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let codec = |format, message: String| ImageIoError::Codec {
        format,
        path: path.to_path_buf(),
        message,
    };
    let (w, h) = (width as usize, height as usize);
    let written = match options.format {
        ImageFormat::Exr16 => write_exr(path, w, h, |i| f16::from_f32(clip_half(rgba[i])), rgba)
            .map_err(|m| codec("EXR", m)),
        ImageFormat::Exr32 => {
            write_exr(path, w, h, |i| finite(rgba[i]), rgba).map_err(|m| codec("EXR", m))
        }
        ImageFormat::Png8 | ImageFormat::Png16 => {
            write_png(path, size, rgba, options).map_err(|m| match m {
                PngFail::Io(e) => io(e),
                PngFail::Codec(m) => codec("PNG", m),
            })
        }
        ImageFormat::Jpeg => write_jpeg(path, size, rgba, options).map_err(|m| codec("JPEG", m)),
    };
    if written.is_err() {
        let _ = std::fs::remove_file(path);
    }
    written
}

/// Reads an OpenEXR file (its first RGBA layer; a missing alpha reads as 1) as linear RGBA
/// floats. Half floats come back exactly.
pub fn read_exr(path: &Path) -> Result<([u32; 2], Vec<f32>), ImageIoError> {
    let codec = |message: String| ImageIoError::Codec {
        format: "EXR",
        path: path.to_path_buf(),
        message,
    };
    let image = exr::prelude::read()
        .no_deep_data()
        .largest_resolution_level()
        .rgba_channels(
            |size, _| (size.width(), vec![0.0f32; size.width() * size.height() * 4]),
            |(width, pixels), at, (r, g, b, a): (f32, f32, f32, f32)| {
                let i = (at.y() * *width + at.x()) * 4;
                pixels[i..i + 4].copy_from_slice(&[r, g, b, a]);
            },
        )
        .first_valid_layer()
        .all_attributes()
        .from_file(path)
        .map_err(|e| codec(e.to_string()))?;
    let size = image.layer_data.size;
    let (_, pixels) = image.layer_data.channel_data.pixels;
    Ok(([size.width() as u32, size.height() as u32], pixels))
}

fn finite(v: f32) -> f32 {
    if v.is_nan() { 0.0 } else { v }
}

fn clip_half(v: f32) -> f32 {
    finite(v).clamp(-65_504.0, 65_504.0)
}

/// Writes an EXR whose samples are `sample(index into rgba)`.
fn write_exr<T: exr::prelude::IntoSample>(
    path: &Path,
    width: usize,
    height: usize,
    sample: impl Fn(usize) -> T + Sync,
    rgba: &[f32],
) -> Result<(), String> {
    debug_assert_eq!(rgba.len(), width * height * 4);
    exr::prelude::write_rgba_file(path, width, height, |x, y| {
        let i = (y * width + x) * 4;
        (sample(i), sample(i + 1), sample(i + 2), sample(i + 3))
    })
    .map_err(|e| e.to_string())
}

/// The display value `0..=1` of a linear component.
fn encode(value: f32, transfer: Transfer) -> f32 {
    let v = finite(value).clamp(0.0, 1.0);
    match transfer {
        Transfer::Linear => v,
        Transfer::Srgb if v <= 0.003_130_8 => v * 12.92,
        Transfer::Srgb => 1.055 * v.powf(1.0 / 2.4) - 0.055,
    }
}

enum PngFail {
    Io(std::io::Error),
    Codec(String),
}

fn write_png(
    path: &Path,
    [width, height]: [u32; 2],
    rgba: &[f32],
    options: ImageOptions,
) -> Result<(), PngFail> {
    let file = File::create(path).map_err(PngFail::Io)?;
    let sixteen = options.format == ImageFormat::Png16;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(if sixteen {
        png::BitDepth::Sixteen
    } else {
        png::BitDepth::Eight
    });
    encoder.set_compression(png::Compression::Balanced);
    let codec = |e: png::EncodingError| PngFail::Codec(e.to_string());
    let mut writer = encoder.write_header().map_err(codec)?;
    // Alpha is coverage, never curved.
    let value = |i: usize, c: usize| {
        if c == 3 {
            encode(rgba[i + 3], Transfer::Linear)
        } else {
            encode(rgba[i + c], options.transfer)
        }
    };
    let mut stream = writer.stream_writer().map_err(codec)?;
    let mut row = Vec::new();
    for y in 0..height as usize {
        row.clear();
        for x in 0..width as usize {
            let i = (y * width as usize + x) * 4;
            for c in 0..4 {
                let v = value(i, c);
                if sixteen {
                    row.extend_from_slice(&((v * 65_535.0 + 0.5) as u16).to_be_bytes());
                } else {
                    row.push((v * 255.0 + 0.5) as u8);
                }
            }
        }
        std::io::Write::write_all(&mut stream, &row).map_err(PngFail::Io)?;
    }
    stream.finish().map_err(codec)
}

fn write_jpeg(
    path: &Path,
    [width, height]: [u32; 2],
    rgba: &[f32],
    options: ImageOptions,
) -> Result<(), String> {
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for p in rgba.as_chunks::<4>().0 {
        let alpha = encode(p[3], Transfer::Linear);
        // Over black: the colour is straight, so it is weighted by the coverage.
        rgb.extend(
            p[..3]
                .iter()
                .map(|&c| (encode(c * alpha, options.transfer) * 255.0 + 0.5) as u8),
        );
    }
    let quality = options.quality.clamp(1, 100);
    jpeg_encoder::Encoder::new_file(path, quality)
        .and_then(|e| {
            e.encode(
                &rgb,
                width as u16,
                height as u16,
                jpeg_encoder::ColorType::Rgb,
            )
        })
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
