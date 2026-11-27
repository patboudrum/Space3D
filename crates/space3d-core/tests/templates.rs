//! Scene templates (P9.2): a fixed catalogue of ready-made scenes, the same everywhere.

use std::collections::HashSet;

use space3d_core::{
    EasyNames, History, Scene, TEMPLATES, TemplateScene, compose_city, compose_desert,
    compose_easy, compose_station, scene_to_json, template_by_id,
};

fn names() -> EasyNames {
    EasyNames {
        group: "Easy".into(),
        ship: "Ship".into(),
        city: "City".into(),
        station: "Station".into(),
        debris: "Debris".into(),
        ground: "Ground".into(),
        planet: "Planet".into(),
        star: "Star".into(),
        light: "Sun".into(),
        surfaces: Vec::new(),
    }
}

/// The project built from template number `index`, as JSON.
fn built(index: usize) -> String {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let easy = match TEMPLATES[index].scene {
        TemplateScene::Ship(choice) => compose_easy(&mut scene, choice, &names(), &[]),
        TemplateScene::City(choice) => compose_city(&mut scene, choice, &names(), &[]),
        TemplateScene::Station(choice) => compose_station(&mut scene, choice, &names(), &[]),
        TemplateScene::Desert(choice) => compose_desert(&mut scene, choice, &names(), &[]),
    }
    .unwrap();
    history.execute(&mut scene, easy.command).unwrap();
    scene_to_json(&scene).unwrap()
}

#[test]
fn ids_are_unique_lowercase_words() {
    let ids: HashSet<_> = TEMPLATES.iter().map(|t| t.id).collect();
    assert_eq!(ids.len(), TEMPLATES.len());
    for template in TEMPLATES {
        assert!(
            template
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '-'),
            "{}",
            template.id
        );
    }
}

#[test]
fn a_template_is_found_by_its_id() {
    for template in TEMPLATES {
        assert_eq!(template_by_id(template.id), Some(&template));
    }
    assert_eq!(template_by_id("nope"), None);
}

#[test]
fn no_two_templates_make_the_same_scene() {
    let scenes: HashSet<String> = (0..TEMPLATES.len()).map(built).collect();
    assert_eq!(scenes.len(), TEMPLATES.len());
}

#[test]
fn a_template_builds_the_same_scene_every_time() {
    for index in 0..TEMPLATES.len() {
        assert_eq!(built(index), built(index));
    }
}

#[test]
fn a_template_name_becomes_a_safe_file_stem() {
    use space3d_core::{MAX_TEMPLATE_STEM, template_stem};
    let stem = |name| template_stem(name);
    assert_eq!(stem("Ma scène"), Some("Ma scène".into()));
    assert_eq!(stem("  Vaisseau  d'été  "), Some("Vaisseau d'été".into()));
    // Separators and the characters Windows forbids cannot climb out of the folder.
    assert_eq!(stem("../../etc/passwd"), Some("etc-passwd".into()));
    assert_eq!(
        stem("a/b\\c:d*e?f\"g<h>i|j"),
        Some("a-b-c-d-e-f-g-h-i-j".into())
    );
    assert_eq!(stem("tab\there\nnew"), Some("tab-here-new".into()));
    // Nothing usable left.
    for name in ["", "   ", ".", "..", "---", " . "] {
        assert_eq!(stem(name), None, "{name:?}");
    }
    // Windows device names, with or without a dot or a case.
    assert_eq!(stem("con"), Some("con_".into()));
    assert_eq!(stem("Nul.txt"), Some("Nul.txt_".into()));
    assert_eq!(stem("console"), Some("console".into()));
    // Bounded in characters (not bytes), never ending on a dash.
    let long = "é".repeat(200);
    assert_eq!(stem(&long).unwrap().chars().count(), MAX_TEMPLATE_STEM);
    let cut = format!("{} suite", "a".repeat(MAX_TEMPLATE_STEM - 1));
    assert_eq!(stem(&cut), Some("a".repeat(MAX_TEMPLATE_STEM - 1)));
}
