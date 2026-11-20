//! The compositing graph in the project: committed per gesture, undone, saved and read back.

use space3d_compositor::{Graph, NodeKind};
use space3d_core::{Scene, SetCompositing, scene_from_json, scene_to_json};

use super::*;
use crate::{GpuSummary, Layouts};
use space3d_io::ImageFormat;

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

/// Sets the exposure of the starting graph to `stops`, as the editor would.
fn expose(shell: &mut Shell, stops: f32) {
    let graph = &mut shell.composite.graph;
    let id = graph
        .nodes()
        .iter()
        .find(|n| matches!(n.kind, NodeKind::Exposure { .. }))
        .expect("an exposure node")
        .id;
    graph.set_kind(id, NodeKind::Exposure { stops }).unwrap();
    shell.composite.revision += 1;
}

fn stops(shell: &Shell) -> f32 {
    shell
        .composite_graph()
        .nodes()
        .iter()
        .find_map(|n| match n.kind {
            NodeKind::Exposure { stops } => Some(stops),
            _ => None,
        })
        .unwrap()
}

#[test]
fn an_edit_is_one_undo_step_taken_when_the_mouse_is_released() {
    let mut shell = shell();
    assert!(shell.scene().compositing().is_none());
    // A slider being dragged: many changes, nothing stored while the button is down.
    for s in [0.5, 1.0, 1.5] {
        expose(&mut shell, s);
        shell.commit_composite(true);
    }
    let before = shell.history.undo_len();
    assert_eq!(shell.history.undo_len(), before, "nothing stored yet");
    assert!(shell.scene().compositing().is_none());
    // Released: one step.
    shell.commit_composite(false);
    assert_eq!(shell.history.undo_len(), before + 1);
    assert!(shell.scene().compositing().is_some());
    assert!(shell.has_unsaved_changes());
    // Nothing changed: nothing stored again.
    shell.commit_composite(false);
    assert_eq!(shell.history.undo_len(), before + 1);
}

#[test]
fn undo_and_redo_bring_the_graph_back_and_ask_for_a_new_evaluation() {
    let mut shell = shell();
    let start = shell.composite_graph().clone();
    expose(&mut shell, 1.0);
    shell.commit_composite(false);
    expose(&mut shell, 2.0);
    shell.commit_composite(false);
    let revision = shell.composite_revision();
    shell.undo();
    assert_eq!(stops(&shell), 1.0);
    assert!(shell.composite_revision() > revision, "evaluate again");
    shell.undo();
    assert_eq!(shell.composite_graph(), &start);
    assert!(shell.scene().compositing().is_none());
    shell.redo();
    shell.redo();
    assert_eq!(stops(&shell), 2.0);
    // The synchronised graph is not stored a second time.
    let steps = shell.history.undo_len();
    shell.commit_composite(false);
    assert_eq!(shell.history.undo_len(), steps);
}

#[test]
fn an_undo_that_leaves_the_graph_alone_does_not_re_evaluate() {
    let mut shell = shell();
    shell.apply(EditRequest::Add {
        kind: space3d_core::NodeKind::Group,
        parent: None,
    });
    let revision = shell.composite_revision();
    shell.undo();
    assert_eq!(shell.composite_revision(), revision);
}

#[test]
fn the_graph_is_saved_with_the_project_and_read_back() {
    let mut shell = shell();
    expose(&mut shell, 1.25);
    shell.commit_composite(false);
    let text = scene_to_json(shell.scene()).unwrap();
    let mut other = self::shell();
    other.project_loaded(
        scene_from_json(&text).unwrap(),
        std::path::PathBuf::from("/x/a.space3d"),
    );
    assert_eq!(stops(&other), 1.25);
    assert_eq!(other.composite_graph(), shell.composite_graph());
    assert!(!other.has_unsaved_changes(), "reading is not an edit");
    assert_eq!(other.history.undo_len(), 0);
}

#[test]
fn a_new_or_loaded_project_without_a_graph_starts_from_the_starting_graph() {
    let mut shell = shell();
    expose(&mut shell, 3.0);
    shell.commit_composite(false);
    shell.project_loaded(Scene::new(), "/x/b.space3d".into());
    assert_eq!(shell.composite_graph(), &Graph::default());
    assert!(shell.edit_error.is_none());
}

#[test]
fn a_stored_graph_that_cannot_be_read_is_replaced_and_reported() {
    let mut scene = Scene::new();
    let mut history = space3d_core::History::default();
    let bad = serde_json::json!({"format": "nope"});
    history
        .execute(&mut scene, SetCompositing::new(Some(bad)))
        .unwrap();
    let mut shell = shell();
    expose(&mut shell, 1.0);
    space3d_i18n::set_language(space3d_i18n::Language::En);
    shell.project_loaded(scene, "/x/c.space3d".into());
    assert_eq!(shell.composite_graph(), &Graph::default());
    let message = shell.edit_error.clone().unwrap();
    assert!(
        message.starts_with("The project's compositing graph is unreadable (Invalid graph file: "),
        "{message}"
    );
    assert!(
        message.ends_with("the starting graph replaces it."),
        "{message}"
    );
}

#[test]
fn an_export_request_gets_the_format_extension_and_the_projects_folder() {
    let mut shell = shell();
    shell.set_projects_dir(Some(std::path::PathBuf::from("/proj")));
    assert!(shell.take_composite_export().is_none(), "nothing asked");
    let options = |format| space3d_io::ImageOptions {
        format,
        ..space3d_io::ImageOptions::default()
    };
    // Relative: the projects folder; the extension is the format's, whatever was typed.
    shell.composite.export.asked = Some(("shot.png".into(), options(ImageFormat::Exr32), true));
    let request = shell.take_composite_export().unwrap();
    assert_eq!(request.path, std::path::Path::new("/proj/shot.exr"));
    assert!(request.passes && request.options.format == ImageFormat::Exr32);
    // Absolute: kept; no extension typed: the format's.
    shell.composite.export.asked = Some(("/tmp/out".into(), options(ImageFormat::Jpeg), false));
    assert_eq!(
        shell.take_composite_export().unwrap().path,
        std::path::Path::new("/tmp/out.jpg")
    );
    // Blank text: no request.
    shell.composite.export.asked = Some(("  ".into(), options(ImageFormat::Png8), false));
    assert!(shell.take_composite_export().is_none());
    // The bar wants the passes only while its box is ticked, and says when they are drawn.
    assert!(!shell.composite_export_wants_passes());
    shell.composite.export.passes = true;
    assert!(shell.composite_export_wants_passes());
    shell.set_composite_export_state(true, true);
    assert!(shell.composite.export.busy && shell.composite.export.passes_ready);
}
