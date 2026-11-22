//! Thumbnails for the Easy assistant's two choices (ship style, ambience): small renders of each
//! choice, shipped in `assets/easy` and made by `scripts/gen-easy-thumbs.sh`, shown as a grid
//! that replaces the plain text buttons.

use std::collections::HashMap;

use egui::{TextureHandle, TextureId, Ui};
use space3d_core::{EasyAmbience, EasyShip};

use super::Shell;
use super::templates::{Cell, draw_cells, upload_thumbnail};
use crate::strings;

/// The thumbnail `<kind>-<id>.png` of `assets/easy`, embedded.
macro_rules! thumbnail {
    ($key:literal) => {
        (
            $key,
            super::templates::bytes(include_bytes!(concat!(
                "../../../../assets/easy/",
                $key,
                ".png"
            ))),
        )
    };
}

/// Thumbnails by key `ship-<id>` / `ambience-<id>` (a test checks every choice has one).
pub(super) const THUMBNAILS: [(&str, &[u8]); 8] = [
    thumbnail!("ship-military"),
    thumbnail!("ship-cargo"),
    thumbnail!("ship-sleek"),
    thumbnail!("ship-alien"),
    thumbnail!("ambience-blue-planet"),
    thumbnail!("ambience-gas-giant"),
    thumbnail!("ambience-ice-world"),
    thumbnail!("ambience-nebula"),
];

/// Columns of the grids in the assistant's narrow column.
const COLUMNS: usize = 2;

/// Thumbnails already uploaded.
#[derive(Default)]
pub(super) struct EasyThumbs {
    pub(super) textures: HashMap<&'static str, TextureHandle>,
}

impl EasyThumbs {
    /// The thumbnail `key`, decoded and uploaded the first time it is asked for.
    fn texture(&mut self, ctx: &egui::Context, key: &str) -> Option<TextureId> {
        let &(name, bytes) = THUMBNAILS.iter().find(|(name, _)| *name == key)?;
        if !self.textures.contains_key(name) {
            let handle = upload_thumbnail(ctx, "easy", name, bytes)?;
            self.textures.insert(name, handle);
        }
        self.textures.get(name).map(TextureHandle::id)
    }
}

impl Shell {
    /// The ship styles as a grid of thumbnails; returns the one clicked.
    pub(super) fn easy_ship_grid(&mut self, ui: &mut Ui) -> Option<EasyShip> {
        let current = self.easy.ship;
        let hint = strings::easy(strings::EasyText::ShipHint);
        self.choice_grid(ui, "ship", &EasyShip::ALL, current, &hint, |style| {
            (style.id(), strings::easy_ship(style))
        })
    }

    /// The ambiences as a grid of thumbnails; returns the one clicked.
    pub(super) fn easy_ambience_grid(&mut self, ui: &mut Ui) -> Option<EasyAmbience> {
        let current = self.easy.ambience;
        let hint = strings::easy(strings::EasyText::AmbienceHint);
        self.choice_grid(ui, "ambience", &EasyAmbience::ALL, current, &hint, |a| {
            (a.id(), strings::easy_ambience(a))
        })
    }

    /// `items` as thumbnails `<kind>-<id>`; `describe` gives an item's id and display name.
    fn choice_grid<T: Copy + PartialEq>(
        &mut self,
        ui: &mut Ui,
        kind: &'static str,
        items: &[T],
        current: Option<T>,
        hint: &str,
        describe: impl Fn(T) -> (&'static str, String),
    ) -> Option<T> {
        let cells: Vec<Cell> = items
            .iter()
            .map(|&item| {
                let (id, name) = describe(item);
                Cell {
                    name,
                    hint: hint.to_owned(),
                    texture: self.easy_thumbs.texture(ui.ctx(), &format!("{kind}-{id}")),
                    selected: current == Some(item),
                }
            })
            .collect();
        let index = draw_cells(ui, ("easy_choice", kind), COLUMNS, &cells, |_, _| {})?;
        Some(items[index])
    }
}
