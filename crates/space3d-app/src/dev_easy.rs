//! Dev hook `SPACE3D_DEV_EASY=<ship>,<ambience>` (e.g. `cargo,nebula`): switches to Easy mode and
//! makes the two picks the assistant offers. With `SPACE3D_DEV_RENDER` the render is then started
//! by the assistant's button (the third click) and photographed when over.
//!
//! Dev hook `SPACE3D_DEV_GALLERY=1`: opens the template gallery window in Advanced mode.
//!
//! Dev hook `SPACE3D_DEV_PALETTE=<text>`: opens the command palette with that search typed
//! (`SPACE3D_DEV_PALETTE=` alone lists every command), and `SPACE3D_DEV_SETTINGS=1` the settings,
//! `SPACE3D_DEV_PERF=1` the performance overlay.
//!
//! Dev hook `SPACE3D_DEV_TOUR=<n>`: starts the guided tour at its step `n` (0-based; with
//! `SPACE3D_DEV_EASY` set, in Easy mode).
//!
//! Dev hook `SPACE3D_DEV_MATERIAL=<preset id>`: replaces the scene with the material sample of that
//! preset (a lit sphere), in Easy mode so that `SPACE3D_DEV_RENDER` photographs it like the other
//! thumbnails (`scripts/gen-material-thumbs.sh`).
//!
//! Dev hook `SPACE3D_DEV_SAVE_TEMPLATE=<name>`: saves the scene as a user template of that name a
//! few frames in (after `SPACE3D_DEV_TEMPLATE` has built its scene, if both are given).
//!
//! Dev hook `SPACE3D_DEV_TEMPLATE=<id>` (e.g. `patrol`): applies that scene template instead,
//! in Easy mode (`scripts/gen-template-thumbs.sh` uses it with `SPACE3D_EXPORT_IMAGE`).

use space3d_ui::{EasyAmbience, EasyShip, Shell, UiMode};

/// Frame on which the dev hook saves the user template.
const SAVE_TEMPLATE_FRAME: u64 = 5;

/// The picks asked for by the environment, and whether they were made.
#[derive(Debug, Default)]
pub struct DevEasy {
    picks: Option<(EasyShip, EasyAmbience)>,
    template: Option<String>,
    gallery: bool,
    palette: Option<String>,
    settings: bool,
    perf: bool,
    done: bool,
    save_template: Option<String>,
    material: Option<String>,
    tour: Option<usize>,
}

impl DevEasy {
    /// Reads `SPACE3D_DEV_EASY`; unknown names are ignored with a warning.
    pub fn from_env() -> Self {
        let template = std::env::var("SPACE3D_DEV_TEMPLATE").ok();
        let gallery = std::env::var_os("SPACE3D_DEV_GALLERY").is_some();
        let palette = std::env::var("SPACE3D_DEV_PALETTE").ok();
        let settings = std::env::var_os("SPACE3D_DEV_SETTINGS").is_some();
        let perf = std::env::var_os("SPACE3D_DEV_PERF").is_some();
        let save_template = std::env::var("SPACE3D_DEV_SAVE_TEMPLATE").ok();
        let material = std::env::var("SPACE3D_DEV_MATERIAL").ok();
        let tour = std::env::var("SPACE3D_DEV_TOUR")
            .ok()
            .and_then(|v| v.parse().ok());
        let Ok(value) = std::env::var("SPACE3D_DEV_EASY") else {
            return Self {
                template,
                gallery,
                palette,
                settings,
                perf,
                save_template,
                material,
                tour,
                ..Self::default()
            };
        };
        let picks = value.split_once(',').and_then(|(ship, ambience)| {
            Some((
                EasyShip::ALL.into_iter().find(|s| s.id() == ship)?,
                EasyAmbience::ALL.into_iter().find(|a| a.id() == ambience)?,
            ))
        });
        if picks.is_none() {
            tracing::warn!("SPACE3D_DEV_EASY={value}: expected <ship>,<ambience>");
        }
        Self {
            picks,
            template,
            gallery,
            palette,
            settings,
            perf,
            done: false,
            save_template,
            material,
            tour,
        }
    }

    /// Makes the picks once the first frames are drawn (the 3D view must exist to take the camera).
    pub fn pick(&mut self, shell: &mut Shell, frames: u64) {
        if self.done || frames < 2 {
            return;
        }
        if self.perf {
            self.perf = false;
            shell.close_welcome();
            shell.run_command(space3d_ui::Command::Performance);
        }
        if let Some(step) = self.tour.take() {
            shell.start_tour();
            for _ in 0..step {
                shell.tour_next();
            }
        }
        if self.palette.is_some() || self.settings {
            self.done = true;
            shell.close_welcome();
            if let Some(query) = &self.palette {
                shell.open_palette();
                shell.set_palette_query(query);
            }
            if self.settings {
                shell.run_command(space3d_ui::Command::Settings);
            }
            return;
        }
        if self.gallery
            || self.template.is_some()
            || self.picks.is_some()
            || self.material.is_some()
        {
            // The welcome window would cover what the hook is asked to show.
            shell.close_welcome();
        }
        if let Some(id) = &self.material {
            self.done = true;
            shell.set_ui_mode(UiMode::Easy);
            if !shell.apply_material_sample(id) {
                tracing::warn!("SPACE3D_DEV_MATERIAL={id}: unknown preset");
            }
        } else if self.gallery {
            self.done = true;
            shell.set_ui_mode(UiMode::Advanced);
            shell.open_template_gallery();
        } else if let Some(id) = &self.template {
            self.done = true;
            shell.set_ui_mode(UiMode::Easy);
            if !shell.apply_template(id) {
                tracing::warn!("SPACE3D_DEV_TEMPLATE={id}: unknown template");
            }
        } else if let Some((ship, ambience)) = self.picks {
            self.done = true;
            shell.set_ui_mode(UiMode::Easy);
            shell.easy_pick_ship(ship);
            shell.easy_pick_ambience(ambience);
        }
    }

    /// Saves the scene as a user template once the hook's scene is built.
    pub fn save_template(&mut self, shell: &mut Shell, frames: u64) {
        if frames >= SAVE_TEMPLATE_FRAME
            && let Some(name) = self.save_template.take()
            && !shell.save_template(&name)
        {
            tracing::warn!("SPACE3D_DEV_SAVE_TEMPLATE={name}: not a usable name");
        }
    }

    /// Starts the render as the assistant's button does; `false` if the hook is not in use.
    pub fn render(&self, shell: &mut Shell) -> bool {
        if self.picks.is_none() && self.template.is_none() && self.material.is_none() {
            return false;
        }
        shell.easy_render();
        true
    }
}
