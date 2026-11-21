//! The image library of a scene: pictures that materials take their colour from.
//!
//! An image is kept decoded (8 bits per channel, sRGB, straight alpha, rows from the top) so the
//! renderers read it directly; the project file stores it as a PNG. Pixels sit behind an
//! [`Arc`], so cloning a scene or an image is cheap and a renderer can tell "same picture" from
//! "new picture" by identity.

use std::sync::Arc;

/// Stable identifier of an image. Ids are never reused within a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImageId(u32);

impl ImageId {
    /// The raw numeric value (for serialisation).
    pub fn raw(self) -> u32 {
        self.0
    }

    /// Rebuilds an id read from a project file.
    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }
}

/// Most images a scene may hold.
pub const MAX_IMAGES: usize = 32;
/// Longest image name, in characters.
pub const MAX_IMAGE_NAME: usize = 120;
/// Largest width or height of an image, in pixels.
pub const MAX_IMAGE_SIDE: u32 = 4096;
/// Largest PNG file read, in bytes.
pub const MAX_IMAGE_FILE: usize = 64 << 20;

/// Why a picture was refused.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// The bytes are not a PNG file this build can read.
    #[error("not a readable PNG image: {0}")]
    Decode(String),
    /// The picture is empty or larger than [`MAX_IMAGE_SIDE`].
    #[error("image size {width}x{height} is out of range (1..={max} on each side)")]
    Size {
        /// Width found.
        width: u32,
        /// Height found.
        height: u32,
        /// Largest side allowed.
        max: u32,
    },
    /// The pixel buffer does not match the size.
    #[error("image data does not match its size")]
    Pixels,
    /// The name is too long.
    #[error("image name longer than {MAX_IMAGE_NAME} characters")]
    Name,
}

/// A picture of the library.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneImage {
    /// Display name (usually the file name).
    pub name: String,
    width: u32,
    height: u32,
    rgba: Arc<[u8]>,
}

impl SceneImage {
    /// An image from `4 × width × height` bytes of sRGB RGBA, rows from the top.
    pub fn new(
        name: impl Into<String>,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<Self, ImageError> {
        let name = name.into();
        if name.chars().count() > MAX_IMAGE_NAME {
            return Err(ImageError::Name);
        }
        if width == 0 || height == 0 || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
            return Err(ImageError::Size {
                width,
                height,
                max: MAX_IMAGE_SIDE,
            });
        }
        if rgba.len() != width as usize * height as usize * 4 {
            return Err(ImageError::Pixels);
        }
        Ok(Self {
            name,
            width,
            height,
            rgba: rgba.into(),
        })
    }

    /// Decodes a PNG file (any colour type and depth; 16 bits are cut to 8, grey and palette
    /// images are expanded to RGBA).
    pub fn from_png(name: impl Into<String>, bytes: &[u8]) -> Result<Self, ImageError> {
        let decode = |e: png::DecodingError| ImageError::Decode(e.to_string());
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(decode)?;
        let info = reader.info();
        let (width, height) = (info.width, info.height);
        if width == 0 || height == 0 || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
            return Err(ImageError::Size {
                width,
                height,
                max: MAX_IMAGE_SIDE,
            });
        }
        let mut buffer = vec![0; reader.output_buffer_size().ok_or(ImageError::Pixels)?];
        let frame = reader.next_frame(&mut buffer).map_err(decode)?;
        buffer.truncate(frame.buffer_size());
        let rgba = match frame.color_type {
            png::ColorType::Rgba => buffer,
            png::ColorType::Rgb => buffer
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect(),
            png::ColorType::Grayscale => buffer.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::GrayscaleAlpha => buffer
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0], p[1]])
                .collect(),
            png::ColorType::Indexed => return Err(ImageError::Pixels),
        };
        Self::new(name, width, height, rgba)
    }

    /// The picture as a PNG file (8 bits, RGBA).
    pub fn to_png(&self) -> Result<Vec<u8>, ImageError> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let encode = |e: png::EncodingError| ImageError::Decode(e.to_string());
        let mut writer = encoder.write_header().map_err(encode)?;
        writer.write_image_data(&self.rgba).map_err(encode)?;
        writer.finish().map_err(encode)?;
        Ok(out)
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// `4 × width × height` bytes of sRGB RGBA, rows from the top.
    pub fn rgba(&self) -> &Arc<[u8]> {
        &self.rgba
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(width: u32, height: u32) -> Vec<u8> {
        (0..width * height * 4)
            .map(|i| (i * 7 % 256) as u8)
            .collect()
    }

    #[test]
    fn a_png_round_trips_exactly() {
        let image = SceneImage::new("a", 5, 3, pixels(5, 3)).unwrap();
        let back = SceneImage::from_png("a", &image.to_png().unwrap()).unwrap();
        assert_eq!(back, image);
    }

    #[test]
    fn bad_sizes_and_names_are_refused() {
        assert!(matches!(
            SceneImage::new("a", 0, 3, vec![]),
            Err(ImageError::Size { .. })
        ));
        assert!(matches!(
            SceneImage::new("a", MAX_IMAGE_SIDE + 1, 1, vec![]),
            Err(ImageError::Size { .. })
        ));
        assert_eq!(
            SceneImage::new("a", 2, 2, vec![0; 15]),
            Err(ImageError::Pixels)
        );
        let long = "x".repeat(MAX_IMAGE_NAME + 1);
        assert_eq!(
            SceneImage::new(long, 1, 1, vec![0; 4]),
            Err(ImageError::Name)
        );
    }

    #[test]
    fn garbage_is_not_a_png() {
        assert!(matches!(
            SceneImage::from_png("a", b"definitely not a png"),
            Err(ImageError::Decode(_))
        ));
    }

    #[test]
    fn grey_and_rgb_pngs_are_expanded() {
        let encode = |color, depth, data: &[u8]| {
            let mut out = Vec::new();
            let mut e = png::Encoder::new(&mut out, 2, 1);
            e.set_color(color);
            e.set_depth(depth);
            let mut w = e.write_header().unwrap();
            w.write_image_data(data).unwrap();
            w.finish().unwrap();
            out
        };
        let grey = encode(png::ColorType::Grayscale, png::BitDepth::Eight, &[10, 200]);
        let img = SceneImage::from_png("g", &grey).unwrap();
        assert_eq!(&img.rgba()[..], &[10, 10, 10, 255, 200, 200, 200, 255]);
        let rgb = encode(
            png::ColorType::Rgb,
            png::BitDepth::Eight,
            &[1, 2, 3, 4, 5, 6],
        );
        let img = SceneImage::from_png("c", &rgb).unwrap();
        assert_eq!(&img.rgba()[..], &[1, 2, 3, 255, 4, 5, 6, 255]);
        let wide = encode(
            png::ColorType::Grayscale,
            png::BitDepth::Sixteen,
            &[0x80, 0x00, 0xFF, 0xFF],
        );
        let img = SceneImage::from_png("w", &wide).unwrap();
        assert_eq!(
            &img.rgba()[..],
            &[0x80, 0x80, 0x80, 255, 255, 255, 255, 255]
        );
    }
}
