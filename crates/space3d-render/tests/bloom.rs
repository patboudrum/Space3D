//! Headless GPU tests of the bloom (P6.3): bright areas glow, and only them, as far as the radius
//! says; with it off (or no intensity) the image is untouched.

mod common;

use common::post_rig::*;
use common::*;
use space3d_spacekit::PostParams;

#[test]
fn off_or_with_no_intensity_the_image_is_untouched() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let plain = rig.shoot(&PostParams::default(), 1, &cam(), &lamp());
    assert_eq!(rig.shoot(&bloom(0.0, 0.5), 1, &cam(), &lamp()), plain);
    // Bloom and TAA both turned off again: same picture as if they never ran.
    rig.shoot(
        &PostParams {
            taa: true,
            ..bloom(1.0, 0.5)
        },
        3,
        &cam(),
        &lamp(),
    );
    assert_eq!(rig.shoot(&PostParams::default(), 1, &cam(), &lamp()), plain);
}

#[test]
fn bright_things_glow_around_themselves_and_nothing_gets_darker() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 4.0);
    let plain = rig.shoot(&PostParams::default(), 1, &cam(), &lamp());
    let glow = rig.shoot(&bloom(1.0, 0.5), 1, &cam(), &lamp());
    // The lamp is in the middle: a pixel just outside its silhouette brightens.
    let edge = (W / 2..W)
        .find(|&x| luma(pixel(&plain, x, H / 2)) < 300)
        .unwrap();
    let x = edge + 3;
    let (near, before) = (pixel(&glow, x, H / 2), pixel(&plain, x, H / 2));
    assert!(luma(near) > luma(before) + 25, "{near:?} vs {before:?}");
    for (g, p) in glow.chunks(4).zip(plain.chunks(4)) {
        assert!(
            g[..3].iter().zip(&p[..3]).all(|(a, b)| a >= b),
            "{g:?} {p:?}"
        );
        assert_eq!(g[3], p[3], "alpha untouched");
    }
}

#[test]
fn what_is_below_the_threshold_does_not_glow() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 0.3);
    let plain = rig.shoot(&PostParams::default(), 1, &cam(), &lamp());
    let high = PostParams {
        bloom_threshold: 0.95,
        ..bloom(4.0, 1.0)
    };
    assert_eq!(rig.shoot(&high, 1, &cam(), &lamp()), plain);
    // Lower the threshold under that brightness and it glows.
    let low = PostParams {
        bloom_threshold: 0.0,
        ..bloom(1.0, 0.5)
    };
    assert!(total(&rig.shoot(&low, 1, &cam(), &lamp())) > total(&plain) + 5000);
}

#[test]
fn more_intensity_is_more_light_and_more_radius_carries_it_further() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 4.0);
    let plain = rig.shoot(&PostParams::default(), 1, &cam(), &lamp());
    let weak = total(&rig.shoot(&bloom(0.3, 0.5), 1, &cam(), &lamp()));
    let strong = total(&rig.shoot(&bloom(2.0, 0.5), 1, &cam(), &lamp()));
    assert!(total(&plain) < weak && weak < strong);
    // Far from the lamp (a corner) a tight halo adds almost nothing, a wide one does.
    let corner = |img: &[u8]| luma(pixel(img, 4, 4));
    let tight = rig.shoot(&bloom(2.0, 0.0), 1, &cam(), &lamp());
    let wide = rig.shoot(&bloom(2.0, 1.0), 1, &cam(), &lamp());
    assert!(
        corner(&wide) > corner(&tight),
        "{} vs {}",
        corner(&wide),
        corner(&tight)
    );
}

#[test]
fn any_target_size_is_safe() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 4.0);
    for size in [[1, 1], [3, 2], [2, 64], [100, 75], [W, H]] {
        rig.renderer.resize(size);
        for post in [
            bloom(1.0, 1.0),
            taa(),
            PostParams {
                bloom: true,
                ..taa()
            },
        ] {
            rig.renderer.set_post(&post);
            for _ in 0..3 {
                rig.renderer.render(&cam(), &lamp());
            }
        }
    }
}
