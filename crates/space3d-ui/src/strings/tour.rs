//! Texts of the guided tour.

use space3d_i18n::{t, t_args};

/// A fixed text of the tour (the steps have their own, see [`tour_step`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TourText {
    Entry,
    Start,
    Previous,
    Next,
    Finish,
    Skip,
    StartHint,
    PreviousHint,
    NextHint,
    FinishHint,
    SkipHint,
}

impl TourText {
    /// Every text, for the tests.
    #[cfg(test)]
    pub const ALL: [TourText; 11] = [
        TourText::Entry,
        TourText::Start,
        TourText::Previous,
        TourText::Next,
        TourText::Finish,
        TourText::Skip,
        TourText::StartHint,
        TourText::PreviousHint,
        TourText::NextHint,
        TourText::FinishHint,
        TourText::SkipHint,
    ];

    /// The message key of this text.
    pub fn key(self) -> &'static str {
        match self {
            TourText::Entry => "tour-entry",
            TourText::Start => "tour-start",
            TourText::Previous => "tour-previous",
            TourText::Next => "tour-next",
            TourText::Finish => "tour-finish",
            TourText::Skip => "tour-skip",
            TourText::StartHint => "tour-start-hint",
            TourText::PreviousHint => "tour-previous-hint",
            TourText::NextHint => "tour-next-hint",
            TourText::FinishHint => "tour-finish-hint",
            TourText::SkipHint => "tour-skip-hint",
        }
    }
}

/// The text for `text`.
pub fn tour(text: TourText) -> String {
    t(text.key())
}

/// Title and body of the step called `slug`.
pub fn tour_step(slug: &str) -> (String, String) {
    (
        t(&format!("tour-{slug}-title")),
        t(&format!("tour-{slug}-body")),
    )
}

/// "Step n of total".
pub fn tour_progress(n: usize, total: usize) -> String {
    t_args(
        "tour-progress",
        &[("n", &n.to_string()), ("total", &total.to_string())],
    )
}
