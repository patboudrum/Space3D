use super::*;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space3d-img-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn options(format: ImageFormat) -> ImageOptions {
    ImageOptions {
        format,
        ..ImageOptions::default()
    }
}

/// A picture whose values are all exact half floats (multiples of 1/16 below 128).
fn pattern(width: usize, height: usize) -> Vec<f32> {
    let mut v = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            for c in 0..4 {
                v.push(((x * 7 + y * 13 + c * 3) % 2048) as f32 / 16.0);
            }
        }
    }
    v
}

fn png_back(path: &Path) -> (png::OutputInfo, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::BufReader::new(File::open(path).unwrap()))
        .read_info()
        .unwrap();
    let mut back = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut back).unwrap();
    back.truncate(info.buffer_size());
    (info, back)
}

#[test]
fn a_float_exr_comes_back_bit_for_bit_with_hdr_negative_and_tiny_values() {
    let d = dir("f32");
    let path = d.join("nested").join("a.exr");
    let rgba = vec![
        0.0,
        1.0,
        -2.5,
        1.0, //
        123_456.7,
        1.0e-7,
        0.333_333_34,
        0.5, //
        1.0e30,
        -1.0e-30,
        65_504.0,
        0.0,
        7.0,
        8.0,
        9.0,
        1.0,
        0.1,
        0.2,
        0.3,
        0.4,
        5.5,
        6.5,
        7.5,
        0.25,
    ];
    write_image(&path, [3, 2], &rgba, options(ImageFormat::Exr32)).unwrap();
    let (size, back) = read_exr(&path).unwrap();
    assert_eq!(size, [3, 2]);
    assert_eq!(back, rgba, "32-bit EXR loses nothing");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_half_exr_is_exact_on_half_values_and_rounded_to_half_otherwise() {
    let d = dir("f16");
    let path = d.join("a.exr");
    let mut rgba = pattern(5, 4);
    rgba[0] = 0.1; // not a half value
    rgba[1] = 70_000.0; // beyond the half range
    rgba[2] = f32::NAN;
    rgba[3] = -3.0;
    write_image(&path, [5, 4], &rgba, options(ImageFormat::Exr16)).unwrap();
    let (size, back) = read_exr(&path).unwrap();
    assert_eq!(size, [5, 4]);
    assert_eq!(back[0], f16::from_f32(0.1).to_f32());
    assert!((back[0] - 0.1).abs() < 0.1 / 1024.0);
    assert_eq!(back[1], 65_504.0, "clipped, not infinite");
    assert_eq!(back[2], 0.0, "NaN becomes 0");
    assert_eq!(back[3], -3.0);
    assert_eq!(&back[4..], &rgba[4..], "exact half values are lossless");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_8k_exr_comes_back_without_loss_in_both_precisions() {
    let d = dir("8k");
    let (w, h) = (7680usize, 4320usize);
    let rgba = pattern(w, h);
    for format in [ImageFormat::Exr16, ImageFormat::Exr32] {
        let path = d.join(format!("{format:?}.exr"));
        write_image(&path, [w as u32, h as u32], &rgba, options(format)).unwrap();
        let (size, back) = read_exr(&path).unwrap();
        assert_eq!(size, [7680, 4320]);
        assert!(back == rgba, "{format:?}: the 8K picture changed");
        std::fs::remove_file(&path).unwrap();
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn png_applies_the_chosen_curve_and_never_curves_alpha() {
    let d = dir("png");
    let rgba = [0.0, 0.2, 1.0, 0.5, 2.0, -1.0, f32::NAN, 1.0];
    let p8 = d.join("p8.png");
    write_image(&p8, [2, 1], &rgba, options(ImageFormat::Png8)).unwrap();
    let (info, back) = png_back(&p8);
    assert_eq!((info.width, info.bit_depth), (2, png::BitDepth::Eight));
    // sRGB: 0.2 → 124, alpha 0.5 → 128 (linear), 2.0 clips to 255, negative / NaN to 0.
    assert_eq!(back, [0, 124, 255, 128, 255, 0, 0, 255]);
    let lin = d.join("lin.png");
    let data = ImageOptions {
        format: ImageFormat::Png8,
        transfer: Transfer::Linear,
        ..ImageOptions::default()
    };
    write_image(&lin, [2, 1], &rgba, data).unwrap();
    assert_eq!(png_back(&lin).1[..4], [0, 51, 255, 128], "linear: 0.2 → 51");
    let p16 = d.join("p16.png");
    write_image(&p16, [2, 1], &rgba, options(ImageFormat::Png16)).unwrap();
    let (info, back) = png_back(&p16);
    assert_eq!(info.bit_depth, png::BitDepth::Sixteen);
    let green = u16::from_be_bytes([back[2], back[3]]);
    assert!((i32::from(green) - 31_754).abs() <= 1, "{green}"); // 0.48453 × 65535
    assert_eq!(u16::from_be_bytes([back[6], back[7]]), 32_768);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_linear_png_keeps_identifier_bytes_exactly() {
    let d = dir("ids");
    let path = d.join("id.png");
    let rgba: Vec<f32> = (0..=255u32)
        .flat_map(|k| [k as f32 / 255.0, (255 - k) as f32 / 255.0, 0.5, 1.0])
        .collect();
    let data = ImageOptions {
        format: ImageFormat::Png8,
        transfer: Transfer::Linear,
        ..ImageOptions::default()
    };
    write_image(&path, [256, 1], &rgba, data).unwrap();
    let back = png_back(&path).1;
    for k in 0..256usize {
        assert_eq!(
            (back[k * 4] as usize, back[k * 4 + 1] as usize),
            (k, 255 - k)
        );
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_jpeg_is_a_valid_file_and_quality_changes_its_size() {
    let d = dir("jpg");
    let (w, h) = (64usize, 48usize);
    let rgba: Vec<f32> = (0..w * h)
        .flat_map(|i| {
            let n = (i.wrapping_mul(2_654_435_761) >> 7) % 256;
            [n as f32 / 255.0, (255 - n) as f32 / 255.0, 0.3, 1.0]
        })
        .collect();
    let size_at = |quality| {
        let path = d.join(format!("q{quality}.jpg"));
        let opts = ImageOptions {
            format: ImageFormat::Jpeg,
            quality,
            ..ImageOptions::default()
        };
        write_image(&path, [64, 48], &rgba, opts).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes[..2], [0xFF, 0xD8], "start of image");
        assert_eq!(bytes[bytes.len() - 2..], [0xFF, 0xD9], "end of image");
        bytes.len()
    };
    assert!(size_at(20) < size_at(95));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_bad_request_writes_nothing_and_reports_why() {
    let d = dir("bad");
    let path = d.join("x.exr");
    for (size, len) in [([4, 4], 10), ([0, 4], 0), ([MAX_IMAGE_SIDE + 1, 1], 0)] {
        let err = write_image(&path, size, &vec![0.0; len], ImageOptions::default());
        assert!(matches!(err, Err(ImageIoError::Size { .. })), "{size:?}");
        assert!(!path.exists());
    }
    // A folder in the way: an I/O error, and the folder is left alone.
    std::fs::create_dir_all(&path).unwrap();
    let png = ImageOptions {
        format: ImageFormat::Png8,
        ..ImageOptions::default()
    };
    assert!(matches!(
        write_image(&path, [1, 1], &[0.0; 4], png),
        Err(ImageIoError::Io { .. })
    ));
    assert!(read_exr(&d.join("missing.exr")).is_err());
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn formats_know_their_extension_and_whether_they_are_float() {
    let all: Vec<_> = ImageFormat::ALL.iter().map(|f| f.extension()).collect();
    assert_eq!(all, ["exr", "exr", "png", "png", "jpg"]);
    assert!(ImageFormat::Exr32.is_float() && !ImageFormat::Jpeg.is_float());
}
