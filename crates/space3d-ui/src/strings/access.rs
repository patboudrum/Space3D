//! Texts of the accessibility settings.

use space3d_i18n::{t, t_args};

/// A text of the accessibility settings in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessText {
    Section,
    TextSize,
    TextSizeHint,
    HighContrast,
    HighContrastHint,
    LightTheme,
    LightThemeHint,
    FollowSystem,
    FollowSystemHint,
    Reset,
}

impl AccessText {
    /// Every text, for the tests.
    #[cfg(test)]
    pub const ALL: [AccessText; 10] = [
        AccessText::Section,
        AccessText::TextSize,
        AccessText::TextSizeHint,
        AccessText::HighContrast,
        AccessText::HighContrastHint,
        AccessText::LightTheme,
        AccessText::LightThemeHint,
        AccessText::FollowSystem,
        AccessText::FollowSystemHint,
        AccessText::Reset,
    ];

    /// The message key of this text.
    pub fn key(self) -> &'static str {
        match self {
            AccessText::Section => "access-section",
            AccessText::TextSize => "access-text-size",
            AccessText::TextSizeHint => "access-text-size-hint",
            AccessText::HighContrast => "access-high-contrast",
            AccessText::HighContrastHint => "access-high-contrast-hint",
            AccessText::LightTheme => "access-light-theme",
            AccessText::LightThemeHint => "access-light-theme-hint",
            AccessText::FollowSystem => "access-follow-system",
            AccessText::FollowSystemHint => "access-follow-system-hint",
            AccessText::Reset => "access-reset",
        }
    }
}

/// The text for `text`.
pub fn access(text: AccessText) -> String {
    t(text.key())
}

/// `125 %`, the label of the text size slider.
pub fn text_size_value(percent: u32) -> String {
    t_args(
        "access-text-size-value",
        &[("percent", &percent.to_string())],
    )
}
