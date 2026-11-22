//! Thumbnails of the material presets in the "Presets" menu: a lit sphere wearing each look,
//! shipped in `assets/materials` and made by `scripts/gen-material-thumbs.sh`.

use std::collections::HashMap;

use egui::{Button, Context, Image, RichText, TextureHandle, Ui, vec2};
use space3d_core::{MaterialPreset, PresetCategory, presets_in};

use super::PropertiesPanel;
use crate::{strings, theme};

/// The thumbnail `<preset id>.png` of `assets/materials`, embedded.
macro_rules! thumbnail {
    ($id:literal) => {
        (
            $id,
            crate::thumbnail::bytes(include_bytes!(concat!(
                "../../../../assets/materials/",
                $id,
                ".png"
            ))),
        )
    };
}

/// Thumbnails by preset id (a test checks that every preset has one).
pub(super) const THUMBNAILS: [(&str, &[u8]); 35] = [
    thumbnail!("alert-red"),
    thumbnail!("brass"),
    thumbnail!("brushed-aluminium"),
    thumbnail!("chrome"),
    thumbnail!("copper"),
    thumbnail!("gold"),
    thumbnail!("gunmetal"),
    thumbnail!("hull-battle-damaged"),
    thumbnail!("hull-clean-white"),
    thumbnail!("hull-grey"),
    thumbnail!("hull-military-grey"),
    thumbnail!("hull-orange-industrial"),
    thumbnail!("hull-stealth-black"),
    thumbnail!("hull-white"),
    thumbnail!("hull-worn-freighter"),
    thumbnail!("lacquer-black"),
    thumbnail!("lacquer-blue"),
    thumbnail!("lacquer-red"),
    thumbnail!("matte-black"),
    thumbnail!("neon-cyan"),
    thumbnail!("polished-aluminium"),
    thumbnail!("rubber"),
    thumbnail!("safety-orange"),
    thumbnail!("screen-green"),
    thumbnail!("steel"),
    thumbnail!("strip-cyan"),
    thumbnail!("strip-orange"),
    thumbnail!("titanium"),
    thumbnail!("warm-white"),
    thumbnail!("white-ceramic"),
    thumbnail!("white-plastic"),
    thumbnail!("window-orange"),
    thumbnail!("windows-cool-sparse"),
    thumbnail!("windows-orange"),
    thumbnail!("windows-warm-dense"),
];

/// Side of a thumbnail in the menu, in points.
const SIDE: f32 = 64.0;
/// Presets per row of the menu.
const COLUMNS: usize = 4;

/// Thumbnails already uploaded.
#[derive(Default)]
pub(super) struct PresetThumbs {
    textures: HashMap<&'static str, TextureHandle>,
}

impl std::fmt::Debug for PresetThumbs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PresetThumbs({} uploaded)", self.textures.len())
    }
}

impl PresetThumbs {
    /// The thumbnail of the preset `id`, decoded and uploaded the first time it is asked for.
    fn texture(&mut self, ctx: &Context, id: &str) -> Option<&TextureHandle> {
        let &(name, bytes) = THUMBNAILS.iter().find(|(name, _)| *name == id)?;
        if !self.textures.contains_key(name) {
            let handle = crate::thumbnail::upload(ctx, "preset", name, bytes)?;
            self.textures.insert(name, handle);
        }
        self.textures.get(name)
    }

    /// How many thumbnails are uploaded.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.textures.len()
    }
}

impl PropertiesPanel {
    /// The presets of `category` as a grid of thumbnails with their names; returns the one
    /// clicked. A preset without a thumbnail is a text button.
    pub(super) fn preset_grid(
        &mut self,
        ui: &mut Ui,
        category: PresetCategory,
    ) -> Option<&'static MaterialPreset> {
        let mut picked = None;
        egui::Grid::new(("preset_grid", category.id()))
            .spacing([6.0, 6.0])
            .show(ui, |ui| {
                for (index, preset) in presets_in(category).enumerate() {
                    let name = strings::preset_name(preset.id);
                    ui.vertical(|ui| {
                        let response = match self.preset_thumbs.texture(ui.ctx(), preset.id) {
                            Some(texture) => ui.add(Button::image(
                                Image::new((texture.id(), vec2(SIDE, SIDE)))
                                    .fit_to_exact_size(vec2(SIDE, SIDE))
                                    // The picture is the button's only content: its name for a screen reader.
                                    .alt_text(&name),
                            )),
                            None => ui.add_sized([SIDE, SIDE], Button::new(&name)),
                        };
                        let response = response.on_hover_text(&name);
                        self.mark(&format!("preset-{}", preset.id), &response);
                        if response.clicked() {
                            picked = Some(preset);
                        }
                        ui.add_sized(
                            [SIDE + 8.0, 14.0],
                            egui::Label::new(RichText::new(&name).small().color(theme::text_dim()))
                                .truncate(),
                        );
                    });
                    if (index + 1) % COLUMNS == 0 {
                        ui.end_row();
                    }
                }
            });
        picked
    }
}
