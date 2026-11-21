//! Scene templates: a fixed catalogue of ready-made Easy scenes, each a curated choice of ship,
//! setting and variation. The catalogue is data only (headless, deterministic): the same template
//! builds the same scene on every machine, and the thumbnails shipped with the application are
//! renders of exactly these choices.

use crate::easy::{EasyAmbience, EasyChoice, EasyShip};

/// One ready-made scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    /// Stable lowercase id: the stem of the thumbnail file and of the i18n keys.
    pub id: &'static str,
    /// What [`compose`](crate::compose_easy) builds for it.
    pub choice: EasyChoice,
}

const fn template(
    id: &'static str,
    ship: EasyShip,
    ambience: EasyAmbience,
    variation: u64,
) -> Template {
    Template {
        id,
        choice: EasyChoice {
            ship,
            ambience,
            variation,
        },
    }
}

/// Every template, in the order the gallery lists them.
pub const TEMPLATES: [Template; 8] = [
    template("patrol", EasyShip::Military, EasyAmbience::BluePlanet, 0),
    template("freighter", EasyShip::Cargo, EasyAmbience::GasGiant, 0),
    template("yacht", EasyShip::Sleek, EasyAmbience::BluePlanet, 1),
    template("hunter", EasyShip::Alien, EasyAmbience::Nebula, 0),
    template("convoy", EasyShip::Cargo, EasyAmbience::IceWorld, 1),
    template("gunship", EasyShip::Military, EasyAmbience::Nebula, 1),
    template("courier", EasyShip::Sleek, EasyAmbience::GasGiant, 2),
    template("wreck", EasyShip::Alien, EasyAmbience::IceWorld, 0),
];

/// The template with this id.
pub fn template_by_id(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}
