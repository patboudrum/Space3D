//! Scene templates: a fixed catalogue of ready-made Easy scenes, each a curated choice of ship,
//! setting and variation. The catalogue is data only (headless, deterministic): the same template
//! builds the same scene on every machine, and the thumbnails shipped with the application are
//! renders of exactly these choices.

use crate::city_scene::{CityChoice, CityStyle};
use crate::desert_scene::DesertChoice;
use crate::easy::{EasyAmbience, EasyChoice, EasyShip};
use crate::station_scene::{StationChoice, StationStyle};

/// What a template builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateScene {
    /// A ship above a world: what [`compose_easy`](crate::compose_easy) builds.
    Ship(EasyChoice),
    /// A city with a ship hovering over it: what [`compose_city`](crate::compose_city) builds.
    City(CityChoice),
    /// A station or a wreck with a ship beside it: what
    /// [`compose_station`](crate::compose_station) builds.
    Station(StationChoice),
    /// A mega-vessel over a desert under two moons: what
    /// [`compose_desert`](crate::compose_desert) builds.
    Desert(DesertChoice),
}

/// One ready-made scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    /// Stable lowercase id: the stem of the thumbnail file and of the i18n keys.
    pub id: &'static str,
    /// What it builds.
    pub scene: TemplateScene,
}

const fn template(
    id: &'static str,
    ship: EasyShip,
    ambience: EasyAmbience,
    variation: u64,
) -> Template {
    Template {
        id,
        scene: TemplateScene::Ship(EasyChoice {
            ship,
            ambience,
            variation,
        }),
    }
}

const fn city(id: &'static str, style: CityStyle, variation: u64) -> Template {
    Template {
        id,
        scene: TemplateScene::City(CityChoice { style, variation }),
    }
}

const fn station(id: &'static str, style: StationStyle, variation: u64) -> Template {
    Template {
        id,
        scene: TemplateScene::Station(StationChoice { style, variation }),
    }
}

const fn desert(id: &'static str, variation: u64) -> Template {
    Template {
        id,
        scene: TemplateScene::Desert(DesertChoice { variation }),
    }
}

/// Every template, in the order the gallery lists them.
pub const TEMPLATES: [Template; 17] = [
    template("patrol", EasyShip::Military, EasyAmbience::BluePlanet, 0),
    template("freighter", EasyShip::Cargo, EasyAmbience::GasGiant, 0),
    template("yacht", EasyShip::Sleek, EasyAmbience::BluePlanet, 1),
    template("hunter", EasyShip::Alien, EasyAmbience::Nebula, 0),
    template("convoy", EasyShip::Cargo, EasyAmbience::IceWorld, 1),
    template("gunship", EasyShip::Military, EasyAmbience::Nebula, 1),
    template("courier", EasyShip::Sleek, EasyAmbience::GasGiant, 2),
    template("wreck", EasyShip::Alien, EasyAmbience::IceWorld, 0),
    city("megalopolis", CityStyle::Sunset, 0),
    city("neon-night", CityStyle::Neon, 0),
    city("outpost", CityStyle::Outpost, 0),
    city("gas-giant-city", CityStyle::GasGiantSky, 0),
    station("orbital-wheel", StationStyle::Orbital, 0),
    station("gas-giant-truss", StationStyle::Truss, 0),
    station("nebula-hub", StationStyle::Hub, 0),
    station("derelict", StationStyle::Derelict, 0),
    desert("desert-megaship", 0),
];

/// The template with this id.
pub fn template_by_id(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

/// Longest file stem of a user template, in characters.
pub const MAX_TEMPLATE_STEM: usize = 60;

/// Names Windows keeps for devices: not usable as a file stem, whatever the extension.
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The file stem a user template called `name` is saved under, or `None` if nothing usable is
/// left of the name. The same on every system: characters that some system forbids in a file
/// name (and control characters) become `-`, runs of spaces and dashes collapse, the ends are
/// trimmed (no leading or trailing dot or space either), the length is bounded, and a reserved
/// device name gets a `_`. Letters with accents are kept.
pub fn template_stem(name: &str) -> Option<String> {
    let mut stem = String::new();
    for c in name.trim().chars() {
        let c = match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        };
        let blank = c == ' ' || c == '-';
        if !(blank && stem.ends_with([' ', '-'])) {
            stem.push(c);
        }
    }
    let stem: String = stem.chars().take(MAX_TEMPLATE_STEM).collect();
    let stem = stem.trim_matches([' ', '-', '.']);
    if stem.is_empty() {
        return None;
    }
    let reserved = RESERVED.iter().any(|r| {
        stem.split('.')
            .next()
            .is_some_and(|b| b.eq_ignore_ascii_case(r))
    });
    Some(if reserved {
        format!("{stem}_")
    } else {
        stem.to_owned()
    })
}
