//! The editing grid is an aid of the live view: an exported image never shows it, whichever
//! pass draws it (the main one, the depth-of-field blur, the TAA resolve, the full-screen effects),
//! and the live view gets it back afterwards.

mod common;

use common::post_rig::*;
use common::*;
use space3d_render::{ExportOptions, ExportStatus};
use space3d_spacekit::{AoParams, LensParams, PostParams};

/// A whole one-sample, one-tile export of the empty scene (only the grid to see).
fn export(rig: &mut Rig) -> Vec<u8> {
    let options = ExportOptions {
        samples: 1,
        ..ExportOptions::new([W, H])
    };
    let mut job = rig
        .renderer
        .begin_export(&options, (cam(), Vec::new(), Vec::new()), Vec::new())
        .expect("begin");
    while let ExportStatus::Running(_) = rig.renderer.step_export(&mut job).expect("step") {}
    job.finish()
}

/// Checks one way of drawing: the export is the same with the grid on or off, differs from the
/// live view, and leaves the live view its grid.
fn check(name: &str, post: PostParams, setup: impl Fn(&mut Rig)) {
    let Some(mut rig) = Rig::new() else { return };
    setup(&mut rig);
    let live = rig.shoot(&post, 1, &cam(), &[]);
    rig.renderer.set_grid(false);
    let without = rig.shoot(&post, 1, &cam(), &[]);
    assert_ne!(live, without, "{name}: the live view draws the grid");
    rig.renderer.set_grid(true);
    let exported = export(&mut rig);
    rig.renderer.set_grid(false);
    assert_eq!(exported, export(&mut rig), "{name}: the export has no grid");
    rig.renderer.set_grid(true);
    // (The TAA keeps a history, so the frame is not bit for bit the first one.)
    assert_ne!(
        exported,
        rig.shoot(&post, 1, &cam(), &[]),
        "{name}: the live view has its grid back"
    );
}

#[test]
fn an_export_has_no_grid_in_the_main_pass() {
    check("plain", PostParams::default(), |_| {});
}

#[test]
fn an_export_has_no_grid_with_depth_of_field() {
    check("dof", PostParams::default(), |rig| {
        rig.renderer.set_lens(&LensParams {
            dof: true,
            ..LensParams::default()
        });
    });
}

#[test]
fn an_export_has_no_grid_with_a_full_screen_effect() {
    check("ao", PostParams::default(), |rig| {
        rig.renderer.set_ao(&AoParams {
            enabled: true,
            ..AoParams::default()
        });
    });
}

#[test]
fn an_export_has_no_grid_with_taa() {
    check("taa", taa(), |_| {});
}
