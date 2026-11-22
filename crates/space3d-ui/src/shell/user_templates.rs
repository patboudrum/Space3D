//! The user's own templates (ADR-0182): the scene saved as a project file in a folder of the
//! application, with a thumbnail drawn by the real-time export (the same one as the Export image
//! menu, so no grid). The gallery lists them under the built-in ones; a click replaces the scene
//! by the template, as an untitled project, so saving afterwards never overwrites the template.
//!
//! The shell never touches the disk: it asks for [`FileRequest`]s and the application lists the
//! folder, answering with [`Shell::set_user_templates`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{Context, Key, Modifiers, TextEdit, TextureHandle, TextureId, TextureOptions, Ui};
use space3d_core::{SceneImage, template_stem};
use space3d_io::PROJECT_EXTENSION;

use super::Shell;
use super::file_failure::FileFailure;
use super::file_util::dialog_window;
use super::files::{FileOp, FileRequest, Guarded};
use super::image_export::{ImagePass, ImageRequest};
use crate::strings::{self, TemplateText};
use crate::workspace::Workspace;

/// Size of a thumbnail: 16:9, like the built-in ones.
pub const THUMBNAIL_SIZE: [u32; 2] = [320, 180];

/// One of the user's templates, as the application found it on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserTemplate {
    /// The file stem: the name shown, and what the files are called.
    pub name: String,
    /// The PNG next to the project file, if there is one.
    pub thumbnail: Option<Vec<u8>>,
}

/// State of the user templates in the shell.
#[derive(Default)]
pub(super) struct UserTemplates {
    /// The folder they live in (`None`: this system has none, the feature is off).
    dir: Option<PathBuf>,
    /// What the application found there, by name.
    list: Vec<UserTemplate>,
    /// Thumbnails already uploaded.
    pub(super) textures: HashMap<String, TextureHandle>,
    /// The name typed in the save window (`None` while it is closed).
    pub(super) save: Option<String>,
    /// The template whose deletion is being confirmed.
    pub(super) confirm_delete: Option<String>,
    /// The template to open once the unsaved changes are dealt with.
    apply: Option<String>,
    /// The template waiting for its thumbnail to be drawn.
    thumbnail_of: Option<String>,
}

impl UserTemplates {
    /// The thumbnail of `name`, decoded and uploaded the first time it is asked for.
    fn texture(&mut self, ctx: &Context, name: &str) -> Option<TextureId> {
        if !self.textures.contains_key(name) {
            let bytes = self
                .list
                .iter()
                .find(|t| t.name == name)?
                .thumbnail
                .as_ref()?;
            let image = match SceneImage::from_png(name, bytes) {
                Ok(image) => image,
                Err(err) => {
                    tracing::warn!("template thumbnail {name}: {err}");
                    return None;
                }
            };
            let size = [image.width() as usize, image.height() as usize];
            let color = egui::ColorImage::from_rgba_unmultiplied(size, image.rgba());
            let handle = ctx.load_texture(
                format!("user-template-{name}"),
                color,
                TextureOptions::LINEAR,
            );
            self.textures.insert(name.to_owned(), handle);
        }
        self.textures.get(name).map(TextureHandle::id)
    }
}

/// What a click in the gallery's user section means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum UserPick {
    /// Replace the scene by this template.
    Apply(String),
    /// Save the scene as a template.
    Save,
}

impl Shell {
    /// The folder of the user templates (`None` turns the feature off).
    pub fn set_user_templates_dir(&mut self, dir: Option<PathBuf>) {
        self.user_templates.dir = dir;
    }

    /// The templates found in the folder, sorted by name; the thumbnails are drawn again.
    pub fn set_user_templates(&mut self, list: Vec<UserTemplate>) {
        self.user_templates.list = list;
        self.user_templates.textures.clear();
    }

    /// The user templates, as last listed.
    pub fn user_templates(&self) -> &[UserTemplate] {
        &self.user_templates.list
    }

    /// Where the project file of the template `name` is (`None` without a folder).
    fn user_template_path(&self, name: &str) -> Option<PathBuf> {
        let dir = self.user_templates.dir.as_ref()?;
        Some(dir.join(format!("{name}.{PROJECT_EXTENSION}")))
    }

    /// Opens the window that names the template (the File menu entry and the gallery button).
    pub fn open_save_template(&mut self) {
        if self.user_templates.dir.is_some() {
            self.user_templates.save = Some(String::new());
        }
    }

    /// Saves the scene as the template `name` (replacing one of that name): the project file
    /// first, then its thumbnail. `false` if the name has nothing usable or there is no folder.
    pub fn save_template(&mut self, name: &str) -> bool {
        let Some(stem) = template_stem(name) else {
            return false;
        };
        let Some(path) = self.user_template_path(&stem) else {
            return false;
        };
        self.user_templates.save = None;
        self.user_templates.thumbnail_of = Some(stem);
        // The thumbnail is drawn from the 3D view, which must be on screen.
        if matches!(
            self.layouts.active,
            Workspace::Render | Workspace::Composite
        ) {
            self.layouts.active = Workspace::Scene;
        }
        self.files.request = Some(FileRequest::SaveTemplate(path));
        true
    }

    /// The application wrote the project file of the template: its thumbnail comes next.
    pub fn template_project_saved(&mut self, path: &Path) {
        let Some(name) = self.user_templates.thumbnail_of.clone() else {
            return;
        };
        let Some(dir) = path.parent() else { return };
        self.request_image(ImageRequest {
            path: dir.join(format!("{name}.png")),
            size: THUMBNAIL_SIZE,
            passes: vec![ImagePass::Beauty],
        });
    }

    /// A picture was exported. Returns `true` if it is the thumbnail of the template being saved
    /// (then there is nothing to tell about a picture), `false` if it is the user's own.
    pub(super) fn thumbnail_done(&mut self, path: &Path) -> bool {
        let Some(name) = self.user_templates.thumbnail_of.clone() else {
            return false;
        };
        let expected = self
            .user_template_path(&name)
            .map(|p| p.with_extension("png"));
        if expected.as_deref() != Some(path) {
            return false;
        }
        self.finish_template(&name, true);
        true
    }

    /// The thumbnail export failed or was cancelled: the template is saved, without one.
    pub(super) fn thumbnail_lost(&mut self) {
        if let Some(name) = self.user_templates.thumbnail_of.clone() {
            self.finish_template(&name, false);
        }
    }

    fn finish_template(&mut self, name: &str, thumbnail: bool) {
        self.user_templates.thumbnail_of = None;
        self.files.request = Some(FileRequest::ListTemplates);
        self.notice = Some(strings::template_saved(name, thumbnail));
    }

    /// The project file of the template could not be written.
    pub fn template_save_failed(&mut self, failure: impl Into<FileFailure>) {
        self.user_templates.thumbnail_of = None;
        self.file_failed(FileOp::Save, failure);
    }

    /// Replaces the scene by the user template `name` (after the unsaved changes are dealt with).
    pub fn apply_user_template(&mut self, name: &str) -> bool {
        if self.user_template_path(name).is_none()
            || !self.user_templates.list.iter().any(|t| t.name == name)
        {
            return false;
        }
        self.user_templates.apply = Some(name.to_owned());
        self.begin(Guarded::UserTemplate);
        true
    }

    /// Asks the application to open the template chosen by [`Self::apply_user_template`].
    pub(super) fn open_pending_user_template(&mut self) {
        let Some(name) = self.user_templates.apply.take() else {
            return;
        };
        if let Some(path) = self.user_template_path(&name) {
            self.files.request = Some(FileRequest::OpenTemplate(path));
        }
    }

    /// Asks for the template `name` to be deleted (nothing is asked of the user here).
    pub fn delete_user_template(&mut self, name: &str) {
        self.user_templates.confirm_delete = None;
        if let Some(path) = self.user_template_path(name) {
            self.files.request = Some(FileRequest::DeleteTemplate(path));
        }
    }

    /// The gallery's user section: the thumbnails, then the save button. Returns what was
    /// clicked; a right click on a thumbnail opens the deletion question.
    pub(super) fn user_templates_section(
        &mut self,
        ui: &mut Ui,
        columns: usize,
    ) -> Option<UserPick> {
        self.user_templates.dir.as_ref()?;
        ui.add_space(6.0);
        ui.label(egui::RichText::new(strings::template_text(TemplateText::UserSection)).strong());
        let mut picked = None;
        if self.user_templates.list.is_empty() {
            ui.label(
                egui::RichText::new(strings::template_text(TemplateText::UserEmpty))
                    .small()
                    .color(crate::theme::text_dim()),
            );
        } else {
            let names: Vec<String> = self
                .user_templates
                .list
                .iter()
                .map(|t| t.name.clone())
                .collect();
            let cells = names
                .iter()
                .map(|name| super::templates::Cell {
                    name: name.clone(),
                    hint: strings::template_text(TemplateText::UserHint),
                    texture: self.user_templates.texture(ui.ctx(), name),
                    selected: false,
                })
                .collect::<Vec<_>>();
            let delete = strings::template_text(TemplateText::Delete);
            let mut doomed = None;
            let clicked = super::templates::draw_cells(
                ui,
                ("user_templates", columns),
                columns,
                &cells,
                |ui, index| {
                    if ui.button(&delete).clicked() {
                        doomed = Some(index);
                        ui.close();
                    }
                },
            );
            if let Some(index) = doomed {
                self.user_templates.confirm_delete = Some(names[index].clone());
            }
            picked = clicked.map(|index| UserPick::Apply(names[index].clone()));
        }
        if ui
            .button(strings::template_text(TemplateText::SaveButton))
            .clicked()
        {
            picked = Some(UserPick::Save);
        }
        picked
    }

    /// What a click in the user section does.
    pub(super) fn run_user_pick(&mut self, pick: UserPick) {
        match pick {
            UserPick::Apply(name) => {
                self.apply_user_template(&name);
            }
            UserPick::Save => self.open_save_template(),
        }
    }

    /// The save window and the deletion question.
    pub(super) fn user_template_windows(&mut self, ctx: &Context) {
        self.save_template_window(ctx);
        self.delete_template_window(ctx);
    }

    fn save_template_window(&mut self, ctx: &Context) {
        let Some(mut text) = self.user_templates.save.take() else {
            return;
        };
        let stem = template_stem(&text);
        let exists = stem
            .as_ref()
            .is_some_and(|s| self.user_templates.list.iter().any(|t| &t.name == s));
        let (mut accept, mut cancel) = (false, false);
        dialog_window(&strings::template_text(TemplateText::SaveTitle)).show(ctx, |ui| {
            ui.label(strings::template_text(TemplateText::SaveName));
            let edit = ui.add(TextEdit::singleline(&mut text).desired_width(280.0));
            if !edit.has_focus() && !edit.lost_focus() {
                edit.request_focus();
            }
            accept |= edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if exists {
                ui.label(
                    egui::RichText::new(strings::template_text(TemplateText::SaveExists))
                        .small()
                        .color(crate::theme::WARNING),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let label = if exists {
                    TemplateText::SaveReplace
                } else {
                    TemplateText::SaveConfirm
                };
                let button = egui::Button::new(strings::template_text(label));
                accept |= ui.add_enabled(stem.is_some(), button).clicked();
                cancel = ui.button(strings::button_cancel()).clicked();
            });
        });
        cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if accept && stem.is_some() {
            self.save_template(&text);
        } else if !cancel {
            self.user_templates.save = Some(text);
        }
    }

    fn delete_template_window(&mut self, ctx: &Context) {
        let Some(name) = self.user_templates.confirm_delete.clone() else {
            return;
        };
        let (mut delete, mut cancel) = (false, false);
        dialog_window(&strings::template_text(TemplateText::DeleteTitle)).show(ctx, |ui| {
            ui.label(strings::template_delete_body(&name));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                delete = ui
                    .button(strings::template_text(TemplateText::Delete))
                    .clicked();
                cancel = ui.button(strings::button_cancel()).clicked();
            });
        });
        cancel |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if delete {
            self.delete_user_template(&name);
        } else if cancel {
            self.user_templates.confirm_delete = None;
        }
    }
}
