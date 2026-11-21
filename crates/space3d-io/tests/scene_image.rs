//! Reading a picture file for the image library: real PNG files, and refusals with a reason.

mod common;

use common::TempDir;
use space3d_core::{MAX_IMAGE_NAME, MAX_IMAGE_SIDE, SceneImage};
use space3d_io::{ImageIoError, read_scene_image};

fn write_png(path: &std::path::Path, w: u32, h: u32, rgb: &[u8]) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(rgb)
        .unwrap();
}

#[test]
fn a_png_file_becomes_a_named_image() {
    let dir = TempDir::new("scene-image-ok");
    let path = dir.path("hull plate.png");
    write_png(&path, 2, 1, &[255, 0, 0, 0, 0, 255]);
    let image = read_scene_image(&path).unwrap();
    assert_eq!(image.name, "hull plate.png");
    assert_eq!((image.width(), image.height()), (2, 1));
    assert_eq!(&image.rgba()[..], &[255, 0, 0, 255, 0, 0, 255, 255]);
    // What the project stores reads back the same.
    let back = SceneImage::from_png("hull plate.png", &image.to_png().unwrap()).unwrap();
    assert_eq!(back, image);
}

#[test]
fn a_long_file_name_is_cut_to_what_an_image_may_be_called() {
    let dir = TempDir::new("scene-image-name");
    let path = dir.path(&format!("{}.png", "n".repeat(200)));
    write_png(&path, 1, 1, &[1, 2, 3]);
    let image = read_scene_image(&path).unwrap();
    assert_eq!(image.name.chars().count(), MAX_IMAGE_NAME);
}

#[test]
fn refusals_say_why() {
    let dir = TempDir::new("scene-image-bad");
    let missing = read_scene_image(&dir.path("nothing.png"));
    assert!(
        matches!(missing, Err(ImageIoError::Io { .. })),
        "{missing:?}"
    );

    let text = dir.path("not.png");
    std::fs::write(&text, b"this is not a picture").unwrap();
    assert!(matches!(
        read_scene_image(&text),
        Err(ImageIoError::Codec { format: "PNG", .. })
    ));

    let wide = dir.path("wide.png");
    write_png(
        &wide,
        MAX_IMAGE_SIDE + 1,
        1,
        &vec![0; (MAX_IMAGE_SIDE as usize + 1) * 3],
    );
    match read_scene_image(&wide) {
        Err(ImageIoError::Codec { message, .. }) => assert!(message.contains("out of range")),
        other => panic!("{other:?}"),
    }

    let folder = read_scene_image(&dir.path(""));
    assert!(folder.is_err());
}
