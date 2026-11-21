//! Easy mode through the shell: three clicks make a scene, undo takes it back, nothing of the
//! user's is lost.

use space3d_core::{EasyAmbience, EasyShip, NodeId, NodeKind, PrimitiveKind};

use super::*;
use crate::RenderCommand;
use crate::settings::UiMode;

fn shell() -> Shell {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_ui_mode(UiMode::Easy);
    shell
}

fn names(shell: &Shell) -> Vec<String> {
    let scene = shell.scene();
    scene
        .walk()
        .into_iter()
        .map(|(id, _)| scene.node(id).unwrap().name.clone())
        .collect()
}

fn draw(shell: &mut Shell) {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.show(ui));
    output.textures_delta.clear();
    assert!(!output.shapes.is_empty(), "nothing drawn");
}

#[test]
fn the_default_mode_is_advanced_and_easy_draws_its_assistant() {
    let mut shell = shell();
    assert!(shell.is_easy());
    draw(&mut shell);
    shell.set_ui_mode(UiMode::Advanced);
    assert!(!shell.is_easy());
    draw(&mut shell);
    assert_eq!(Settings::default().ui_mode, UiMode::Advanced);
}

#[test]
fn three_clicks_make_a_scene_and_start_the_render() {
    let mut shell = shell();
    let start = names(&shell);
    assert_eq!(start, ["Cube"]);

    shell.easy_pick_ship(EasyShip::Cargo); // click 1
    shell.easy_pick_ambience(EasyAmbience::Nebula); // click 2
    shell.easy_render(); // click 3

    let names = names(&shell);
    assert!(
        !names.contains(&"Cube".to_owned()),
        "the starting cube is replaced: {names:?}"
    );
    for wanted in ["Easy scene", "Star", "Sun"] {
        assert!(names.contains(&wanted.to_owned()), "{wanted} in {names:?}");
    }
    assert!(
        !names.contains(&"Planet".to_owned()),
        "a nebula has no planet"
    );
    assert!(shell.selection().is_some_and(|id| {
        shell
            .scene()
            .node(id)
            .is_some_and(|n| n.generator.is_some())
    }));
    assert_eq!(shell.take_render_command(), Some(RenderCommand::Start));
    assert!(shell.edit_error.is_none());
    draw(&mut shell);
}

#[test]
fn every_pick_is_one_undo_step_and_the_first_one_gives_the_cube_back() {
    let mut shell = shell();
    shell.easy_pick_ship(EasyShip::Military);
    shell.easy_pick_ambience(EasyAmbience::GasGiant);
    assert!(names(&shell).contains(&"Planet".to_owned()));

    shell.undo(); // back to the blue planet
    assert_eq!(
        names(&shell).iter().filter(|n| *n == "Easy scene").count(),
        1
    );
    shell.undo(); // back to the start
    assert_eq!(names(&shell), ["Cube"]);
    shell.redo();
    assert!(names(&shell).contains(&"Easy scene".to_owned()));
}

#[test]
fn a_new_pick_replaces_the_previous_easy_scene_only() {
    let mut shell = shell();
    shell.apply(EditRequest::Add {
        kind: NodeKind::Mesh(PrimitiveKind::Sphere),
        parent: None,
    });
    let mine: NodeId = shell.selection().unwrap();
    shell.easy_pick_ship(EasyShip::Sleek);
    shell.easy_pick_ship(EasyShip::Alien);
    shell.easy_vary();

    let roots: Vec<_> = shell.scene().children(None).to_vec();
    assert_eq!(
        roots.len(),
        3,
        "the cube, the sphere and one Easy scene: {:?}",
        names(&shell)
    );
    assert!(roots.contains(&mine));
    let groups = names(&shell).iter().filter(|n| *n == "Easy scene").count();
    assert_eq!(groups, 1);
}

#[test]
fn a_variation_is_another_ship_and_the_camera_is_handed_to_the_view() {
    let mut shell = shell();
    shell.easy_pick_ship(EasyShip::Military);
    let seed = |shell: &Shell| {
        let id = shell.selection().unwrap();
        shell
            .scene()
            .node(id)
            .unwrap()
            .generator
            .as_ref()
            .unwrap()
            .seed
    };
    let first = seed(&shell);
    assert!(shell.camera_pose.is_some(), "the camera frames the ship");
    shell.camera_pose = None;
    shell.easy_vary();
    assert_ne!(seed(&shell), first);
    assert!(shell.camera_pose.is_some());
}

#[test]
fn leaving_easy_mode_keeps_the_scene_editable() {
    let mut shell = shell();
    shell.easy_pick_ship(EasyShip::Military);
    let selected = shell.selection();
    shell.set_ui_mode(UiMode::Advanced);
    draw(&mut shell);
    assert_eq!(shell.selection(), selected);
    assert!(shell.scene().walk().len() > 4);
}

#[test]
fn every_text_of_the_assistant_exists_in_both_languages() {
    for language in [space3d_i18n::Language::En, space3d_i18n::Language::Fr] {
        space3d_i18n::set_language(language);
        let texts = EasyShip::ALL
            .map(strings::easy_ship)
            .into_iter()
            .chain(EasyAmbience::ALL.map(strings::easy_ambience));
        for text in texts {
            assert!(!text.starts_with("easy-"), "missing text: {text}");
        }
        let names = strings::easy_names();
        for text in [&names.group, &names.planet, &names.star] {
            assert!(!text.starts_with("easy-"), "missing text: {text}");
        }
        assert!(!strings::command_label("scene.easy").starts_with("cmd-"));
    }
    space3d_i18n::set_language(space3d_i18n::Language::En);
}

#[test]
fn a_new_pick_brings_the_3d_view_back_so_the_camera_can_move() {
    let mut shell = shell();
    shell.easy_pick_ship(EasyShip::Military);
    shell.easy_render();
    assert_eq!(shell.easy.tab, easy::EasyTab::Image);
    shell.easy_pick_ambience(EasyAmbience::IceWorld);
    assert_eq!(shell.easy.tab, easy::EasyTab::View3d);
}
