//! The user's own templates in the shell: naming, saving (project file, then thumbnail), the
//! gallery, opening one as an untitled project, deleting.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use egui::{Event, Key, Modifiers, RawInput};
use space3d_core::Scene;

use super::*;
use crate::settings::UiMode;

fn shell() -> Shell {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_user_templates_dir(Some(PathBuf::from("/tmp/templates")));
    shell
}

/// One frame, with a key pressed on it if given.
fn frame(ctx: &egui::Context, shell: &mut Shell, key: Option<(Key, Modifiers)>) {
    let mut input = RawInput::default();
    if let Some((key, modifiers)) = key {
        input.events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
    }
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    ctx
}

fn path(name: &str) -> PathBuf {
    PathBuf::from("/tmp/templates").join(name)
}

/// The project file of the template `name`.
fn project(name: &str) -> PathBuf {
    path(&format!("{name}.{}", space3d_io::PROJECT_EXTENSION))
}

fn listed(names: &[&str], thumbnail: bool) -> Vec<UserTemplate> {
    names
        .iter()
        .map(|name| UserTemplate {
            name: (*name).into(),
            // A real PNG: the thumbnails of the built-in templates are.
            thumbnail: thumbnail
                .then(|| include_bytes!("../../../../assets/templates/patrol.png").to_vec()),
        })
        .collect()
}

#[test]
fn without_a_folder_nothing_can_be_saved() {
    let mut shell = shell();
    shell.set_user_templates_dir(None);
    shell.open_save_template();
    assert!(shell.user_templates.save.is_none());
    assert!(!shell.save_template("Anything"));
    assert!(shell.take_file_request().is_none());
}

#[test]
fn a_name_with_nothing_usable_asks_for_nothing() {
    let mut shell = shell();
    for name in ["", "   ", "..", "///"] {
        assert!(!shell.save_template(name), "{name:?}");
    }
    assert!(shell.take_file_request().is_none());
}

#[test]
fn saving_writes_the_project_file_under_a_safe_name_then_asks_for_the_thumbnail() {
    let mut shell = shell();
    shell.set_active(Workspace::Render);
    assert!(shell.save_template("../Ma scène: 1"));
    // The thumbnail is drawn from the 3D view.
    assert_eq!(shell.layouts.active, Workspace::Scene);
    let file = project("Ma scène-1");
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::SaveTemplate(file.clone()))
    );
    // The project is still untitled and clean: the template is not "the" project.
    assert!(shell.files.path.is_none());

    shell.template_project_saved(&file);
    let request = shell
        .take_image_request()
        .expect("the thumbnail is asked for");
    assert_eq!(request.path, path("Ma scène-1.png"));
    assert_eq!(request.size, [320, 180]);
    assert_eq!(request.passes, vec![ImagePass::Beauty]);

    shell.image_exported(&request.path, request.size);
    assert_eq!(shell.take_file_request(), Some(FileRequest::ListTemplates));
    assert_eq!(
        shell.notice,
        Some(strings::template_saved("Ma scène-1", true))
    );
}

#[test]
fn a_picture_of_the_user_during_the_save_is_not_taken_for_the_thumbnail() {
    let mut shell = shell();
    shell.save_template("Mine");
    shell.take_file_request();
    shell.image_exported(Path::new("/tmp/other.png"), [64, 64]);
    assert!(shell.take_file_request().is_none());
    assert_ne!(shell.notice, Some(strings::template_saved("Mine", true)));
    // The thumbnail still comes through afterwards.
    shell.image_exported(&path("Mine.png"), [320, 180]);
    assert_eq!(shell.take_file_request(), Some(FileRequest::ListTemplates));
}

#[test]
fn a_thumbnail_that_fails_or_is_cancelled_still_leaves_the_template() {
    for cancelled in [false, true] {
        let mut shell = shell();
        shell.save_template("Mine");
        shell.take_file_request();
        if cancelled {
            shell.image_cancelled();
        } else {
            shell.image_failed(ImageFailure::NoRender);
        }
        assert_eq!(shell.take_file_request(), Some(FileRequest::ListTemplates));
        assert_eq!(
            shell.notice,
            Some(strings::template_saved("Mine", false)),
            "cancelled: {cancelled}"
        );
        // And the next picture of the user is just a picture.
        shell.image_exported(&path("Mine.png"), [8, 8]);
        assert!(shell.take_file_request().is_none());
    }
}

#[test]
fn a_project_file_that_cannot_be_written_is_reported_and_nothing_waits_for_a_thumbnail() {
    let mut shell = shell();
    shell.save_template("Mine");
    shell.take_file_request();
    let refused = space3d_io::ProjectIoError::Project {
        path: project("Mine"),
        source: space3d_core::ProjectError::NotAProject,
    };
    shell.template_save_failed(refused);
    assert!(shell.edit_error.is_some());
    shell.image_exported(&path("Mine.png"), [320, 180]);
    assert!(shell.take_file_request().is_none());
}

#[test]
fn the_save_window_takes_a_name_with_enter_and_warns_about_a_name_taken() {
    let mut shell = shell();
    let ctx = context();
    shell.set_user_templates(listed(&["Taken"], false));
    shell.open_save_template();
    assert_eq!(shell.user_templates.save.as_deref(), Some(""));
    shell.user_templates.save = Some("Fresh".into());
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Enter, Modifiers::NONE)));
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::SaveTemplate(project("Fresh")))
    );
    assert!(shell.user_templates.save.is_none(), "the window closed");

    // A name already taken is saved over (the window said so), not refused.
    shell.open_save_template();
    shell.user_templates.save = Some("Taken".into());
    // (egui needs a frame more to give the field its focus back after it gave it up.)
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Enter, Modifiers::NONE)));
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::SaveTemplate(project("Taken")))
    );
}

#[test]
fn escape_closes_the_save_window_and_an_empty_name_is_not_accepted() {
    let mut shell = shell();
    let ctx = context();
    shell.open_save_template();
    frame(&ctx, &mut shell, None);
    frame(&ctx, &mut shell, Some((Key::Enter, Modifiers::NONE)));
    assert!(shell.take_file_request().is_none());
    assert!(shell.user_templates.save.is_some(), "still asking");
    frame(&ctx, &mut shell, Some((Key::Escape, Modifiers::NONE)));
    assert!(shell.user_templates.save.is_none());
    assert!(shell.take_file_request().is_none());
}

#[test]
fn opening_a_template_asks_for_it_by_path_and_only_if_it_is_listed() {
    let mut shell = shell();
    shell.set_user_templates(listed(&["Mine"], false));
    assert!(!shell.apply_user_template("Nope"));
    assert!(shell.take_file_request().is_none());
    assert!(shell.apply_user_template("Mine"));
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::OpenTemplate(project("Mine")))
    );
}

#[test]
fn unsaved_changes_are_asked_about_before_a_template_replaces_the_scene() {
    let mut shell = shell();
    let ctx = context();
    shell.set_user_templates(listed(&["Mine"], false));
    shell.mark_modified();
    assert!(shell.apply_user_template("Mine"));
    assert!(shell.take_file_request().is_none(), "asks first");
    assert!(shell.dialog_has_keyboard());
    // Escape keeps the scene.
    frame(&ctx, &mut shell, Some((Key::Escape, Modifiers::NONE)));
    assert!(shell.take_file_request().is_none());
    assert!(shell.has_unsaved_changes());
}

#[test]
fn a_template_opens_as_an_untitled_clean_project_that_never_overwrites_it() {
    let mut shell = shell();
    let ctx = context();
    shell.mark_modified();
    shell.files.path = Some(PathBuf::from("/tmp/before.s3d"));
    let (sender, receiver) = mpsc::channel();
    shell.template_loading(project("Mine"), receiver);
    sender.send(Ok(Scene::new())).unwrap();
    frame(&ctx, &mut shell, None);
    assert!(!shell.opening_project());
    assert!(shell.files.path.is_none(), "untitled");
    assert!(!shell.has_unsaved_changes());
    assert!(shell.scene_objects().is_empty());
    // Save goes to a "Save as", not to the template file.
    shell.save();
    assert!(shell.take_file_request().is_none());
}

#[test]
fn a_project_opened_the_usual_way_keeps_its_path() {
    let mut shell = shell();
    let ctx = context();
    let (sender, receiver) = mpsc::channel();
    shell.project_loading(project("Mine"), receiver);
    sender.send(Ok(Scene::new())).unwrap();
    frame(&ctx, &mut shell, None);
    assert_eq!(shell.files.path, Some(project("Mine")));
}

#[test]
fn deleting_asks_for_the_files_of_that_template_only_once_confirmed() {
    let mut shell = shell();
    let ctx = context();
    shell.set_user_templates(listed(&["Mine"], false));
    shell.user_templates.confirm_delete = Some("Mine".into());
    frame(&ctx, &mut shell, Some((Key::Escape, Modifiers::NONE)));
    assert!(
        shell.user_templates.confirm_delete.is_none(),
        "Escape cancels"
    );
    assert!(shell.take_file_request().is_none());

    shell.delete_user_template("Mine");
    assert_eq!(
        shell.take_file_request(),
        Some(FileRequest::DeleteTemplate(project("Mine")))
    );
}

#[test]
fn the_gallery_draws_the_user_templates_with_and_without_thumbnails() {
    let ctx = context();
    for thumbnail in [true, false] {
        let mut shell = shell();
        shell.set_user_templates(listed(&["Mine", "Other"], thumbnail));
        shell.templates.open = true;
        for mode in [UiMode::Easy, UiMode::Advanced] {
            shell.set_ui_mode(mode);
            frame(&ctx, &mut shell, None);
        }
        assert_eq!(
            shell.user_templates.textures.len(),
            if thumbnail { 2 } else { 0 }
        );
        // An empty list says so; no folder shows no section at all.
        shell.set_user_templates(Vec::new());
        frame(&ctx, &mut shell, None);
        shell.set_user_templates_dir(None);
        frame(&ctx, &mut shell, None);
    }
}

#[test]
fn a_thumbnail_that_is_not_a_png_shows_the_name_instead() {
    let ctx = context();
    let mut shell = shell();
    shell.set_user_templates(vec![UserTemplate {
        name: "Broken".into(),
        thumbnail: Some(b"not a png".to_vec()),
    }]);
    shell.templates.open = true;
    frame(&ctx, &mut shell, None);
    assert!(shell.user_templates.textures.is_empty());
}

#[test]
fn the_texts_exist_in_both_languages() {
    use crate::strings::TemplateText::*;
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        for text in [
            SaveMenu,
            UserSection,
            UserEmpty,
            SaveButton,
            UserHint,
            SaveTitle,
            SaveName,
            SaveConfirm,
            SaveReplace,
            SaveExists,
            Delete,
            DeleteTitle,
        ] {
            let shown = strings::template_text(text);
            assert!(
                !shown.is_empty() && !shown.starts_with("template-"),
                "{text:?}"
            );
        }
        for shown in [
            strings::template_saved("Ma scène", true),
            strings::template_saved("Ma scène", false),
            strings::template_delete_body("Ma scène"),
        ] {
            assert!(shown.contains("Ma scène"), "{shown}");
            assert!(!shown.contains('{'), "{shown}");
        }
    }
    space3d_i18n::set_language(space3d_i18n::Language::En);
}
