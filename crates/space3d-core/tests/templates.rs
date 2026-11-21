//! Scene templates (P9.2): a fixed catalogue of ready-made scenes, the same everywhere.

use std::collections::HashSet;

use space3d_core::{
    EasyNames, History, Scene, TEMPLATES, compose_easy, scene_to_json, template_by_id,
};

fn names() -> EasyNames {
    EasyNames {
        group: "Easy".into(),
        ship: "Ship".into(),
        planet: "Planet".into(),
        star: "Star".into(),
        light: "Sun".into(),
        surfaces: Vec::new(),
    }
}

/// The project built from template number `index`, as JSON.
fn built(index: usize) -> String {
    let (mut scene, mut history) = (Scene::new(), History::default());
    let easy = compose_easy(&mut scene, TEMPLATES[index].choice, &names(), &[]).unwrap();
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
