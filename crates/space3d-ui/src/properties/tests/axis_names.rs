//! The X / Y / Z numbers of an offset row are told apart by name for a screen reader.

use super::*;
use egui::accesskit::Role;

/// Names of the spin buttons of one frame, in drawing order, once the tree is completed.
fn spin_names(h: &mut Harness) -> Vec<String> {
    h.egui.enable_accesskit();
    h.frame(vec![]);
    let mut requests = Vec::new();
    let (panel, scene) = (&mut h.panel, &h.scene);
    let node = Some(h.node);
    let mut output = h.egui.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(320.0, 900.0))),
            ..Default::default()
        },
        |ui| panel.show(ui, scene, (node, &[]), &mut requests),
    );
    output.textures_delta.clear();
    let mut update = output.platform_output.accesskit_update.expect("a tree");
    crate::name_controls(&mut update, "Space3D");
    update
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == Role::SpinButton)
        .map(|(_, n)| n.label().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn each_number_of_an_offset_row_names_its_axis() {
    for (language, relative, constant) in [
        (Language::En, "Relative", "Constant"),
        (Language::Fr, "Relatif", "Constant"),
    ] {
        let mut h = Harness::cube(vec![array(2)]);
        space3d_i18n::set_language(language);
        let names = spin_names(&mut h);
        let word = |row: &str, axis: &str| match language {
            Language::En => format!("{row}, {axis} axis"),
            _ => format!("{row}, axe {axis}"),
        };
        for row in [relative, constant] {
            for axis in ["X", "Y", "Z"] {
                let wanted = word(row, axis);
                assert_eq!(
                    names.iter().filter(|n| **n == wanted).count(),
                    1,
                    "{language:?}: `{wanted}` once in {names:?}"
                );
            }
        }
    }
    space3d_i18n::set_language(Language::Fr);
}

#[test]
fn the_mirror_normal_row_names_its_axes_too() {
    let mut h = Harness::cube(vec![Modifier::new(ModifierKind::Mirror(MirrorParams {
        normal: Some(space3d_core::Axis::X.unit()),
        ..MirrorParams::default()
    }))]);
    let names = spin_names(&mut h);
    assert!(
        names.iter().any(|n| n.ends_with("Z axis")),
        "no Z axis name in {names:?}"
    );
    assert!(names.iter().all(|n| !n.is_empty()), "{names:?}");
}
