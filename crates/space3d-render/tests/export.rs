//! Headless GPU tests of the tiled export (P6.4): tiles join without seams, the memory is that of
//! a tile, the settings and the live view are left alone, and 8K goes out as a PNG.

mod common;

use common::post_rig::*;
use common::*;
use space3d_render::{Camera, DrawObject, Export, ExportError, ExportOptions, ExportStatus};
use space3d_spacekit::{AoParams, FogParams, PostParams, ShadowParams, WorldParams};

type Scene = (Camera, Vec<DrawObject>, Vec<space3d_render::InstanceBatch>);

fn scene() -> Scene {
    (cam(), lamp(), Vec::new())
}

/// Runs a whole export into memory: the raw RGBA rows.
fn run(rig: &mut Rig, options: &ExportOptions, scene: Scene) -> Vec<u8> {
    let mut job = rig
        .renderer
        .begin_export(options, scene, Vec::new())
        .expect("begin");
    while let ExportStatus::Running(share) = rig.renderer.step_export(&mut job).expect("step") {
        assert!((0.0..1.0).contains(&share));
    }
    job.finish()
}

fn options(size: [u32; 2], tile: u32, samples: u32) -> ExportOptions {
    ExportOptions {
        size,
        tile,
        samples,
        ..ExportOptions::new(size)
    }
}

/// Everything that looks around a pixel, on: sky, shadows, occlusion, fog with shafts, bloom.
fn busy(rig: &mut Rig) {
    set_lamp(rig, 3.0);
    rig.renderer.set_world(&WorldParams::default());
    rig.renderer.set_shadows(&ShadowParams {
        enabled: true,
        ..ShadowParams::default()
    });
    rig.renderer.set_ao(&AoParams {
        enabled: true,
        ..AoParams::default()
    });
    rig.renderer.set_fog(&FogParams {
        enabled: true,
        rays: 0.5,
        ..FogParams::default()
    });
    rig.renderer.set_post(&bloom(1.0, 0.5));
}

#[test]
fn one_sample_in_one_tile_is_the_image_as_drawn() {
    let Some(mut rig) = Rig::new() else { return };
    busy(&mut rig);
    let live = rig.shoot(&bloom(1.0, 0.5), 1, &cam(), &lamp());
    let exported = run(&mut rig, &options([W, H], 2048, 1), scene());
    assert_eq!(exported, live);
}

#[test]
fn tiles_join_without_seams_even_with_every_screen_space_effect() {
    let Some(mut rig) = Rig::new() else { return };
    busy(&mut rig);
    let whole = run(&mut rig, &options([200, 136], 2048, 1), scene());
    let mut job = rig
        .renderer
        .begin_export(&options([200, 136], 64, 1), scene(), Vec::new())
        .unwrap();
    assert_eq!(job.tiles(), [4, 3]);
    while rig.renderer.step_export(&mut job).unwrap() != ExportStatus::Done {}
    let tiled = job.finish();
    assert_eq!(tiled.len(), whole.len());
    // The same pixels, but for what reaches past the margin (the bloom's far tail) and rounding.
    let worst = max_diff(&whole, &tiled);
    let mean = mean_diff(&whole, &tiled);
    eprintln!("tiles vs whole: worst {worst}, mean {mean}");
    assert!(worst <= 6, "worst difference {worst}");
    assert!(mean < 0.05, "mean difference {mean}");
}

#[test]
fn samples_smooth_the_edges_without_moving_the_picture() {
    let Some(mut rig) = Rig::new() else { return };
    let size = [W, H];
    // The big lit cube of the default view: long edges.
    let cube = || {
        (
            Camera::default(),
            vec![cube_at(1.0, false, None)],
            Vec::new(),
        )
    };
    let one = run(&mut rig, &options(size, 2048, 1), cube());
    let eight = run(&mut rig, &options(size, 2048, 8), cube());
    // An aliased edge is a hard step from one pixel to the next; the averaged samples split the
    // silhouette of the cube (the grid is anti-aliased by its own shader either way).
    let hard_steps = |img: &[u8]| {
        (0..H)
            .flat_map(|y| (1..W).map(move |x| (x, y)))
            .filter(|&(x, y)| luma(pixel(img, x, y)).abs_diff(luma(pixel(img, x - 1, y))) > 150)
            .count()
    };
    let (hard_one, hard_eight) = (hard_steps(&one), hard_steps(&eight));
    assert!(
        hard_eight + 10 <= hard_one,
        "hard steps: {hard_eight} with 8 samples vs {hard_one} with 1"
    );
    assert!(mean_diff(&one, &eight) < 2.0, "the picture moved");
    assert!(eight.chunks(4).all(|p| p[3] == 255), "alpha stays opaque");
}

#[test]
fn the_job_keeps_its_settings_and_leaves_the_live_view_alone() {
    let Some(mut rig) = Rig::new() else { return };
    busy(&mut rig);
    let size = [160, 96];
    let reference = run(&mut rig, &options(size, 64, 2), scene());

    let mut job = rig
        .renderer
        .begin_export(&options(size, 64, 2), scene(), Vec::new())
        .unwrap();
    let mut step = 0;
    while {
        // Between steps the live view carries on and its settings change.
        rig.renderer.set_fog(&FogParams::default());
        rig.renderer.set_ao(&AoParams::default());
        rig.renderer.set_post(&PostParams::default());
        rig.renderer.set_world(&empty_world());
        rig.renderer.render(&Camera::default(), &[]);
        step += 1;
        rig.renderer.step_export(&mut job).unwrap() != ExportStatus::Done
    } {}
    assert!(step > 4);
    assert_eq!(
        job.finish(),
        reference,
        "the export followed the live settings"
    );
    assert_eq!(rig.renderer.size(), Some([W, H]), "the live target is kept");
}

#[test]
fn bad_options_are_refused() {
    let Some(mut rig) = Rig::new() else { return };
    let begin =
        |rig: &mut Rig, o: ExportOptions| rig.renderer.begin_export(&o, scene(), Vec::new());
    assert!(matches!(
        begin(&mut rig, options([0, 10], 256, 1)),
        Err(ExportError::Size(0, 10))
    ));
    assert!(matches!(
        begin(&mut rig, options([10, 20_000], 256, 1)),
        Err(ExportError::Size(..))
    ));
    assert!(matches!(
        begin(&mut rig, options([10, 10], 256, 0)),
        Err(ExportError::Samples(0))
    ));
    assert!(matches!(
        begin(&mut rig, options([10, 10], 256, 9)),
        Err(ExportError::Samples(9))
    ));
}

#[test]
fn a_failing_output_stops_the_export_with_an_error() {
    struct Full;
    impl std::io::Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("disk full"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let Some(mut rig) = Rig::new() else { return };
    let mut job: Export<Full> = rig
        .renderer
        .begin_export(&options([W, H], 2048, 1), scene(), Full)
        .unwrap();
    let result = rig.renderer.step_export(&mut job);
    assert!(matches!(result, Err(ExportError::Io(_))), "{result:?}");
}

/// Peak resident memory of the process so far, in kilobytes (Linux).
fn peak_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

#[test]
fn an_8k_png_is_written_tile_by_tile() {
    let Some(mut rig) = Rig::new() else { return };
    set_lamp(&mut rig, 1.0);
    let size = [7680, 4320];
    let path = std::env::temp_dir().join(format!("space3d-export-8k-{}.png", std::process::id()));
    let file = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
    let mut encoder = png::Encoder::new(file, size[0], size[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let stream = encoder
        .write_header()
        .unwrap()
        .into_stream_writer()
        .unwrap();

    let before = peak_kb();
    let mut job = rig
        .renderer
        .begin_export(&options(size, 2048, 1), scene(), stream)
        .unwrap();
    assert_eq!(job.tiles(), [4, 3]);
    assert!(job.tile_target().iter().all(|&t| t <= 2304));
    while rig.renderer.step_export(&mut job).unwrap() != ExportStatus::Done {}
    job.finish().finish().unwrap();
    let grown = peak_kb()
        .zip(before)
        .map(|(after, before)| after.saturating_sub(before));

    // A valid 8K PNG, with the cube in the middle of a dark picture.
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()))
            .read_info()
            .unwrap();
    let info = reader.info();
    assert_eq!((info.width, info.height), (size[0], size[1]));
    let mut bright = 0usize;
    let mut rows = 0u32;
    while let Some(row) = reader.next_row().unwrap() {
        if rows == size[1] / 2 {
            bright = row.data().chunks(4).filter(|p| p[0] > 150).count();
        }
        rows += 1;
    }
    assert_eq!(rows, size[1]);
    assert!(bright > 200, "no cube on the middle row ({bright})");
    let _ = std::fs::remove_file(&path);
    eprintln!("8K export: process peak grew by {grown:?} kB");
    if let Some(kb) = grown {
        // The whole image is 126 MB raw; the tiles and their targets stay far below a gigabyte.
        assert!(kb < 900_000, "the export grew the process by {kb} kB");
    }
}

#[test]
fn planets_atmospheres_and_lens_flares_do_not_depend_on_the_tiling() {
    use glam::{DMat4, DVec3};
    use space3d_spacekit::{PlanetKind, PlanetParams, StarKind, StarParams};
    let Some(mut rig) = Rig::new() else { return };
    let planet = DrawObject {
        planet: Some(PlanetParams::new(PlanetKind::Terrestrial, 3)),
        ..DrawObject::new(CUBE, DMat4::from_scale(DVec3::splat(1.5)))
    };
    // A star off the centre of the view with its glow, spikes, ring and ghosts: the ghosts mirror
    // through the centre of the *image*, whichever tile draws them.
    let star = DrawObject {
        star: Some(StarParams::new(StarKind::Sun, 5)),
        ..DrawObject::new(
            CUBE,
            DMat4::from_translation(DVec3::new(-3.5, 2.0, -6.0))
                * DMat4::from_scale(DVec3::splat(0.4)),
        )
    };
    let scene = || {
        (
            Camera::default(),
            vec![planet.clone(), star.clone()],
            Vec::new(),
        )
    };
    let whole = run(&mut rig, &options([256, 192], 2048, 1), scene());
    let tiled = run(&mut rig, &options([256, 192], 64, 1), scene());
    let (worst, mean) = (max_diff(&whole, &tiled), mean_diff(&whole, &tiled));
    eprintln!("planet and star, tiles vs whole: worst {worst}, mean {mean}");
    assert!(worst <= 8, "worst difference {worst}");
    assert!(mean < 0.1, "mean difference {mean}");
    // The scene has something to compare: a lit planet and glow.
    assert!(total(&whole) > 200_000);
}
