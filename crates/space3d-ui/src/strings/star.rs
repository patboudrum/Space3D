//! Texts of stars and of the Star section of the Properties panel.

use space3d_core::StarKind;
use space3d_i18n::t;

/// A Star-section text in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarText {
    Title,
    Hint,
    Seed,
    SeedHint,
    Reroll,
    RerollHint,
    Temperature,
    TemperatureHint,
    Intensity,
    IntensityHint,
    Granulation,
    GranulationHint,
    Corona,
    CoronaHint,
    FlareTitle,
    Flare,
    FlareHint,
    Ghosts,
    GhostsHint,
    Streaks,
    StreaksHint,
    StreakLength,
    Halo,
    HaloHint,
    Dispersion,
    DispersionHint,
}

/// The text for `text`.
pub fn star(text: StarText) -> String {
    t(match text {
        StarText::Title => "star-title",
        StarText::Hint => "star-hint",
        StarText::Seed => "star-seed",
        StarText::SeedHint => "star-seed-hint",
        StarText::Reroll => "star-reroll",
        StarText::RerollHint => "star-reroll-hint",
        StarText::Temperature => "star-temperature",
        StarText::TemperatureHint => "star-temperature-hint",
        StarText::Intensity => "star-intensity",
        StarText::IntensityHint => "star-intensity-hint",
        StarText::Granulation => "star-granulation",
        StarText::GranulationHint => "star-granulation-hint",
        StarText::Corona => "star-corona",
        StarText::CoronaHint => "star-corona-hint",
        StarText::FlareTitle => "star-flare-title",
        StarText::Flare => "star-flare",
        StarText::FlareHint => "star-flare-hint",
        StarText::Ghosts => "star-ghosts",
        StarText::GhostsHint => "star-ghosts-hint",
        StarText::Streaks => "star-streaks",
        StarText::StreaksHint => "star-streaks-hint",
        StarText::StreakLength => "star-streak-length",
        StarText::Halo => "star-halo",
        StarText::HaloHint => "star-halo-hint",
        StarText::Dispersion => "star-dispersion",
        StarText::DispersionHint => "star-dispersion-hint",
    })
}

/// Menu entry and default node name of a ready-made star.
pub fn star_kind_name(kind: StarKind) -> String {
    t(&format!("star-kind-{}", kind.id()))
}
