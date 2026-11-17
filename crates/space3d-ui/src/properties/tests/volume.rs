//! The Volume section of the Properties panel, driven by simulated clicks and drags.

use space3d_core::{FogNoise, SetVolume, VolumeParams, VolumeShape};

use super::*;

/// A harness whose only node is a volume of haze.
fn volume_harness() -> Harness {
    space3d_i18n::set_language(Language::En);
    let mut scene = Scene::new();
    let mut history = History::default();
    let node = scene.allocate_id();
    let add = AddNode::new(node, "Haze", NodeKind::Group).with_volume(VolumeParams::default());
    history.execute(&mut scene, add).unwrap();
    Harness {
        egui: egui::Context::default(),
        panel: PropertiesPanel::default(),
        scene,
        history,
        node,
        faces: Vec::new(),
        selected: true,
    }
}

fn has(h: &Harness, name: &str) -> bool {
    h.panel.marks.iter().any(|(n, _)| n == name)
}

fn sets(requests: &[EditRequest]) -> Vec<VolumeParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::SetVolume(_, v) => Some(*v),
            _ => None,
        })
        .collect()
}

fn previews(requests: &[EditRequest]) -> Vec<VolumeParams> {
    requests
        .iter()
        .filter_map(|r| match r {
            EditRequest::PreviewVolume(_, v) => Some(*v),
            _ => None,
        })
        .collect()
}

fn volume_of(h: &Harness) -> VolumeParams {
    h.scene.node(h.node).unwrap().volume.unwrap()
}

#[test]
fn a_volume_shows_its_medium_in_both_languages_and_no_mesh_tools() {
    for language in Language::ALL {
        let mut h = volume_harness();
        space3d_i18n::set_language(language);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
        for name in [
            "volume-shape",
            "volume-color",
            "volume-density",
            "volume-glow",
            "volume-edge",
            "volume-noise",
        ] {
            assert!(has(&h, name), "{language:?}: {name}");
        }
        assert!(!has(&h, "world-header") && !has(&h, "add"), "no mesh tools");
        assert!(!has(&h, "light-kind"), "not a light");
    }
}

#[test]
fn dragging_the_density_is_one_step_sent_on_release() {
    let mut h = volume_harness();
    let at = h.centre("volume-density");
    let before = volume_of(&h);
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    assert!(
        frames.iter().all(|f| sets(f).is_empty()),
        "nothing recorded while the button is down"
    );
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<VolumeParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].density > before.density);
    assert_eq!(
        VolumeParams {
            density: before.density,
            ..recorded[0]
        },
        before,
        "only the dragged setting changed"
    );
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(volume_of(&h), before);
}

#[test]
fn dragging_a_setting_shows_it_live_then_records_it_on_release() {
    let mut h = volume_harness();
    let at = h.centre("volume-density");
    let before = volume_of(&h);
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    assert!(previews(&frames[0]).is_empty(), "nothing to show at rest");
    frames.push(h.frame(vec![press(at, true)]));
    for step in [20.0, 45.0, 70.0] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    let live: Vec<VolumeParams> = frames.iter().flat_map(|f| previews(f)).collect();
    assert!(!live.is_empty(), "the drag is previewed");
    assert!(live.iter().all(|v| v.density > before.density));
    let last = *live.last().unwrap();
    frames.push(h.frame(vec![press(at + Vec2::new(70.0, 0.0), false)]));
    frames.push(h.frame(vec![]));
    let recorded: Vec<VolumeParams> = frames.iter().flat_map(|f| sets(f)).collect();
    assert_eq!(recorded, [last], "the step recorded is what was shown");
}

/// A volume with a noise of the given depth, the rest default.
fn patchy(amount: f32) -> VolumeParams {
    VolumeParams {
        noise: FogNoise {
            amount,
            ..FogNoise::default()
        },
        ..VolumeParams::default()
    }
}

/// Drags the field `name` to the right by `by` points and returns every volume sent meanwhile.
fn drag_right(h: &mut Harness, name: &str, by: f32) -> Vec<VolumeParams> {
    let at = h.centre(name);
    let mut frames = vec![h.frame(vec![Event::PointerMoved(at)])];
    frames.push(h.frame(vec![press(at, true)]));
    for step in [by * 0.25, by * 0.6, by] {
        frames.push(h.frame(vec![Event::PointerMoved(at + Vec2::new(step, 0.0))]));
    }
    frames.push(h.frame(vec![press(at + Vec2::new(by, 0.0), false)]));
    frames.push(h.frame(vec![]));
    frames.iter().flat_map(|f| sets(f)).collect()
}

#[test]
fn the_noise_settings_only_show_when_the_noise_is_on() {
    let noise_only = ["noise-scale", "noise-octaves", "noise-seed"];
    let mut h = volume_harness();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert!(has(&h, "volume-noise") && has(&h, "volume-edge"));
    for name in noise_only {
        assert!(!has(&h, &format!("volume-{name}")), "{name} without noise");
    }
    h.history
        .execute(&mut h.scene, SetVolume::new(h.node, patchy(0.5)))
        .unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    for name in noise_only {
        assert!(has(&h, &format!("volume-{name}")), "{name}");
    }
}

#[test]
fn dragging_the_soft_edge_is_one_step_that_keeps_the_rest() {
    let mut h = volume_harness();
    let recorded = drag_right(&mut h, "volume-edge", 40.0);
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].edge > 0.0);
    assert_eq!(
        VolumeParams {
            edge: 0.0,
            ..recorded[0]
        },
        VolumeParams::default(),
        "only the edge changed"
    );
    h.history.undo(&mut h.scene).unwrap();
    assert_eq!(volume_of(&h), VolumeParams::default());
}

#[test]
fn dragging_the_noise_is_one_step_that_keeps_the_rest() {
    let mut h = volume_harness();
    let recorded = drag_right(&mut h, "volume-noise", 40.0);
    assert_eq!(recorded.len(), 1, "one drag, one undo step: {recorded:?}");
    assert!(recorded[0].noise.amount > 0.0);
    assert_eq!(
        VolumeParams {
            noise: FogNoise::default(),
            ..recorded[0]
        },
        VolumeParams::default(),
        "only the noise changed"
    );
    assert_eq!(volume_of(&h), recorded[0], "the step reached the scene");
}

#[test]
fn the_seed_is_edited_in_the_noise_only() {
    let mut h = volume_harness();
    h.history
        .execute(&mut h.scene, SetVolume::new(h.node, patchy(0.5)))
        .unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let recorded = drag_right(&mut h, "volume-noise-seed", 40.0);
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert_ne!(recorded[0].noise.seed, patchy(0.5).noise.seed);
    assert_eq!(
        VolumeParams {
            noise: patchy(0.5).noise,
            ..recorded[0]
        },
        patchy(0.5),
        "only the seed changed"
    );
}

#[test]
fn releasing_a_field_without_changing_it_sends_nothing() {
    let mut h = volume_harness();
    let at = h.centre("volume-glow");
    let mut all = h.frame(vec![Event::PointerMoved(at)]);
    all.extend(h.frame(vec![press(at, true)]));
    all.extend(h.frame(vec![press(at, false)]));
    all.extend(h.frame(vec![]));
    assert!(
        all.iter().all(|r| !matches!(r, EditRequest::SetVolume(..))),
        "{all:?}"
    );
}

#[test]
fn picking_another_shape_is_one_step_that_keeps_the_rest() {
    let mut h = volume_harness();
    let at = h.centre("volume-shape");
    let mut all = h.click(at);
    all.extend(h.frame(vec![]));
    // The list is open: the box entry is below the combo box.
    let entry = at + Vec2::new(0.0, 40.0);
    all.extend(h.click(entry));
    all.extend(h.frame(vec![]));
    let recorded = sets(&all);
    assert_eq!(recorded.len(), 1, "{all:?}");
    assert_eq!(
        recorded[0],
        VolumeParams {
            shape: VolumeShape::Box,
            ..VolumeParams::default()
        }
    );
    assert_eq!(volume_of(&h).shape, VolumeShape::Box);
}

#[test]
fn a_change_made_elsewhere_shows_in_the_fields() {
    let mut h = volume_harness();
    let thick = VolumeParams {
        density: 2.5,
        ..VolumeParams::default()
    };
    h.history
        .execute(&mut h.scene, SetVolume::new(h.node, thick))
        .unwrap();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    // Nothing is sent back: the panel only displays the scene.
    assert!(h.frame(vec![]).is_empty());
    assert_eq!(volume_of(&h), thick);
}

#[test]
fn every_volume_text_exists_in_both_languages() {
    use crate::strings::{VolumeText as T, volume, volume_shape_name};
    let all = [
        T::Title,
        T::Hint,
        T::Shape,
        T::Color,
        T::ColorHint,
        T::Density,
        T::DensityHint,
        T::Glow,
        T::GlowHint,
        T::Edge,
        T::EdgeHint,
        T::Noise,
        T::NoiseHint,
        T::NoiseScale,
        T::NoiseScaleHint,
        T::NoiseOctaves,
        T::NoiseOctavesHint,
        T::NoiseSeed,
        T::NoiseSeedHint,
    ];
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        for text in all {
            let shown = volume(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("volume-"),
                "{language:?} {text:?}: {shown}"
            );
        }
        for shape in VolumeShape::ALL {
            assert!(
                !volume_shape_name(shape).starts_with("volume-"),
                "{language:?} {shape:?}"
            );
        }
        assert!(!crate::strings::menu_volumes().starts_with("menu-"));
        assert_ne!(
            crate::strings::command_label("scene.set_volume"),
            crate::strings::command_label("nothing")
        );
    }
}
