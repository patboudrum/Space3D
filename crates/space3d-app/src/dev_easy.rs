//! Dev hook `SPACE3D_DEV_EASY=<ship>,<ambience>` (e.g. `cargo,nebula`): switches to Easy mode and
//! makes the two picks the assistant offers. With `SPACE3D_DEV_RENDER` the render is then started
//! by the assistant's button (the third click) and photographed when over.

use space3d_ui::{EasyAmbience, EasyShip, Shell, UiMode};

/// The picks asked for by the environment, and whether they were made.
#[derive(Debug, Default)]
pub struct DevEasy {
    picks: Option<(EasyShip, EasyAmbience)>,
    done: bool,
}

impl DevEasy {
    /// Reads `SPACE3D_DEV_EASY`; unknown names are ignored with a warning.
    pub fn from_env() -> Self {
        let Ok(value) = std::env::var("SPACE3D_DEV_EASY") else {
            return Self::default();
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
        Self { picks, done: false }
    }

    /// Makes the picks once the first frames are drawn (the 3D view must exist to take the camera).
    pub fn pick(&mut self, shell: &mut Shell, frames: u64) {
        let Some((ship, ambience)) = self.picks else {
            return;
        };
        if !self.done && frames >= 2 {
            self.done = true;
            shell.set_ui_mode(UiMode::Easy);
            shell.easy_pick_ship(ship);
            shell.easy_pick_ambience(ambience);
        }
    }

    /// Starts the render as the assistant's button does; `false` if the hook is not in use.
    pub fn render(&self, shell: &mut Shell) -> bool {
        if self.picks.is_none() {
            return false;
        }
        shell.easy_render();
        true
    }
}
