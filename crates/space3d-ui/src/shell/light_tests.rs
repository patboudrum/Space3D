//! Lights and the lens through the shell: adding, live preview, one undo step per edit, what the
//! viewport gets.

use space3d_core::{LensParams, LightKind, LightParams};

use super::*;

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.apply(EditRequest::AddLight {
        kind: LightKind::Area,
        parent: None,
    });
    shell
}

fn light(shell: &Shell) -> LightParams {
    let id = shell.selection().expect("the new light is selected");
    shell.scene().node(id).unwrap().light.unwrap()
}

#[test]
fn adding_a_light_selects_a_group_that_shines_down_from_above() {
    let shell = shell();
    let id = shell.selection().unwrap();
    let node = shell.scene().node(id).unwrap();
    assert_eq!(node.kind, space3d_core::NodeKind::Group);
    assert_eq!(light(&shell), LightParams::new(LightKind::Area));
    assert!(node.transform.translation.y > 1.0, "above the ground");
    // An area light starts facing down: its -Z axis points to -Y.
    let shine = -(node.transform.rotation * glam::DVec3::Z);
    assert!(shine.y < -0.99, "{shine:?}");
    let drawn = shell.scene_lights();
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].node, id);
    assert_eq!(drawn[0].light, light(&shell));
    assert!(shell.edit_error.is_none() && shell.has_unsaved_changes());
}

#[test]
fn every_kind_can_be_added_and_undo_removes_it() {
    let mut shell = shell();
    for kind in [LightKind::Sun, LightKind::Point] {
        shell.apply(EditRequest::AddLight { kind, parent: None });
        assert_eq!(light(&shell).kind, kind);
    }
    assert_eq!(shell.scene_lights().len(), 3);
    shell.undo();
    assert_eq!(shell.scene_lights().len(), 2);
    shell.redo();
    assert_eq!(shell.scene_lights().len(), 3);
}

#[test]
fn a_preview_is_drawn_but_not_recorded_and_recording_is_one_step() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let stored = light(&shell);
    let edited = LightParams {
        intensity: 12.0,
        ..stored
    };
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewLight(id, edited));
    assert_eq!(shell.scene_lights()[0].light, edited);
    assert_eq!(light(&shell), stored, "the scene is untouched");
    assert_eq!(shell.history.undo_len(), undo_before);

    shell.apply(EditRequest::SetLight(id, edited));
    assert!(shell.light_preview.is_none());
    assert_eq!(light(&shell), edited);
    assert_eq!(shell.history.undo_len(), undo_before + 1);
    shell.undo();
    assert_eq!(light(&shell), stored);
}

#[test]
fn dragging_a_light_with_the_gizmo_moves_the_light_the_viewport_gets() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let mut moved = shell.scene().node(id).unwrap().transform;
    moved.translation.x += 10.0;
    shell.apply(EditRequest::Preview(id, moved));
    let world = shell.scene_lights()[0].world;
    assert_eq!(world.w_axis.x, moved.translation.x);
}

#[test]
fn an_invalid_light_is_reported_and_changes_nothing() {
    let mut shell = shell();
    let id = shell.selection().unwrap();
    let stored = light(&shell);
    shell.apply(EditRequest::SetLight(
        id,
        LightParams {
            intensity: -3.0,
            ..stored
        },
    ));
    assert!(shell.edit_error.is_some());
    assert_eq!(light(&shell), stored);
}

#[test]
fn a_light_under_a_group_keeps_the_group_frame() {
    let mut shell = shell();
    shell.apply(EditRequest::Add {
        kind: space3d_core::NodeKind::Group,
        parent: None,
    });
    let group = shell.selection();
    shell.apply(EditRequest::AddLight {
        kind: LightKind::Sun,
        parent: group,
    });
    let node = shell.scene().node(shell.selection().unwrap()).unwrap();
    assert_eq!(node.parent, group);
    assert_eq!(node.transform.translation, glam::DVec3::ZERO);
}

#[test]
fn the_lens_previews_then_records_one_undoable_step() {
    let mut shell = shell();
    assert_eq!(shell.lens(), LensParams::default());
    let lens = LensParams {
        focal_mm: 135.0,
        dof: true,
        ..LensParams::default()
    };
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewLens(lens));
    assert_eq!(shell.lens(), lens);
    assert_eq!(*shell.scene().lens(), LensParams::default());
    assert_eq!(shell.history.undo_len(), undo_before);

    shell.apply(EditRequest::SetLens(lens));
    assert!(shell.lens_preview.is_none());
    assert_eq!(*shell.scene().lens(), lens);
    shell.undo();
    assert_eq!(shell.lens(), LensParams::default());
    // Undo also drops a preview in progress.
    shell.apply(EditRequest::PreviewLens(lens));
    shell.undo();
    assert_eq!(shell.lens(), LensParams::default());
}

#[test]
fn an_invalid_lens_is_reported_and_changes_nothing() {
    let mut shell = shell();
    shell.apply(EditRequest::SetLens(LensParams {
        f_stop: 0.0,
        ..LensParams::default()
    }));
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.lens(), LensParams::default());
}

#[test]
fn the_fog_previews_then_records_one_undoable_step() {
    use space3d_core::FogParams;
    let mut shell = shell();
    assert_eq!(shell.fog(), FogParams::default());
    let fog = FogParams {
        enabled: true,
        visibility: 90.0,
        ..FogParams::default()
    };
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewFog(fog));
    assert_eq!(shell.fog(), fog);
    assert_eq!(*shell.scene().fog(), FogParams::default());
    assert_eq!(shell.history.undo_len(), undo_before);

    shell.apply(EditRequest::SetFog(fog));
    assert!(shell.fog_preview.is_none());
    assert_eq!(*shell.scene().fog(), fog);
    shell.undo();
    assert_eq!(shell.fog(), FogParams::default());
    // Undo also drops a preview in progress.
    shell.apply(EditRequest::PreviewFog(fog));
    shell.undo();
    assert_eq!(shell.fog(), FogParams::default());
}

#[test]
fn an_invalid_fog_is_reported_and_changes_nothing() {
    use space3d_core::FogParams;
    let mut shell = shell();
    shell.apply(EditRequest::SetFog(FogParams {
        visibility: 0.0,
        ..FogParams::default()
    }));
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.fog(), FogParams::default());
}

#[test]
fn the_shadows_preview_then_record_one_undoable_step() {
    use space3d_core::ShadowParams;
    let mut shell = shell();
    assert_eq!(shell.shadows(), ShadowParams::default());
    let shadows = ShadowParams {
        enabled: true,
        cascades: 2,
        ..ShadowParams::default()
    };
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewShadows(shadows));
    assert_eq!(shell.shadows(), shadows);
    assert_eq!(*shell.scene().shadows(), ShadowParams::default());
    assert_eq!(shell.history.undo_len(), undo_before);

    shell.apply(EditRequest::SetShadows(shadows));
    assert!(shell.shadow_preview.is_none());
    assert_eq!(*shell.scene().shadows(), shadows);
    shell.undo();
    assert_eq!(shell.shadows(), ShadowParams::default());
    // Undo also drops a preview in progress.
    shell.apply(EditRequest::PreviewShadows(shadows));
    shell.undo();
    assert_eq!(shell.shadows(), ShadowParams::default());
}

#[test]
fn invalid_shadows_are_reported_and_change_nothing() {
    use space3d_core::ShadowParams;
    let mut shell = shell();
    shell.apply(EditRequest::SetShadows(ShadowParams {
        resolution: 3,
        ..ShadowParams::default()
    }));
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.shadows(), ShadowParams::default());
}

#[test]
fn the_occlusion_previews_then_records_one_undoable_step() {
    use space3d_core::AoParams;
    let mut shell = shell();
    assert_eq!(shell.ao(), AoParams::default());
    let ao = AoParams {
        enabled: true,
        quality: 3,
        ..AoParams::default()
    };
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewAo(ao));
    assert_eq!(shell.ao(), ao);
    assert_eq!(*shell.scene().ao(), AoParams::default());
    assert_eq!(shell.history.undo_len(), undo_before);

    shell.apply(EditRequest::SetAo(ao));
    assert!(shell.ao_preview.is_none());
    assert_eq!(*shell.scene().ao(), ao);
    shell.undo();
    assert_eq!(shell.ao(), AoParams::default());
    // Undo also drops a preview in progress.
    shell.apply(EditRequest::PreviewAo(ao));
    shell.undo();
    assert_eq!(shell.ao(), AoParams::default());
}

#[test]
fn invalid_occlusion_is_reported_and_changes_nothing() {
    use space3d_core::AoParams;
    let mut shell = shell();
    shell.apply(EditRequest::SetAo(AoParams {
        quality: 0,
        ..AoParams::default()
    }));
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.ao(), AoParams::default());
}

#[test]
fn the_post_processing_previews_then_records_one_undoable_step() {
    use space3d_core::PostParams;
    let mut shell = shell();
    assert_eq!(shell.post(), PostParams::default());
    let post = PostParams {
        bloom: true,
        taa: true,
        ..PostParams::default()
    };
    let undo_before = shell.history.undo_len();
    shell.apply(EditRequest::PreviewPost(post));
    assert_eq!(shell.post(), post);
    assert_eq!(*shell.scene().post(), PostParams::default());
    assert_eq!(shell.history.undo_len(), undo_before);

    shell.apply(EditRequest::SetPost(post));
    assert!(shell.post_preview.is_none());
    assert_eq!(*shell.scene().post(), post);
    shell.undo();
    assert_eq!(shell.post(), PostParams::default());
    // Undo also drops a preview in progress.
    shell.apply(EditRequest::PreviewPost(post));
    shell.undo();
    assert_eq!(shell.post(), PostParams::default());
}

#[test]
fn invalid_post_processing_is_reported_and_changes_nothing() {
    use space3d_core::PostParams;
    let mut shell = shell();
    shell.apply(EditRequest::SetPost(PostParams {
        taa_feedback: 2.0,
        ..PostParams::default()
    }));
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.post(), PostParams::default());
}

#[test]
fn a_star_lights_the_scene_as_a_point_light_of_its_colour_after_the_light_nodes() {
    use space3d_core::{StarKind, StarParams};
    let mut shell = shell();
    let lamp = shell.selection().unwrap();
    shell.apply(EditRequest::AddStar {
        kind: StarKind::BlueGiant,
        parent: None,
    });
    let star = shell.selection().unwrap();
    let lights = shell.scene_lights();
    assert_eq!(lights.len(), 2);
    assert_eq!(lights[0].node, lamp, "light nodes first");
    let l = lights[1];
    assert_eq!(l.node, star);
    let params = StarParams::new(StarKind::BlueGiant, 0);
    assert_eq!(l.light.kind, LightKind::Point);
    assert_eq!(l.light.color, params.color());
    assert!(l.light.color[2] > l.light.color[0], "a blue giant is blue");
    // Radius 2: the strength follows the star's brightness and the square of its radius.
    assert_eq!(l.light.size, 2.0);
    assert!((l.light.intensity - 50.0 * params.intensity * 4.0).abs() < 1e-3);
    assert!(l.light.validate().is_ok());

    // Editing the star live changes its light live; undo removes the light with the star.
    let hot = StarParams {
        intensity: 1.0,
        ..params
    };
    shell.apply(EditRequest::PreviewStar(star, hot));
    assert!((shell.scene_lights()[1].light.intensity - 200.0).abs() < 1e-3);
    shell.undo();
    assert_eq!(shell.scene_lights().len(), 1);
}

#[test]
fn a_huge_star_gives_a_valid_clamped_light() {
    use space3d_core::{SetTransform, StarKind, Transform};
    let mut shell = shell();
    shell.apply(EditRequest::AddStar {
        kind: StarKind::Sun,
        parent: None,
    });
    let star = shell.selection().unwrap();
    let from = shell.scene().node(star).unwrap().transform;
    let to = Transform {
        scale: glam::DVec3::splat(6.0e6),
        ..from
    };
    shell
        .history
        .execute(&mut shell.scene, SetTransform::from_to(star, from, to))
        .unwrap();
    let l = shell.scene_lights()[1];
    assert!(l.light.validate().is_ok(), "{:?}", l.light);
    assert_eq!(l.light.size, space3d_core::MAX_LIGHT_SIZE);
    assert_eq!(l.light.intensity, space3d_core::MAX_LOCAL_INTENSITY);
}
