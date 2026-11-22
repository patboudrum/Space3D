//! Scene templates: a gallery of thumbnails (renders of the templates themselves, shipped in
//! `assets/templates`) in the Easy assistant and in a window of the File menu. A click builds the
//! template as one undo step, the way the assistant builds its scenes.

use std::collections::HashMap;

use egui::{
    Button, ColorImage, Context, Image, RichText, TextureHandle, TextureId, TextureOptions, Ui,
    vec2,
};
use space3d_core::{SceneImage, TEMPLATES, template_by_id};

use super::Shell;
use super::file_util::dialog_window;
use super::user_templates::UserPick;
use crate::strings::{self, TemplateText};
use crate::theme;
use crate::workspace::Workspace;

/// The thumbnail of a template: a 16:9 PNG, made by `scripts/gen-template-thumbs.sh`.
macro_rules! thumbnail {
    ($id:literal) => {
        (
            $id,
            bytes(include_bytes!(concat!(
                "../../../../assets/templates/",
                $id,
                ".png"
            ))),
        )
    };
}

/// An embedded file as a slice (a tuple field does not coerce the array by itself).
pub(super) const fn bytes(file: &'static [u8]) -> &'static [u8] {
    file
}

/// Thumbnails by template id (a test checks that every template has one).
pub(super) const THUMBNAILS: [(&str, &[u8]); 8] = [
    thumbnail!("patrol"),
    thumbnail!("freighter"),
    thumbnail!("yacht"),
    thumbnail!("hunter"),
    thumbnail!("convoy"),
    thumbnail!("gunship"),
    thumbnail!("courier"),
    thumbnail!("wreck"),
];

/// Width of a thumbnail in the gallery window.
const WINDOW_THUMB: f32 = 170.0;
/// Room the button around a thumbnail takes on both sides, in points.
const BUTTON_PADDING: f32 = 28.0;
/// Columns of the gallery window.
const WINDOW_COLUMNS: usize = 4;
/// Columns of the gallery in the assistant's narrow column.
const ASSISTANT_COLUMNS: usize = 2;

/// The gallery's state.
#[derive(Default)]
pub(super) struct Templates {
    /// Whether the gallery window is open.
    pub(super) open: bool,
    /// Thumbnails already uploaded, by template id.
    pub(super) textures: HashMap<&'static str, TextureHandle>,
}

impl Templates {
    /// The thumbnail of `id`, decoded and uploaded the first time it is asked for.
    fn texture(&mut self, ctx: &Context, id: &'static str) -> Option<&TextureHandle> {
        if !self.textures.contains_key(id) {
            let bytes = THUMBNAILS.iter().find(|(name, _)| *name == id)?.1;
            let handle = upload_thumbnail(ctx, "template", id, bytes)?;
            self.textures.insert(id, handle);
        }
        self.textures.get(id)
    }
}

/// Decodes a PNG thumbnail and uploads it; `None` (logged) if the file is unreadable.
pub(super) fn upload_thumbnail(
    ctx: &Context,
    family: &str,
    id: &str,
    bytes: &[u8],
) -> Option<TextureHandle> {
    let image = match SceneImage::from_png(id, bytes) {
        Ok(image) => image,
        Err(err) => {
            tracing::error!("{family} thumbnail {id}: {err}");
            return None;
        }
    };
    let size = [image.width() as usize, image.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, image.rgba());
    Some(ctx.load_texture(format!("{family}-{id}"), color, TextureOptions::LINEAR))
}

impl Shell {
    /// Opens the gallery window (the File menu entry does the same).
    pub fn open_template_gallery(&mut self) {
        self.templates.open = true;
    }

    /// Builds the template `id` as one undo step; `false` if there is no such template.
    pub fn apply_template(&mut self, id: &str) -> bool {
        let Some(template) = template_by_id(id) else {
            return false;
        };
        self.easy.set_choice(template.choice);
        // The 3D view must be on screen for the camera to move.
        if matches!(
            self.layouts.active,
            Workspace::Render | Workspace::Composite
        ) {
            self.layouts.active = Workspace::Scene;
        }
        self.easy_build();
        true
    }

    /// The built-in thumbnails in a grid; returns the template the user clicked.
    pub(super) fn template_gallery(&mut self, ui: &mut Ui, columns: usize) -> Option<&'static str> {
        let cells: Vec<Cell> = TEMPLATES
            .iter()
            .map(|template| Cell {
                name: strings::template_name(template.id),
                hint: strings::template_hint(template.id),
                texture: self
                    .templates
                    .texture(ui.ctx(), template.id)
                    .map(TextureHandle::id),
                selected: false,
            })
            .collect();
        let index = draw_cells(
            ui,
            ("template_gallery", columns),
            columns,
            &cells,
            |_, _| {},
        )?;
        Some(TEMPLATES[index].id)
    }

    /// The gallery inside the Easy assistant, under its steps.
    pub(super) fn easy_templates(&mut self, ui: &mut Ui) {
        let title = strings::template_text(TemplateText::Section);
        let (mut picked, mut user) = (None, None);
        egui::CollapsingHeader::new(RichText::new(title).strong())
            .default_open(true)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(strings::template_text(TemplateText::Hint))
                        .small()
                        .color(theme::text_dim()),
                );
                picked = self.template_gallery(ui, ASSISTANT_COLUMNS);
                user = self.user_templates_section(ui, ASSISTANT_COLUMNS);
            });
        if let Some(id) = picked {
            self.apply_template(id);
        }
        if let Some(pick) = user {
            self.run_user_pick(pick);
        }
    }

    /// The gallery window of the File menu.
    pub(super) fn templates_window(&mut self, ctx: &Context) {
        if !self.templates.open {
            return;
        }
        let mut open = true;
        let (mut picked, mut user) = (None, None);
        dialog_window(&strings::template_text(TemplateText::Title))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(strings::template_text(TemplateText::Hint))
                        .small()
                        .color(theme::text_dim()),
                );
                ui.add_space(6.0);
                ui.set_width(WINDOW_THUMB * WINDOW_COLUMNS as f32 + 30.0);
                picked = self.template_gallery(ui, WINDOW_COLUMNS);
                user = self.user_templates_section(ui, WINDOW_COLUMNS);
            });
        // The window stays while the name of a new template is asked (the save window is modal-ish).
        self.templates.open =
            open && picked.is_none() && user.as_ref().is_none_or(|p| *p == UserPick::Save);
        if let Some(id) = picked {
            self.apply_template(id);
        }
        if let Some(pick) = user {
            self.run_user_pick(pick);
        }
    }
}

/// What one thumbnail of the gallery shows.
pub(super) struct Cell {
    /// Name under the picture (and its name for a screen reader).
    pub(super) name: String,
    /// Hover text.
    pub(super) hint: String,
    /// The picture, once uploaded.
    pub(super) texture: Option<TextureId>,
    /// Whether it is the current choice (drawn pressed).
    pub(super) selected: bool,
}

/// `cells` in a grid of `columns`; returns the one clicked. `menu` fills the context menu
/// (right click) of the cell of that index.
pub(super) fn draw_cells(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    columns: usize,
    cells: &[Cell],
    mut menu: impl FnMut(&mut Ui, usize),
) -> Option<usize> {
    let spacing = ui.spacing().item_spacing.x;
    // A button around the picture adds its padding on both sides.
    let cell = (ui.available_width() - spacing * (columns as f32 - 1.0)) / columns as f32;
    let width = (cell - BUTTON_PADDING).clamp(80.0, WINDOW_THUMB);
    let size = vec2(width, width * 9.0 / 16.0);
    let mut picked = None;
    egui::Grid::new(salt)
        .spacing([spacing, 10.0])
        .show(ui, |ui| {
            for (index, cell) in cells.iter().enumerate() {
                ui.vertical(|ui| {
                    let response = match cell.texture {
                        Some(texture) => ui.add(
                            Button::image(
                                Image::new((texture, size))
                                    .fit_to_exact_size(size)
                                    // The picture is the button's only content: its name for a screen reader.
                                    .alt_text(&cell.name),
                            )
                            .selected(cell.selected),
                        ),
                        None => ui.add_sized(size, Button::new(&cell.name).selected(cell.selected)),
                    };
                    let response = response.on_hover_text(&cell.hint);
                    response.context_menu(|ui| menu(ui, index));
                    if response.clicked() {
                        picked = Some(index);
                    }
                    ui.add_sized(
                        [width, 16.0],
                        egui::Label::new(
                            RichText::new(&cell.name).small().color(theme::text_dim()),
                        )
                        .truncate(),
                    );
                });
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
    picked
}
