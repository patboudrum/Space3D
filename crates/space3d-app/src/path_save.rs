//! Saving the picture of the render preview as a PNG (P7.8).

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use space3d_io::ImageIoError;
use space3d_ui::ImageFailure;

use crate::image_errors::{create_failure, png_failure};

/// Writes `rgba` (8 bits per channel, `size` pixels, rows from the top) to `path`, creating its
/// folder. The file is complete or absent: a failure removes what was written.
pub fn write_png(path: &Path, size: [u32; 2], rgba: &[u8]) -> Result<(), ImageFailure> {
    let [width, height] = size;
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        return Err(ImageIoError::Size {
            width,
            height,
            expected,
            got: rgba.len(),
        }
        .into());
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| create_failure(dir, e))?;
    }
    let file = File::create(path).map_err(|e| create_failure(path, e))?;
    let written = (|| -> Result<(), ImageFailure> {
        let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Balanced);
        let mut writer = encoder.write_header().map_err(|e| png_failure(path, e))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| png_failure(path, e))?;
        writer.finish().map_err(|e| png_failure(path, e))?;
        Ok(())
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(path);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_comes_back_pixel_for_pixel() {
        let dir = std::env::temp_dir().join(format!("space3d-save-{}", std::process::id()));
        let path = dir.join("nested").join("render.png");
        let rgba: Vec<u8> = (0..3 * 2 * 4).map(|i| (i * 11) as u8).collect();
        write_png(&path, [3, 2], &rgba).unwrap();
        let mut reader = png::Decoder::new(std::io::BufReader::new(File::open(&path).unwrap()))
            .read_info()
            .unwrap();
        let mut back = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut back).unwrap();
        assert_eq!((info.width, info.height), (3, 2));
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(&back[..info.buffer_size()], &rgba[..]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_picture_of_the_wrong_size_writes_nothing() {
        let path = std::env::temp_dir().join(format!("space3d-bad-{}.png", std::process::id()));
        assert!(matches!(
            write_png(&path, [4, 4], &[0; 10]),
            Err(ImageFailure::Picture(ImageIoError::Size {
                expected: 64,
                got: 10,
                ..
            }))
        ));
        assert!(!path.exists());
    }
}
