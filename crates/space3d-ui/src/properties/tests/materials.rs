//! The Material section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{MaterialId, MaterialTarget};

use super::*;
use crate::properties::materials::{SlotChoice, slot_choice};
use crate::strings::MatText;

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

/// Adds a material to the library (and assigns it to the harness's object if `assign`).
fn add_material(h: &mut Harness, name: &str, assign: bool) -> MaterialId {
    let id = h.scene.allocate_material_id();
    let mut add = AddMaterial::new(id, Material::new(name));
    if assign {
        add = add.assigned_to(MaterialTarget::object(h.node));
    }
    h.history.execute(&mut h.scene, add).unwrap();
    id
}

fn stored(h: &Harness, id: MaterialId) -> Material {
    h.scene.material(id).unwrap().clone()
}

/// Presses on `at`, drags by `dx` over a few frames and releases; returns every request sent.
fn drag(h: &mut Harness, at: egui::Pos2, dx: f32) -> Vec<EditRequest> {
    let mut all = h.frame(vec![Event::PointerMoved(at)]);
    all.extend(h.frame(vec![press(at, true)]));
    for step in [0.3, 0.6, 1.0] {
        all.extend(h.frame(vec![Event::PointerMoved(at + Vec2::new(dx * step, 0.0))]));
    }
    all.extend(h.frame(vec![press(at + Vec2::new(dx, 0.0), false)]));
    all
}

fn sets(requests: &[EditRequest]) -> Vec<&EditRequest> {
    requests
        .iter()
        .filter(|r| matches!(r, EditRequest::SetMaterial { .. }))
        .collect()
}

#[test]
fn without_a_material_a_hint_and_the_new_button_show_up() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![]);
        assert!(h.frame(vec![]).is_empty());
        assert!(
            has(&h, "material-new") && has(&h, "slot-object"),
            "{language:?}"
        );
        assert!(!has(&h, "slot-face"), "no face selected");
        assert!(!has(&h, "material-name"), "nothing to edit yet");
    }
}

#[test]
fn new_assigns_to_the_object_or_to_the_selected_face() {
    let mut h = Harness::cube(vec![]);
    let at = h.centre("material-new");
    let target = MaterialTarget::object(h.node);
    assert_eq!(h.click(at), vec![EditRequest::AddMaterial(vec![target])]);

    let mut h = Harness::cube(vec![]);
    h.faces = vec![3];
    let at = h.centre("material-new");
    let target = MaterialTarget::face(h.node, 3);
    assert_eq!(h.click(at), vec![EditRequest::AddMaterial(vec![target])]);
    assert!(has(&h, "slot-face"), "the face slot is shown");

    // A face that does not exist (stale selection) is ignored.
    let mut h = Harness::cube(vec![]);
    h.faces = vec![99];
    h.frame(vec![]);
    assert!(!has(&h, "slot-face"));
}

#[test]
fn the_slot_lists_the_library_and_assigns_one_request_per_choice() {
    let mut h = Harness::cube(vec![]);
    let (a, b) = (
        add_material(&mut h, "Alpha", true),
        add_material(&mut h, "Beta", false),
    );
    let at = h.centre("slot-object");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(
        has(&h, &format!("slot-object-{}", b.raw())),
        "{:?}",
        h.panel.marks
    );
    let item = h.rect(&format!("slot-object-{}", b.raw())).center();
    let requests = h.click(item);
    let target = MaterialTarget::object(h.node);
    assert_eq!(
        requests,
        vec![EditRequest::AssignMaterial {
            targets: vec![target],
            material: Some(b)
        }]
    );
    assert_eq!(h.scene.node(h.node).unwrap().material, Some(b));

    // Choosing what is already assigned sends nothing; "none" clears the slot.
    let at = h.centre("slot-object");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    let same = h.rect(&format!("slot-object-{}", b.raw())).center();
    assert!(h.click(same).is_empty());
    let at = h.centre("slot-object");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    let none = h.rect("slot-object-none").center();
    assert_eq!(
        h.click(none),
        vec![EditRequest::AssignMaterial {
            targets: vec![target],
            material: None
        }]
    );
    let _ = a;
}

#[test]
fn a_face_slot_edits_the_face_material_and_falls_back_to_the_object() {
    let mut h = Harness::cube(vec![]);
    let object = add_material(&mut h, "Hull", true);
    let paint = add_material(&mut h, "Paint", false);
    h.faces = vec![2];
    // The face has no override: the editor shows the object's material.
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(has(&h, "slot-face") && has(&h, "material-name"));
    let at = h.centre("slot-face");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    let item = h.rect(&format!("slot-face-{}", paint.raw())).center();
    let requests = h.click(item);
    let target = MaterialTarget::face(h.node, 2);
    assert_eq!(
        requests,
        vec![EditRequest::AssignMaterial {
            targets: vec![target],
            material: Some(paint)
        }]
    );
    let node = h.scene.node(h.node).unwrap();
    assert_eq!(node.material_of_face(2), Some(paint));
    assert_eq!(node.material_of_face(0), Some(object));
}

#[test]
fn with_several_faces_selected_new_and_the_slot_go_to_all_of_them() {
    let mut h = Harness::cube(vec![]);
    let paint = add_material(&mut h, "Paint", false);
    h.faces = vec![1, 4, 2];
    let targets: Vec<_> = [1, 4, 2]
        .into_iter()
        .map(|f| MaterialTarget::face(h.node, f))
        .collect();
    h.frame(vec![]);
    let at = h.centre("material-new");
    assert_eq!(h.click(at), vec![EditRequest::AddMaterial(targets.clone())]);

    // The slot is one list for the whole selection; picking sends every face at once, even when
    // the choice equals what the active face already has.
    h.frame(vec![]);
    let at = h.centre("slot-face");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    let item = h.rect(&format!("slot-face-{}", paint.raw())).center();
    assert_eq!(
        h.click(item),
        vec![EditRequest::AssignMaterial {
            targets: targets.clone(),
            material: Some(paint)
        }]
    );
    h.frame(vec![]);
    let at = h.centre("slot-face");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    let item = h.rect(&format!("slot-face-{}", paint.raw())).center();
    assert_eq!(
        h.click(item),
        vec![EditRequest::AssignMaterial {
            targets,
            material: Some(paint)
        }],
        "picking the material the active face already has still paints the others"
    );
    let node = h.scene.node(h.node).unwrap();
    assert_eq!(node.material_of_face(1), Some(paint));
    assert_eq!(node.material_of_face(2), Some(paint));
}

#[test]
fn a_dragged_number_previews_live_and_is_recorded_once_on_release() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, "M", true);
    let from = h.centre("material-metallic");
    let requests = drag(&mut h, from, 60.0);

    let previews = requests
        .iter()
        .filter(|r| matches!(r, EditRequest::PreviewMaterial { .. }))
        .count();
    assert!(
        previews >= 2,
        "the drag is shown live ({previews} previews)"
    );
    let recorded = sets(&requests);
    assert_eq!(recorded.len(), 1, "one undo step: {requests:?}");
    let EditRequest::SetMaterial { id: sent, material } = recorded[0] else {
        unreachable!()
    };
    assert_eq!(*sent, id);
    assert!(material.metallic > 0.0 && material.metallic <= 1.0);
    assert!(h.panel.material_draft.is_none(), "nothing left pending");
    assert_eq!(
        stored(&h, id).metallic,
        material.metallic,
        "scene updated on release"
    );
    assert_eq!(
        h.scene.material(id).unwrap().name,
        "M",
        "other fields untouched"
    );
}

#[test]
fn releasing_without_a_change_records_nothing() {
    let mut h = Harness::cube(vec![]);
    add_material(&mut h, "M", true);
    let at = h.centre("material-roughness");
    let requests = drag(&mut h, at, 0.0);
    assert!(sets(&requests).is_empty(), "{requests:?}");
}

#[test]
fn the_checker_box_toggles_at_once_and_enables_the_uv_scale() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, "M", true);
    let at = h.centre("material-checker");
    let requests = h.click(at);
    let [EditRequest::SetMaterial { material, .. }] = &requests[..] else {
        panic!("expected one SetMaterial, got {requests:?}");
    };
    assert!(material.checker);
    assert!(stored(&h, id).checker);

    // The scale is now editable: dragging it changes `uv_scale` within its range.
    let from = h.centre("material-uv-scale");
    let requests = drag(&mut h, from, 80.0);
    assert_eq!(sets(&requests).len(), 1, "{requests:?}");
    let scale = stored(&h, id).uv_scale;
    assert!(scale > 1.0 && scale <= 1000.0, "{scale}");
}

#[test]
fn delete_removes_the_material_at_once() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, "M", true);
    let at = h.centre("material-delete");
    assert_eq!(h.click(at), vec![EditRequest::RemoveMaterial(id)]);
    assert!(h.scene.material(id).is_none());
    assert_eq!(h.scene.node(h.node).unwrap().material, None);
    h.frame(vec![]);
    assert!(!has(&h, "material-name"), "the editor is gone with it");
}

#[test]
fn the_edit_in_progress_is_recorded_when_another_material_is_shown() {
    let mut h = Harness::cube(vec![]);
    let a = add_material(&mut h, "A", true);
    let b = add_material(&mut h, "B", false);
    let from = h.centre("material-metallic");
    // Press and drag but do not release yet: a draft is pending.
    h.frame(vec![Event::PointerMoved(from)]);
    h.frame(vec![press(from, true)]);
    h.frame(vec![Event::PointerMoved(from + Vec2::new(40.0, 0.0))]);
    assert!(h.panel.material_draft.is_some());
    // The selection moves to another object, so the panel stops showing material `a`.
    h.scene.node(h.node).map(|_| ()).expect("node still there");
    let other = {
        let id = h.scene.allocate_id();
        let add = AddNode::new(id, "Other", NodeKind::Mesh(PrimitiveKind::Cube));
        h.history.execute(&mut h.scene, add).unwrap();
        id
    };
    h.history
        .execute(
            &mut h.scene,
            AssignMaterial::new(MaterialTarget::object(other), Some(b)),
        )
        .unwrap();
    h.node = other;
    let requests = h.frame(vec![]);
    assert_eq!(sets(&requests).len(), 1, "flushed: {requests:?}");
    assert!(h.panel.material_draft.is_none());
    assert!(
        stored(&h, a).metallic > 0.0,
        "the flushed edit reached the scene"
    );
}

#[test]
fn a_draft_for_a_deleted_material_is_dropped_quietly() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, "M", true);
    let from = h.centre("material-metallic");
    h.frame(vec![Event::PointerMoved(from)]);
    h.frame(vec![press(from, true)]);
    h.frame(vec![Event::PointerMoved(from + Vec2::new(40.0, 0.0))]);
    assert!(h.panel.material_draft.is_some());
    // Undo removes the material under the user's hands.
    h.history.undo(&mut h.scene).unwrap();
    h.history.undo(&mut h.scene).unwrap();
    assert!(h.scene.material(id).is_none());
    let requests = h.frame(vec![press(from, false)]);
    assert!(sets(&requests).is_empty(), "{requests:?}");
    assert!(h.panel.material_draft.is_none());
}

#[test]
fn the_presets_menu_is_next_to_the_new_button_with_or_without_a_material() {
    let mut h = Harness::cube(vec![]);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(has(&h, "material-presets") && has(&h, "material-new"));
    add_material(&mut h, "Alpha", true);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(has(&h, "material-presets"));
    assert!(h.rect("material-presets").width() > 20.0);
}

#[test]
fn the_pbr_fields_show_up_and_the_coat_roughness_only_with_a_coat() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, "Peinture", true);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(has(&h, "material-specular") && has(&h, "material-clearcoat"));
    assert!(
        !has(&h, "material-coat-roughness"),
        "no coat, no coat roughness"
    );

    let mut coated = stored(&h, id);
    coated.clearcoat = 0.8;
    h.history
        .execute(&mut h.scene, SetMaterial::new(id, coated))
        .unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(has(&h, "material-coat-roughness"));
}

#[test]
fn dragging_the_specular_field_is_one_undoable_edit() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, "Plastique", true);
    let at = h.centre("material-specular");
    let requests = drag(&mut h, at, 12.0);
    let sets = sets(&requests);
    assert_eq!(sets.len(), 1, "{requests:?}");
    let EditRequest::SetMaterial { material, .. } = sets[0] else {
        unreachable!()
    };
    assert!(material.specular > 0.5, "{}", material.specular);
    assert_eq!(material.metallic, stored(&h, id).metallic);
}

#[test]
fn the_hull_block_is_folded_for_a_plain_material() {
    let mut h = Harness::cube(vec![]);
    add_material(&mut h, "Coque", true);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(!has(&h, "material-hull-plates"), "folded by default");
}

#[test]
fn the_hull_block_is_open_when_a_layer_is_on_and_shows_its_layout_fields() {
    let mut h = Harness::cube(vec![]);
    let mut material = Material::new("Coque");
    material.hull.plates = 0.8;
    let id = h.scene.allocate_material_id();
    let add = AddMaterial::new(id, material).assigned_to(MaterialTarget::object(h.node));
    h.history.execute(&mut h.scene, add).unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    for field in [
        "plates",
        "variation",
        "wear",
        "dirt",
        "plate-size",
        "line-width",
        "seed",
    ] {
        assert!(has(&h, &format!("material-hull-{field}")), "{field}");
    }
}

#[test]
fn dragging_the_wear_field_is_one_undoable_edit_that_leaves_the_rest_alone() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, "Coque", true);
    let mut start = stored(&h, id);
    start.hull.plates = 0.5;
    h.history
        .execute(&mut h.scene, SetMaterial::new(id, start))
        .unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    let at = h.centre("material-hull-wear");
    let requests = drag(&mut h, at, 15.0);
    let sets = sets(&requests);
    assert_eq!(sets.len(), 1, "{requests:?}");
    let EditRequest::SetMaterial { material, .. } = sets[0] else {
        unreachable!()
    };
    assert!(material.hull.wear > 0.0, "{}", material.hull.wear);
    assert_eq!(material.hull.plates, 0.5);
    assert_eq!(material.metallic, stored(&h, id).metallic);
}

#[test]
fn the_emission_map_is_folded_for_a_plain_material() {
    let mut h = Harness::cube(vec![]);
    add_material(&mut h, "Fenêtres", true);
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(!has(&h, "material-emap-pattern"), "folded by default");
}

#[test]
fn the_emission_map_is_open_with_a_pattern_and_shows_the_fields_that_apply() {
    let mut h = Harness::cube(vec![]);
    let mut material = Material::new("Fenêtres");
    material.emission_map.pattern = space3d_core::EmissionPattern::Windows;
    let id = h.scene.allocate_material_id();
    let add = AddMaterial::new(id, material).assigned_to(MaterialTarget::object(h.node));
    h.history.execute(&mut h.scene, add).unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    for field in [
        "pattern",
        "cell-size",
        "aspect",
        "fill",
        "lit",
        "variation",
        "seed",
    ] {
        assert!(has(&h, &format!("material-emap-{field}")), "{field}");
    }
    // Strips have no window shape.
    let mut strips = stored(&h, id);
    strips.emission_map.pattern = space3d_core::EmissionPattern::Bands;
    h.history
        .execute(&mut h.scene, SetMaterial::new(id, strips))
        .unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(has(&h, "material-emap-cell-size"));
    assert!(!has(&h, "material-emap-aspect"));
}

#[test]
fn dragging_the_lit_field_is_one_undoable_edit_that_leaves_the_rest_alone() {
    let mut h = Harness::cube(vec![]);
    let id = add_material(&mut h, "Fenêtres", true);
    let mut start = stored(&h, id);
    start.emission_map.pattern = space3d_core::EmissionPattern::Windows;
    start.emission_map.lit = 0.5;
    h.history
        .execute(&mut h.scene, SetMaterial::new(id, start))
        .unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    let at = h.centre("material-emap-lit");
    let requests = drag(&mut h, at, 15.0);
    let sets = sets(&requests);
    assert_eq!(sets.len(), 1, "{requests:?}");
    let EditRequest::SetMaterial { material, .. } = sets[0] else {
        unreachable!()
    };
    assert!(
        material.emission_map.lit > 0.5,
        "{}",
        material.emission_map.lit
    );
    assert_eq!(
        material.emission_map.pattern,
        space3d_core::EmissionPattern::Windows
    );
    assert_eq!(material.metallic, stored(&h, id).metallic);
}

#[test]
fn faces_that_differ_make_the_slot_mixed() {
    let mut h = Harness::cube(vec![]);
    let (red, blue) = (
        add_material(&mut h, "Red", false),
        add_material(&mut h, "Blue", false),
    );
    let faces: Vec<_> = (0..3).map(|f| MaterialTarget::face(h.node, f)).collect();
    let choice = |h: &Harness, t: &[MaterialTarget]| slot_choice(&h.scene, t);
    let paint = |h: &mut Harness, face: usize, material| {
        let paint = AssignMaterial::many(vec![faces[face]], material);
        h.history.execute(&mut h.scene, paint).unwrap();
    };
    assert_eq!(choice(&h, &faces), SlotChoice::Same(None));
    assert_eq!(choice(&h, &[]), SlotChoice::Same(None));

    paint(&mut h, 0, Some(red));
    assert_eq!(choice(&h, &faces[..1]), SlotChoice::Same(Some(red)));
    assert_eq!(
        choice(&h, &faces),
        SlotChoice::Mixed,
        "one painted face and two inheriting ones"
    );
    assert_eq!(
        choice(&h, &[faces[2], faces[0]]),
        SlotChoice::Mixed,
        "the order does not matter"
    );
    paint(&mut h, 1, Some(red));
    paint(&mut h, 2, Some(red));
    assert_eq!(choice(&h, &faces), SlotChoice::Same(Some(red)));
    paint(&mut h, 2, Some(blue));
    assert_eq!(choice(&h, &faces), SlotChoice::Mixed);
}

#[test]
fn a_mixed_selection_reads_mixed_in_both_languages_and_a_pick_paints_every_face() {
    let mut h = Harness::cube(vec![]);
    let (red, blue) = (
        add_material(&mut h, "Red", false),
        add_material(&mut h, "Blue", false),
    );
    let targets: Vec<_> = [1, 2]
        .into_iter()
        .map(|f| MaterialTarget::face(h.node, f))
        .collect();
    let paint = AssignMaterial::many(vec![targets[0]], Some(red));
    h.history.execute(&mut h.scene, paint).unwrap();
    h.faces = vec![1, 2];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        assert!(
            strings::material(MatText::Mixed).contains('('),
            "{language:?}"
        );
    }
    assert_ne!(
        strings::material(MatText::Mixed),
        strings::material(MatText::Inherit)
    );
    // Picking the material the active face already has (red is on face 1, the active one is 2:
    // blue here) still paints both faces.
    h.frame(vec![]);
    let at = h.centre("slot-face");
    h.click(at);
    h.frame(vec![]);
    h.frame(vec![]);
    let item = h.rect(&format!("slot-face-{}", blue.raw())).center();
    assert_eq!(
        h.click(item),
        vec![EditRequest::AssignMaterial {
            targets,
            material: Some(blue)
        }]
    );
}

#[test]
fn every_preset_has_a_square_thumbnail_that_decodes_and_no_two_are_alike() {
    use crate::properties::preset_thumbs::THUMBNAILS;
    for preset in space3d_core::PRESETS {
        let bytes = THUMBNAILS
            .iter()
            .find(|(id, _)| *id == preset.id)
            .unwrap_or_else(|| panic!("no thumbnail for {}", preset.id))
            .1;
        let image = space3d_core::SceneImage::from_png(preset.id, bytes).unwrap();
        assert_eq!(image.width(), image.height(), "{}", preset.id);
        assert!(image.width() >= 64, "{}", preset.id);
        assert!(bytes.len() < 40_000, "{}", preset.id);
    }
    assert_eq!(THUMBNAILS.len(), space3d_core::PRESETS.len());
    for (i, (a, bytes_a)) in THUMBNAILS.iter().enumerate() {
        for (b, bytes_b) in &THUMBNAILS[i + 1..] {
            assert_ne!(bytes_a, bytes_b, "{a} and {b} are the same picture");
        }
    }
}

/// Draws the grid of `category` for a frame, with `events`; returns what was picked.
fn grid_frame(
    ctx: &egui::Context,
    panel: &mut PropertiesPanel,
    category: space3d_core::PresetCategory,
    events: Vec<Event>,
) -> Option<&'static str> {
    let mut picked = None;
    let input = egui::RawInput {
        events,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(600.0, 600.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        picked = panel.preset_grid(ui, category).map(|p| p.id);
    });
    output.textures_delta.clear();
    picked
}

#[test]
fn the_preset_grid_shows_every_thumbnail_and_a_click_picks_that_preset() {
    use space3d_core::{PresetCategory, presets_in};
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let mut panel = PropertiesPanel::default();
    for category in PresetCategory::ALL {
        grid_frame(&ctx, &mut panel, category, vec![]);
        grid_frame(&ctx, &mut panel, category, vec![]);
        for preset in presets_in(category) {
            let name = format!("preset-{}", preset.id);
            assert!(
                panel.marks.iter().any(|(n, _)| *n == name),
                "{name} is not on screen"
            );
        }
    }
    assert_eq!(panel.preset_thumbs.len(), space3d_core::PRESETS.len());

    // A click on the third Metal preset picks it (not the first, not the last).
    let target = presets_in(PresetCategory::Metal).nth(2).unwrap().id;
    panel.marks.clear();
    grid_frame(&ctx, &mut panel, PresetCategory::Metal, vec![]);
    let at = panel
        .marks
        .iter()
        .find(|(n, _)| *n == format!("preset-{target}"))
        .unwrap()
        .1
        .center();
    grid_frame(
        &ctx,
        &mut panel,
        PresetCategory::Metal,
        vec![Event::PointerMoved(at)],
    );
    let down = grid_frame(
        &ctx,
        &mut panel,
        PresetCategory::Metal,
        vec![press(at, true)],
    );
    let up = grid_frame(
        &ctx,
        &mut panel,
        PresetCategory::Metal,
        vec![press(at, false)],
    );
    assert_eq!(down.or(up), Some(target));
}
