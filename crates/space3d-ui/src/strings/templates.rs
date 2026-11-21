//! Texts of the scene templates.

use space3d_i18n::t;

/// A text of the template gallery in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateText {
    Menu,
    Title,
    Section,
    Hint,
}

/// The text for `text`.
pub fn template_text(text: TemplateText) -> String {
    t(match text {
        TemplateText::Menu => "template-menu",
        TemplateText::Title => "template-title",
        TemplateText::Section => "template-section",
        TemplateText::Hint => "template-hint",
    })
}

/// Name of the template `id`.
pub fn template_name(id: &str) -> String {
    t(&format!("template-{id}"))
}

/// One-line description of the template `id`.
pub fn template_hint(id: &str) -> String {
    t(&format!("template-{id}-hint"))
}
