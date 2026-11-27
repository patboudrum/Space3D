//! Tests of `path_passes`.

use super::*;

fn passes() -> Passes {
    Passes {
        size: [2, 2],
        depth: vec![1.0, 3.0, f32::INFINITY, 2.0],
        normal: vec![[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0; 3], [0.0, -1.0, 0.0]],
        emission: vec![[0.0; 3], [2.0, 0.5, 0.0], [0.0; 3], [0.0; 3]],
        id: vec![1, 2, 0, 1],
    }
}

#[test]
fn depth_is_bright_near_dark_far_and_black_where_nothing_is_seen() {
    let im = images(&passes(), &[1.0; 4]);
    let d = im.picture(RenderView::Depth).unwrap();
    let px = |i: usize| d[i * 4];
    assert!(
        px(0) > px(3) && px(3) > px(1),
        "{} {} {}",
        px(0),
        px(3),
        px(1)
    );
    assert_eq!(px(2), 0);
    assert!(d.chunks(4).all(|p| p[3] == 255));
}

#[test]
fn normals_map_to_the_unit_cube_and_nothing_is_mid_gray_free() {
    let im = images(&passes(), &[1.0; 4]);
    let n = im.picture(RenderView::Normal).unwrap();
    assert_eq!(&n[0..3], &[128, 128, 255]);
    assert_eq!(&n[4..7], &[255, 128, 128]);
    assert_eq!(&n[12..15], &[128, 0, 128]);
}

#[test]
fn emission_is_clipped_and_ao_is_the_visibility() {
    let im = images(&passes(), &[1.0, 0.5, 0.0, 0.25]);
    let e = im.picture(RenderView::Emission).unwrap();
    assert_eq!(&e[4..8], &[255, 188, 0, 255]);
    let ao = im.picture(RenderView::Ao).unwrap();
    assert_eq!((ao[0], ao[4], ao[8], ao[12]), (255, 128, 0, 64));
}

#[test]
fn identifiers_keep_one_colour_each_and_zero_is_black() {
    let im = images(&passes(), &[1.0; 4]);
    let id = im.picture(RenderView::Id).unwrap();
    assert_eq!(&id[0..3], &id[12..15], "the same node, the same colour");
    assert_ne!(&id[0..3], &id[4..7]);
    assert_eq!(&id[8..11], &[0, 0, 0]);
    assert_ne!(id_color(1), id_color(2));
}

#[test]
fn the_compositor_reads_the_passes_as_linear_values() {
    let im = images(&passes(), &[1.0, 0.5, 0.0, 0.25]);
    let depth = im.source("depth").unwrap();
    assert_eq!(depth.size, [2, 2]);
    assert_eq!(depth.rgba.len(), 16);
    assert_eq!(&depth.rgba[4..8], &[3.0, 3.0, 3.0, 1.0]);
    assert_eq!(&depth.rgba[8..12], &[0.0; 4], "nothing seen: no coverage");
    let normal = im.source("normal").unwrap();
    assert_eq!(
        &normal.rgba[12..16],
        &[0.0, -1.0, 0.0, 1.0],
        "not mapped to 0..1"
    );
    assert_eq!(
        &im.source("emission").unwrap().rgba[4..8],
        &[2.0, 0.5, 0.0, 1.0]
    );
    assert_eq!(&im.source("ao").unwrap().rgba[4..8], &[0.5, 0.5, 0.5, 1.0]);
    let id = im.source("id").unwrap().rgba;
    assert_eq!(&id[0..4], &id[12..16]);
    assert_ne!(&id[0..4], &id[4..8]);
    assert_eq!(&id[8..11], &[0.0; 3]);
    assert!(im.source("image").is_none() && im.source("nope").is_none());
}

#[test]
fn the_image_is_not_a_pass_and_the_typical_depth_is_the_median() {
    assert!(
        images(&passes(), &[1.0; 4])
            .picture(RenderView::Image)
            .is_none()
    );
    assert_eq!(typical_depth(&passes().depth), Some(2.0));
    assert_eq!(typical_depth(&[f32::INFINITY]), None);
}
