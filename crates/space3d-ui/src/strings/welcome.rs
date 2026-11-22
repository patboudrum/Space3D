//! Texts of the welcome window and of the hints of the top bar.

use space3d_i18n::t;

/// A text of the welcome window or of the Help menu in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelcomeText {
    HelpMenu,
    Entry,
    Title,
    Intro,
    EasyTitle,
    EasyBody,
    AdvancedTitle,
    AdvancedBody,
    Tips,
    TipHover,
    TipUndo,
    TipTemplates,
    Change,
    StartEasy,
    StartAdvanced,
    SettingsHint,
    ResetLayoutHint,
    ImportHint,
    ExportHint,
    ImageHint,
    FileMenuHint,
    AddMenuHint,
    LanguageHint,
}

impl WelcomeText {
    /// Every text, for the tests.
    #[cfg(test)]
    pub const ALL: [WelcomeText; 23] = [
        WelcomeText::HelpMenu,
        WelcomeText::Entry,
        WelcomeText::Title,
        WelcomeText::Intro,
        WelcomeText::EasyTitle,
        WelcomeText::EasyBody,
        WelcomeText::AdvancedTitle,
        WelcomeText::AdvancedBody,
        WelcomeText::Tips,
        WelcomeText::TipHover,
        WelcomeText::TipUndo,
        WelcomeText::TipTemplates,
        WelcomeText::Change,
        WelcomeText::StartEasy,
        WelcomeText::StartAdvanced,
        WelcomeText::SettingsHint,
        WelcomeText::ResetLayoutHint,
        WelcomeText::ImportHint,
        WelcomeText::ExportHint,
        WelcomeText::ImageHint,
        WelcomeText::FileMenuHint,
        WelcomeText::AddMenuHint,
        WelcomeText::LanguageHint,
    ];

    /// The message key of this text.
    pub fn key(self) -> &'static str {
        match self {
            WelcomeText::HelpMenu => "welcome-help-menu",
            WelcomeText::Entry => "welcome-entry",
            WelcomeText::Title => "welcome-title",
            WelcomeText::Intro => "welcome-intro",
            WelcomeText::EasyTitle => "welcome-easy-title",
            WelcomeText::EasyBody => "welcome-easy-body",
            WelcomeText::AdvancedTitle => "welcome-advanced-title",
            WelcomeText::AdvancedBody => "welcome-advanced-body",
            WelcomeText::Tips => "welcome-tips",
            WelcomeText::TipHover => "welcome-tip-hover",
            WelcomeText::TipUndo => "welcome-tip-undo",
            WelcomeText::TipTemplates => "welcome-tip-templates",
            WelcomeText::Change => "welcome-change",
            WelcomeText::StartEasy => "welcome-start-easy",
            WelcomeText::StartAdvanced => "welcome-start-advanced",
            WelcomeText::SettingsHint => "hint-settings",
            WelcomeText::ResetLayoutHint => "hint-reset-layout",
            WelcomeText::ImportHint => "hint-import",
            WelcomeText::ExportHint => "hint-export",
            WelcomeText::ImageHint => "hint-image",
            WelcomeText::FileMenuHint => "hint-file-menu",
            WelcomeText::AddMenuHint => "hint-add-menu",
            WelcomeText::LanguageHint => "welcome-language-hint",
        }
    }
}

/// The text for `text`.
pub fn welcome(text: WelcomeText) -> String {
    t(text.key())
}
