//! Texts of the scene templates.

use space3d_i18n::{t, t_args};

/// A text of the template gallery in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateText {
    Menu,
    Title,
    Section,
    Hint,
    /// File menu entry that saves the scene as a template.
    SaveMenu,
    /// Gallery heading of the user's own templates.
    UserSection,
    /// Shown instead of them while there is none.
    UserEmpty,
    /// Button of the gallery that saves the scene as a template.
    SaveButton,
    /// Hover text of a user template.
    UserHint,
    /// Title and label of the save window.
    SaveTitle,
    SaveName,
    SaveConfirm,
    /// Confirm button when the name is taken, and the warning that goes with it.
    SaveReplace,
    SaveExists,
    /// Context menu entry and title of the deletion confirmation.
    Delete,
    DeleteTitle,
}

/// The text for `text`.
pub fn template_text(text: TemplateText) -> String {
    t(match text {
        TemplateText::Menu => "template-menu",
        TemplateText::Title => "template-title",
        TemplateText::Section => "template-section",
        TemplateText::Hint => "template-hint",
        TemplateText::SaveMenu => "template-save-menu",
        TemplateText::UserSection => "template-user-section",
        TemplateText::UserEmpty => "template-user-empty",
        TemplateText::SaveButton => "template-save-button",
        TemplateText::UserHint => "template-user-hint",
        TemplateText::SaveTitle => "template-save-title",
        TemplateText::SaveName => "template-save-name",
        TemplateText::SaveConfirm => "template-save-confirm",
        TemplateText::SaveReplace => "template-save-replace",
        TemplateText::SaveExists => "template-save-exists",
        TemplateText::Delete => "template-delete",
        TemplateText::DeleteTitle => "template-delete-title",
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

/// The user template `name` was saved (with its thumbnail or not).
pub fn template_saved(name: &str, thumbnail: bool) -> String {
    let key = if thumbnail {
        "template-saved"
    } else {
        "template-saved-no-thumbnail"
    };
    t_args(key, &[("name", name)])
}

/// The question before deleting the user template `name`.
pub fn template_delete_body(name: &str) -> String {
    t_args("template-delete-body", &[("name", name)])
}
