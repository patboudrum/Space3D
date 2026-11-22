//! Scene templates in the shell: one click, one undo step, in both modes.

use space3d_core::{AddNode, NodeKind, PrimitiveKind, TEMPLATES, TemplateScene};

use super::*;
use crate::settings::UiMode;

fn shell() -> Shell {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

fn ships(shell: &Shell) -> usize {
    let scene = shell.scene();
    scene
        .walk()
        .into_iter()
        .filter(|&(id, _)| {
            scene
                .node(id)
                .and_then(|n| n.generator.as_ref())
                .is_some_and(|recipe| recipe.generator == "ship")
        })
        .count()
}

fn cities(shell: &Shell) -> usize {
    let scene = shell.scene();
    scene
        .walk()
        .into_iter()
        .filter(|&(id, _)| {
            scene
                .node(id)
                .and_then(|n| n.generator.as_ref())
                .is_some_and(|recipe| recipe.generator == "city")
        })
        .count()
}

/// Nodes made by the generator `name`.
fn made_by(shell: &Shell, name: &str) -> usize {
    let scene = shell.scene();
    scene
        .walk()
        .into_iter()
        .filter(|&(id, _)| {
            scene
                .node(id)
                .and_then(|n| n.generator.as_ref())
                .is_some_and(|recipe| recipe.generator == name)
        })
        .count()
}

/// Ids of the templates that build a station or a wreck.
fn station_templates() -> Vec<&'static str> {
    TEMPLATES
        .iter()
        .filter(|t| matches!(t.scene, TemplateScene::Station(_)))
        .map(|t| t.id)
        .collect()
}

/// Ids of the templates that build a city.
fn city_templates() -> Vec<&'static str> {
    TEMPLATES
        .iter()
        .filter(|t| matches!(t.scene, TemplateScene::City(_)))
        .map(|t| t.id)
        .collect()
}

fn cube_only(shell: &Shell) -> bool {
    let scene = shell.scene();
    scene.len() == 1
        && scene
            .walk()
            .into_iter()
            .all(|(id, _)| scene.node(id).unwrap().kind == NodeKind::Mesh(PrimitiveKind::Cube))
}

#[test]
fn every_template_has_a_thumbnail_that_decodes() {
    for template in TEMPLATES {
        let bytes = super::templates::THUMBNAILS
            .iter()
            .find(|(id, _)| *id == template.id)
            .unwrap_or_else(|| panic!("no thumbnail for {}", template.id))
            .1;
        let image = space3d_core::SceneImage::from_png(template.id, bytes).unwrap();
        // 16:9, big enough to be seen and small enough to ship.
        assert_eq!(image.width() * 9, image.height() * 16, "{}", template.id);
        assert!(image.width() >= 160, "{}", template.id);
        assert!(bytes.len() < 150_000, "{}", template.id);
    }
    assert_eq!(super::templates::THUMBNAILS.len(), TEMPLATES.len());
}

#[test]
fn every_template_has_a_name_and_a_hint_in_both_languages() {
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        for template in TEMPLATES {
            for key in [
                format!("template-{}", template.id),
                format!("template-{}-hint", template.id),
            ] {
                assert_ne!(space3d_i18n::t(&key), key, "{language:?} {key}");
            }
        }
    }
    space3d_i18n::set_language(space3d_i18n::Language::Fr);
}

#[test]
fn a_template_builds_a_scene_in_one_undo_step() {
    let mut shell = shell();
    assert!(cube_only(&shell));
    assert!(shell.apply_template("patrol"));
    assert_eq!(ships(&shell), 1);
    assert!(shell.selection().is_some());
    assert!(shell.camera_pose.is_some());
    draw_gallery(&mut shell);
    shell.undo();
    assert!(cube_only(&shell));
    shell.redo();
    assert_eq!(ships(&shell), 1);
}

#[test]
fn a_second_template_replaces_the_first() {
    let mut shell = shell();
    shell.apply_template("patrol");
    shell.apply_template("hunter");
    assert_eq!(ships(&shell), 1);
    shell.undo();
    assert_eq!(ships(&shell), 1);
    shell.undo();
    assert!(cube_only(&shell));
}

#[test]
fn two_templates_do_not_build_the_same_scene() {
    let (mut a, mut b) = (shell(), shell());
    a.apply_template("patrol");
    b.apply_template("freighter");
    assert_ne!(
        space3d_core::scene_to_json(&a.scene).unwrap(),
        space3d_core::scene_to_json(&b.scene).unwrap()
    );
}

/// The recipe (generator, seed, parameters) of the ship in the scene.
fn ship_recipe(shell: &Shell) -> serde_json::Value {
    let scene = shell.scene();
    scene
        .walk()
        .into_iter()
        .find_map(|(id, _)| serde_json::to_value(scene.node(id)?.generator.as_ref()?).ok())
        .expect("a ship")
}

#[test]
fn a_template_builds_the_ship_of_its_own_choice_and_variation() {
    // The reference is made the way a user would: the two picks, then "New variation" as many
    // times as the template says. The shell starts from other picks, which must not leak in.
    for template in TEMPLATES {
        let TemplateScene::Ship(choice) = template.scene else {
            continue;
        };
        let mut reference = shell();
        reference.easy_pick_ship(choice.ship);
        reference.easy_pick_ambience(choice.ambience);
        for _ in 0..choice.variation {
            reference.easy_vary();
        }
        let mut built = shell();
        built.easy_pick_ship(space3d_core::EasyShip::Alien);
        built.easy_vary();
        built.apply_template(template.id);
        assert_eq!(
            ship_recipe(&built),
            ship_recipe(&reference),
            "{}",
            template.id
        );
    }
}

#[test]
fn a_city_template_builds_a_city_and_a_ship_in_one_undo_step() {
    let ids = city_templates();
    assert!(ids.len() >= 4, "{ids:?}");
    for id in ids {
        let mut shell = shell();
        assert!(shell.apply_template(id), "{id}");
        assert_eq!((cities(&shell), ships(&shell)), (1, 1), "{id}");
        // The city is what is selected, and the camera stands among its towers.
        let selected = shell.selection().expect("a selection");
        let node = shell.scene().node(selected).unwrap();
        assert_eq!(node.generator.as_ref().unwrap().generator, "city", "{id}");
        assert!(shell.camera_pose.is_some(), "{id}");
        draw_gallery(&mut shell);
        shell.undo();
        assert!(cube_only(&shell), "{id}");
        shell.redo();
        assert_eq!(cities(&shell), 1, "{id}");
    }
}

#[test]
fn a_station_template_builds_a_structure_and_a_ship_in_one_undo_step() {
    let ids = station_templates();
    assert!(ids.len() >= 4, "{ids:?}");
    for id in ids {
        let mut shell = shell();
        assert!(shell.apply_template(id), "{id}");
        let main = made_by(&shell, "station") + made_by(&shell, "debris");
        assert_eq!((main, ships(&shell)), (1, 1), "{id}");
        // The structure is what is selected, and the camera is placed by the template.
        let selected = shell.selection().expect("a selection");
        let node = shell.scene().node(selected).unwrap();
        let generator = &node.generator.as_ref().unwrap().generator;
        assert!(["station", "debris"].contains(&generator.as_str()), "{id}");
        assert!(shell.camera_pose.is_some(), "{id}");
        draw_gallery(&mut shell);
        shell.undo();
        assert!(cube_only(&shell), "{id}");
        shell.redo();
        assert_eq!(
            made_by(&shell, "station") + made_by(&shell, "debris"),
            1,
            "{id}"
        );
    }
}

#[test]
fn station_templates_replace_ship_and_city_scenes_and_vary() {
    let mut shell = shell();
    shell.apply_template("megalopolis");
    shell.apply_template("orbital-wheel");
    assert_eq!((cities(&shell), made_by(&shell, "station")), (0, 1));
    shell.apply_template("derelict");
    assert_eq!(
        (made_by(&shell, "station"), made_by(&shell, "debris")),
        (0, 1)
    );
    assert_eq!(ships(&shell), 1);
    // A new variation replaces the wreck by another one, not by a ship scene.
    let seed = |shell: &Shell| {
        let scene = shell.scene();
        scene
            .walk()
            .into_iter()
            .find_map(|(id, _)| {
                let recipe = scene.node(id)?.generator.as_ref()?;
                (recipe.generator == "debris").then_some(recipe.seed)
            })
            .expect("a wreck")
    };
    let first = seed(&shell);
    shell.easy_vary();
    assert_ne!(seed(&shell), first);
    assert_eq!(made_by(&shell, "debris"), 1);
    // Picking a ship goes back to the assistant's own scenes.
    shell.easy_pick_ship(space3d_core::EasyShip::Cargo);
    assert_eq!((made_by(&shell, "debris"), ships(&shell)), (0, 1));
    shell.apply_template("hunter");
    shell.apply_template("nebula-hub");
    assert_eq!((made_by(&shell, "station"), ships(&shell)), (1, 1));
}

#[test]
fn city_and_ship_templates_replace_each_other() {
    let mut shell = shell();
    shell.apply_template("patrol");
    shell.apply_template("megalopolis");
    assert_eq!((cities(&shell), ships(&shell)), (1, 1));
    shell.apply_template("neon-night");
    assert_eq!((cities(&shell), ships(&shell)), (1, 1));
    shell.apply_template("hunter");
    assert_eq!((cities(&shell), ships(&shell)), (0, 1));
    shell.undo();
    assert_eq!(cities(&shell), 1);
}

#[test]
fn a_new_variation_of_a_city_template_is_another_city_and_picks_leave_the_city() {
    let city_seed = |shell: &Shell| {
        let scene = shell.scene();
        scene
            .walk()
            .into_iter()
            .find_map(|(id, _)| {
                let recipe = scene.node(id)?.generator.as_ref()?;
                (recipe.generator == "city").then_some(recipe.seed)
            })
            .expect("a city")
    };
    let mut shell = shell();
    shell.apply_template("outpost");
    let first = city_seed(&shell);
    shell.easy_vary();
    assert_ne!(city_seed(&shell), first);
    assert_eq!(cities(&shell), 1, "the variation replaces the city");
    // Picking a ship goes back to the assistant's own scenes.
    shell.easy_pick_ship(space3d_core::EasyShip::Cargo);
    assert_eq!((cities(&shell), ships(&shell)), (0, 1));
}

#[test]
fn the_thumbnails_of_two_templates_are_not_the_same_picture() {
    let thumbnails = super::templates::THUMBNAILS;
    for (i, (a, bytes_a)) in thumbnails.iter().enumerate() {
        for (b, bytes_b) in &thumbnails[i + 1..] {
            assert_ne!(bytes_a, bytes_b, "{a} and {b} share a thumbnail");
        }
    }
}

#[test]
fn an_unknown_template_changes_nothing() {
    let mut shell = shell();
    assert!(!shell.apply_template("nope"));
    assert!(cube_only(&shell));
}

#[test]
fn the_objects_of_the_user_stay_and_the_3d_view_comes_back() {
    let mut shell = shell();
    shell.set_ui_mode(UiMode::Advanced);
    shell.set_active(Workspace::Composite);
    // The user adds an object: the starter cube is no longer alone, so nothing is replaced.
    let id = shell.scene.allocate_id();
    let kind = NodeKind::Mesh(PrimitiveKind::Sphere);
    shell
        .history
        .execute(&mut shell.scene, AddNode::new(id, "Mine", kind))
        .unwrap();
    shell.apply_template("yacht");
    assert_eq!(shell.layouts.active, Workspace::Scene);
    assert!(shell.scene().node(id).is_some());
    assert!(shell.scene().walk().into_iter().any(|(i, _)| {
        shell
            .scene()
            .node(i)
            .is_some_and(|n| n.kind == NodeKind::Mesh(PrimitiveKind::Cube))
    }));
    assert_eq!(ships(&shell), 1);
    draw_gallery(&mut shell);
}

/// Draws the shell with the gallery window open and the assistant on screen.
fn draw_gallery(shell: &mut Shell) {
    shell.templates.open = true;
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    for mode in [UiMode::Easy, UiMode::Advanced] {
        shell.set_ui_mode(mode);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.show(ui));
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty(), "nothing drawn");
    }
    assert!(
        !shell.templates.textures.is_empty(),
        "no thumbnail uploaded"
    );
    shell.templates.open = false;
}
