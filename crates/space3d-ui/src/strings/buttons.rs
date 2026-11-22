//! Tooltips of the dialog buttons and of a few toolbar buttons.

use space3d_i18n::t;

/// Which dialog button a tooltip is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonHint {
    Cancel,
    Close,
    Open,
    Import,
    Save,
    Replace,
    Export,
    LoadImage,
    Browse,
    ExportImage,
    Delete,
    StartRender,
    CancelRender,
    Help,
    CompositeAdd,
    BooleanApply,
    Autosave,
}

impl ButtonHint {
    /// Every hint, for the tests.
    #[cfg(test)]
    pub const ALL: [ButtonHint; 17] = [
        ButtonHint::Cancel,
        ButtonHint::Close,
        ButtonHint::Open,
        ButtonHint::Import,
        ButtonHint::Save,
        ButtonHint::Replace,
        ButtonHint::Export,
        ButtonHint::LoadImage,
        ButtonHint::Browse,
        ButtonHint::ExportImage,
        ButtonHint::Delete,
        ButtonHint::StartRender,
        ButtonHint::CancelRender,
        ButtonHint::Help,
        ButtonHint::CompositeAdd,
        ButtonHint::BooleanApply,
        ButtonHint::Autosave,
    ];

    /// The message key of this hint.
    pub fn key(self) -> &'static str {
        match self {
            ButtonHint::Cancel => "button-cancel-hint",
            ButtonHint::Close => "button-close-hint",
            ButtonHint::Open => "button-open-hint",
            ButtonHint::Import => "button-import-hint",
            ButtonHint::Save => "button-save-hint",
            ButtonHint::Replace => "button-replace-hint",
            ButtonHint::Export => "button-export-hint",
            ButtonHint::LoadImage => "button-load-image-hint",
            ButtonHint::Browse => "button-browse-hint",
            ButtonHint::ExportImage => "image-export-button-hint",
            ButtonHint::Delete => "delete-hint",
            ButtonHint::StartRender => "render-start-hint",
            ButtonHint::CancelRender => "render-cancel-hint",
            ButtonHint::Help => "welcome-help-hint",
            ButtonHint::CompositeAdd => "composite-add-hint",
            ButtonHint::BooleanApply => "props-boolean-apply-hint",
            ButtonHint::Autosave => "settings-autosave-hint",
        }
    }
}

/// The tooltip text for `hint`.
pub fn button_hint(hint: ButtonHint) -> String {
    t(hint.key())
}

#[cfg(test)]
mod tests {
    use super::*;
    use space3d_i18n::{Language, set_language};

    #[test]
    fn every_button_hint_exists_in_both_languages_and_differs() {
        let mut all = Vec::new();
        for language in [Language::Fr, Language::En] {
            set_language(language);
            let texts: Vec<String> = ButtonHint::ALL.into_iter().map(button_hint).collect();
            for (hint, text) in ButtonHint::ALL.iter().zip(&texts) {
                assert!(!text.trim().is_empty(), "{language:?} {hint:?}");
                assert_ne!(text, hint.key(), "{language:?} {hint:?} is missing");
            }
            all.push(texts);
        }
        set_language(Language::Fr);
        for ((fr, en), hint) in all[0].iter().zip(&all[1]).zip(ButtonHint::ALL) {
            assert_ne!(fr, en, "{hint:?}");
        }
    }
}
