//! Materials through the shell: one undo step per edit, live preview, what the viewport gets.

use space3d_core::{
    ArrayParams, Material, MaterialId, MaterialTarget, Modifier, ModifierKind, NodeKind,
    PrimitiveKind,
};

use super::*;

fn shell_with_cube() -> (Shell, NodeId) {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Cube),
        parent: None,
    });
    let node = shell.selection().unwrap();
    (shell, node)
}

/// What the viewport gets for `node` (the shell also starts with a demo cube).
fn object(shell: &Shell, node: NodeId) -> crate::scene_objects::SceneObject {
    shell
        .scene_objects()
        .into_iter()
        .find(|o| o.node == node)
        .expect("drawn")
}

/// Creates a material assigned to `target` and returns its id.
fn new_material(shell: &mut Shell, target: MaterialTarget) -> MaterialId {
    shell.apply(EditRequest::AddMaterial(vec![target]));
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    shell.scene().materials().last().unwrap().0
}

#[test]
fn a_new_material_is_named_assigned_and_undone_in_one_step() {
    let (mut shell, node) = shell_with_cube();
    let id = new_material(&mut shell, MaterialTarget::object(node));
    let material = shell.scene().material(id).unwrap();
    assert!(
        material.name.contains('1'),
        "numbered name: {}",
        material.name
    );
    assert_eq!(shell.scene().node(node).unwrap().material, Some(id));
    assert!(shell.has_unsaved_changes());

    shell.undo();
    assert_eq!(shell.scene().material_count(), 0);
    assert_eq!(shell.scene().node(node).unwrap().material, None);
    shell.redo();
    assert_eq!(shell.scene().node(node).unwrap().material, Some(id));
}

#[test]
fn the_viewport_gets_the_object_and_its_face_overrides() {
    let (mut shell, node) = shell_with_cube();
    let hull = new_material(&mut shell, MaterialTarget::object(node));
    let paint = new_material(&mut shell, MaterialTarget::face(node, 4));
    let drawn = object(&shell, node);
    assert_eq!(drawn.material, Some(hull));
    let faces = drawn.face_materials.as_ref().expect("face table");
    assert_eq!(faces.len(), 6);
    assert_eq!(faces[4], Some(paint));
    assert_eq!(faces.iter().flatten().count(), 1, "only the painted face");
    let library: Vec<MaterialId> = shell.materials().iter().map(|(id, _)| *id).collect();
    assert_eq!(library, vec![hull, paint]);

    // An object without per-face overrides carries no table at all.
    shell.apply(EditRequest::AssignMaterial {
        targets: vec![MaterialTarget::face(node, 4)],
        material: None,
    });
    assert!(object(&shell, node).face_materials.is_none());
}

#[test]
fn modifier_copies_are_painted_like_their_source_face() {
    let (mut shell, node) = shell_with_cube();
    new_material(&mut shell, MaterialTarget::face(node, 1));
    let array = Modifier::new(ModifierKind::Array(ArrayParams {
        count: 3,
        ..ArrayParams::default()
    }));
    shell.apply(EditRequest::SetModifiers {
        node,
        modifiers: vec![array],
    });
    let faces = object(&shell, node).face_materials.unwrap();
    assert_eq!(faces.len(), 18);
    assert_eq!(faces.iter().flatten().count(), 3, "face 1 of each copy");
    assert!(
        faces
            .iter()
            .enumerate()
            .all(|(i, m)| m.is_some() == (i % 6 == 1)),
        "{faces:?}"
    );
}

#[test]
fn a_preview_shows_live_without_touching_the_scene_or_the_history() {
    let (mut shell, node) = shell_with_cube();
    let id = new_material(&mut shell, MaterialTarget::object(node));
    let stored = shell.scene().material(id).unwrap().clone();
    let mut live = stored.clone();
    live.base_color = [1.0, 0.0, 0.0];
    shell.apply(EditRequest::PreviewMaterial {
        id,
        material: live.clone(),
    });
    assert_eq!(
        shell.materials()[0].1,
        live,
        "the viewport shows the preview"
    );
    assert_eq!(shell.scene().material(id), Some(&stored), "scene untouched");

    // Undoing or cancelling drops it.
    shell.apply(EditRequest::CancelPreview);
    assert_eq!(shell.materials()[0].1, stored);
    shell.apply(EditRequest::PreviewMaterial { id, material: live });
    shell.undo();
    assert!(
        shell.materials().is_empty(),
        "undo of the creation, preview gone"
    );
}

#[test]
fn recording_an_edit_is_one_undo_step_and_clears_the_preview() {
    let (mut shell, node) = shell_with_cube();
    let id = new_material(&mut shell, MaterialTarget::object(node));
    let mut edited = shell.scene().material(id).unwrap().clone();
    edited.metallic = 0.75;
    shell.apply(EditRequest::PreviewMaterial {
        id,
        material: edited.clone(),
    });
    shell.apply(EditRequest::SetMaterial {
        id,
        material: edited.clone(),
    });
    assert!(shell.material_preview.is_none());
    assert_eq!(shell.scene().material(id), Some(&edited));
    shell.undo();
    assert_eq!(
        shell.scene().material(id).unwrap().metallic,
        Material::new("").metallic
    );
    assert!(
        shell.scene().node(node).unwrap().material.is_some(),
        "creation kept"
    );
}

#[test]
fn refused_edits_are_reported_and_leave_the_scene_alone() {
    let (mut shell, node) = shell_with_cube();
    let id = new_material(&mut shell, MaterialTarget::object(node));
    let before = shell.scene().clone();
    let mut bad = shell.scene().material(id).unwrap().clone();
    bad.roughness = 5.0;
    shell.apply(EditRequest::SetMaterial { id, material: bad });
    assert!(shell.edit_error.is_some(), "the status bar says why");
    assert_eq!(*shell.scene(), before);

    shell.apply(EditRequest::AssignMaterial {
        targets: vec![MaterialTarget::face(node, 99)],
        material: Some(id),
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(*shell.scene(), before);
}

#[test]
fn deleting_a_material_is_one_undo_step() {
    let (mut shell, node) = shell_with_cube();
    let id = new_material(&mut shell, MaterialTarget::object(node));
    shell.apply(EditRequest::RemoveMaterial(id));
    assert!(shell.scene().material(id).is_none());
    assert_eq!(shell.scene().node(node).unwrap().material, None);
    shell.undo();
    assert_eq!(shell.scene().node(node).unwrap().material, Some(id));
}

#[test]
fn a_project_with_materials_survives_save_and_load_through_the_shell_scene() {
    let (mut shell, node) = shell_with_cube();
    new_material(&mut shell, MaterialTarget::object(node));
    new_material(&mut shell, MaterialTarget::face(node, 2));
    let text = space3d_core::scene_to_json(shell.scene()).unwrap();
    let loaded = space3d_core::scene_from_json(&text).unwrap();
    assert_eq!(&loaded, shell.scene());
}

#[test]
fn a_preset_creates_a_named_material_assigned_in_one_undo_step() {
    for language in space3d_i18n::Language::ALL {
        space3d_i18n::set_language(language);
        let (mut shell, node) = shell_with_cube();
        shell.apply(EditRequest::AddPreset {
            preset: "gold",
            targets: vec![MaterialTarget::object(node)],
        });
        assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
        let (id, material) = shell.scene().materials().last().unwrap();
        assert_eq!(material.name, space3d_ui_strings_gold(), "{language:?}");
        assert_eq!(material.metallic, 1.0);
        assert_eq!(shell.scene().node(node).unwrap().material, Some(id));

        shell.undo();
        assert_eq!(shell.scene().material_count(), 0);
        assert_eq!(shell.scene().node(node).unwrap().material, None);
        shell.redo();
        assert_eq!(shell.scene().node(node).unwrap().material, Some(id));
    }
}

fn space3d_ui_strings_gold() -> String {
    crate::strings::preset_name("gold")
}

#[test]
fn an_unknown_preset_is_reported_and_changes_nothing() {
    let (mut shell, node) = shell_with_cube();
    shell.apply(EditRequest::AddPreset {
        preset: "unobtainium",
        targets: vec![MaterialTarget::object(node)],
    });
    assert!(shell.edit_error.is_some());
    assert_eq!(shell.scene().material_count(), 0);
    assert_eq!(shell.scene().node(node).unwrap().material, None);
}

#[test]
fn every_preset_and_category_has_a_translation_in_both_languages() {
    for language in space3d_i18n::Language::ALL {
        space3d_i18n::set_language(language);
        for category in space3d_core::PresetCategory::ALL {
            let text = crate::strings::preset_category(category);
            assert!(
                !text.starts_with("mat-"),
                "{language:?} {category:?}: {text}"
            );
        }
        for preset in space3d_core::PRESETS {
            let text = crate::strings::preset_name(preset.id);
            assert!(
                !text.is_empty() && !text.starts_with("mat-"),
                "{language:?} {}: {text}",
                preset.id
            );
        }
    }
}

#[test]
fn painting_several_faces_is_one_undo_step() {
    let (mut shell, node) = shell_with_cube();
    let paint = new_material(&mut shell, MaterialTarget::face(node, 0));
    let before = shell.scene().clone();
    let steps = shell.history.undo_len();

    shell.apply(EditRequest::AssignMaterial {
        targets: [1, 2, 3].map(|f| MaterialTarget::face(node, f)).to_vec(),
        material: Some(paint),
    });
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert_eq!(shell.history.undo_len(), steps + 1);
    let faces = object(&shell, node).face_materials.unwrap();
    assert_eq!(faces.iter().flatten().count(), 4);

    shell.undo();
    assert_eq!(*shell.scene(), before);

    // A preset on a whole selection: one material, one step, every face.
    shell.apply(EditRequest::AddPreset {
        preset: "gold",
        targets: [4, 5].map(|f| MaterialTarget::face(node, f)).to_vec(),
    });
    assert!(shell.edit_error.is_none(), "{:?}", shell.edit_error);
    assert_eq!(shell.history.undo_len(), steps + 1);
    let faces = object(&shell, node).face_materials.unwrap();
    assert_eq!(faces[4], faces[5]);
    assert!(faces[4].is_some());
}

#[test]
fn a_material_sample_replaces_the_scene_in_one_undo_step_and_frames_the_sphere() {
    let (mut shell, _) = shell_with_cube();
    assert!(shell.apply_material_sample("gold"));
    let scene = shell.scene();
    // The sphere and its three lights; the cube is gone.
    assert_eq!(scene.len(), 4);
    assert!(scene.walk().into_iter().all(|(id, _)| {
        scene
            .node(id)
            .is_some_and(|n| n.kind != NodeKind::Mesh(PrimitiveKind::Cube))
    }));
    assert_eq!(scene.material_count(), 1);
    assert!(shell.selection().is_some());
    shell.undo();
    assert_eq!(shell.scene().material_count(), 0);
    assert!(!shell.scene().is_empty(), "the cube comes back");
}

#[test]
fn an_unknown_material_sample_changes_nothing() {
    let (mut shell, _) = shell_with_cube();
    let before = shell.scene().len();
    assert!(!shell.apply_material_sample("no-such-preset"));
    assert_eq!(shell.scene().len(), before);
}
