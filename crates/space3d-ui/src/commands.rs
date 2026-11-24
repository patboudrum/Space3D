//! The commands of the application: what the command palette lists and what shortcuts trigger.
//!
//! A command has a stable id (what the settings file stores), a label (a message key
//! `cmd-<id>`) and a default shortcut. Doing the command is the shell's job
//! (`Shell::run_command`); this module is only the registry.

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::workspace::Workspace;

/// Something the user can ask for from the palette or a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Command {
    /// Undo the last edit.
    Undo,
    /// Redo the last undone edit.
    Redo,
    /// New project.
    New,
    /// Open a project.
    Open,
    /// Save the project.
    Save,
    /// Save the project under another name.
    SaveAs,
    /// Import a 3D model.
    Import,
    /// Export the scene as a 3D model.
    Export,
    /// Save the image of the view.
    ExportImage,
    /// Open the scene template gallery.
    Templates,
    /// Start the path-traced render.
    RenderImage,
    /// Remove the selected object.
    DeleteSelection,
    /// Switch between Easy and Advanced mode.
    SwitchMode,
    /// Put the panels of the current workspace back in place.
    ResetLayout,
    /// Show a workspace.
    Workspace(Workspace),
    /// Open the settings window.
    Settings,
    /// Open the welcome window.
    Welcome,
    /// Open the command palette.
    Palette,
    /// Show or hide the performance overlay of the 3D view.
    Performance,
    /// Show the list of keyboard shortcuts.
    Shortcuts,
    /// Give the keyboard focus to the 3D view (a keyboard shortcut to it, instead of many Tab).
    FocusViewport,
    /// 3D view: the Move gizmo.
    ToolMove,
    /// 3D view: the Rotate gizmo.
    ToolRotate,
    /// 3D view: the Scale gizmo.
    ToolScale,
    /// 3D view: click selects whole objects.
    ModeObject,
    /// 3D view: click selects faces.
    ModeFace,
    /// 3D view: click selects edges.
    ModeEdge,
    /// 3D view: click selects vertices.
    ModeVertex,
    /// 3D view: select the next object of the hierarchy (after the last, nothing is selected).
    SelectNext,
    /// 3D view: select the previous object of the hierarchy.
    SelectPrevious,
    /// 3D view: start the extrude operator.
    Extrude,
    /// 3D view: start the inset operator.
    Inset,
    /// 3D view: start the bevel operator.
    Bevel,
}

/// Where a shortcut is listened to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Anywhere in the application, so it needs Ctrl or Alt (or a function key): a plain key
    /// belongs to the text field that has the keyboard.
    Global,
    /// Only while the pointer is over the 3D view and no text field is active: a plain key is fine.
    Viewport,
}

impl Command {
    /// Every command, in the order the palette lists them without a search.
    pub const ALL: [Command; 36] = [
        Command::New,
        Command::Open,
        Command::Save,
        Command::SaveAs,
        Command::Import,
        Command::Export,
        Command::ExportImage,
        Command::Templates,
        Command::Undo,
        Command::Redo,
        Command::DeleteSelection,
        Command::RenderImage,
        Command::Workspace(Workspace::Model),
        Command::Workspace(Workspace::Scene),
        Command::Workspace(Workspace::Render),
        Command::Workspace(Workspace::Composite),
        Command::ResetLayout,
        Command::SwitchMode,
        Command::Settings,
        Command::Welcome,
        Command::Palette,
        Command::Performance,
        Command::Shortcuts,
        Command::FocusViewport,
        Command::ToolMove,
        Command::ToolRotate,
        Command::ToolScale,
        Command::ModeObject,
        Command::ModeFace,
        Command::ModeEdge,
        Command::ModeVertex,
        Command::SelectNext,
        Command::SelectPrevious,
        Command::Extrude,
        Command::Inset,
        Command::Bevel,
    ];

    /// The stable name stored in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Command::Undo => "undo",
            Command::Redo => "redo",
            Command::New => "new",
            Command::Open => "open",
            Command::Save => "save",
            Command::SaveAs => "save-as",
            Command::Import => "import",
            Command::Export => "export",
            Command::ExportImage => "export-image",
            Command::Templates => "templates",
            Command::RenderImage => "render",
            Command::DeleteSelection => "delete",
            Command::SwitchMode => "switch-mode",
            Command::ResetLayout => "reset-layout",
            Command::Workspace(Workspace::Model) => "workspace-model",
            Command::Workspace(Workspace::Scene) => "workspace-scene",
            Command::Workspace(Workspace::Render) => "workspace-render",
            Command::Workspace(Workspace::Composite) => "workspace-composite",
            Command::Settings => "settings",
            Command::Welcome => "welcome",
            Command::Palette => "palette",
            Command::Performance => "performance",
            Command::Shortcuts => "shortcuts",
            Command::FocusViewport => "focus-viewport",
            Command::ToolMove => "tool-move",
            Command::ToolRotate => "tool-rotate",
            Command::ToolScale => "tool-scale",
            Command::ModeObject => "mode-object",
            Command::ModeFace => "mode-face",
            Command::ModeEdge => "mode-edge",
            Command::ModeVertex => "mode-vertex",
            Command::SelectNext => "select-next",
            Command::SelectPrevious => "select-previous",
            Command::Extrude => "extrude",
            Command::Inset => "inset",
            Command::Bevel => "bevel",
        }
    }

    /// The command stored under `id`.
    pub fn from_id(id: &str) -> Option<Command> {
        Command::ALL.into_iter().find(|c| c.id() == id)
    }

    /// The message key of the label.
    pub fn label_key(self) -> String {
        format!("cmd-{}", self.id())
    }

    /// The shortcut the command has until the user changes it.
    pub fn default_shortcut(self) -> Option<KeyboardShortcut> {
        let ctrl = |key| Some(KeyboardShortcut::new(Modifiers::COMMAND, key));
        let plain = |key| Some(KeyboardShortcut::new(Modifiers::NONE, key));
        match self {
            Command::Undo => ctrl(Key::Z),
            Command::Redo => ctrl(Key::Y),
            Command::New => ctrl(Key::N),
            Command::Open => ctrl(Key::O),
            Command::Save => ctrl(Key::S),
            Command::SaveAs => Some(KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::S,
            )),
            Command::RenderImage => Some(KeyboardShortcut::new(Modifiers::NONE, Key::F12)),
            Command::Workspace(Workspace::Model) => ctrl(Key::Num1),
            Command::Workspace(Workspace::Scene) => ctrl(Key::Num2),
            Command::Workspace(Workspace::Render) => ctrl(Key::Num3),
            Command::Workspace(Workspace::Composite) => ctrl(Key::Num4),
            Command::Settings => ctrl(Key::Comma),
            Command::Palette => ctrl(Key::K),
            Command::Shortcuts => Some(KeyboardShortcut::new(Modifiers::NONE, Key::F1)),
            Command::ToolMove => plain(Key::W),
            Command::ToolRotate => plain(Key::E),
            Command::ToolScale => plain(Key::R),
            Command::ModeObject => plain(Key::Num1),
            Command::ModeFace => plain(Key::Num2),
            Command::ModeEdge => plain(Key::Num3),
            Command::ModeVertex => plain(Key::Num4),
            Command::SelectNext => plain(Key::N),
            Command::SelectPrevious => Some(KeyboardShortcut::new(Modifiers::SHIFT, Key::N)),
            Command::DeleteSelection => plain(Key::Delete),
            Command::Extrude => Some(KeyboardShortcut::new(Modifiers::SHIFT, Key::E)),
            Command::Inset => plain(Key::I),
            Command::Bevel => plain(Key::B),
            _ => None,
        }
    }

    /// Where the shortcut of the command is listened to.
    pub fn scope(self) -> Scope {
        match self {
            Command::ToolMove
            | Command::ToolRotate
            | Command::ToolScale
            | Command::ModeObject
            | Command::ModeFace
            | Command::ModeEdge
            | Command::ModeVertex
            | Command::SelectNext
            | Command::SelectPrevious
            | Command::DeleteSelection
            | Command::Extrude
            | Command::Inset
            | Command::Bevel => Scope::Viewport,
            _ => Scope::Global,
        }
    }

    /// Whether the shortcut still works while a text field has the keyboard (the others would
    /// steal Ctrl+Z from a field being edited).
    pub fn works_in_text_field(self) -> bool {
        matches!(
            self,
            Command::Workspace(_) | Command::Palette | Command::RenderImage | Command::Shortcuts
        )
    }
}

/// Lower-case `text` and strip the accents of French, so that "etat" finds "État".
fn fold(text: &str) -> Vec<char> {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

/// How well `query` matches `text` (`None` = not at all; higher is better). An empty query
/// matches everything equally. A run of the query inside the text beats letters found in order
/// but scattered, and an early or short match beats a late or long one.
pub fn match_score(query: &str, text: &str) -> Option<i32> {
    let (query, text) = (fold(query.trim()), fold(text));
    if query.is_empty() {
        return Some(0);
    }
    if let Some(pos) = text.windows(query.len()).position(|w| w == query) {
        let word_start = pos == 0 || text[pos - 1] == ' ';
        let start_bonus = if word_start { 200 } else { 0 };
        return Some(1000 + start_bonus - pos as i32 * 2 - text.len() as i32);
    }
    let mut score = 0;
    let mut from = 0;
    let mut previous = None;
    for wanted in query {
        let at = from + text.get(from..)?.iter().position(|&c| c == wanted)?;
        score += if previous == Some(at.wrapping_sub(1)) {
            10
        } else {
            1
        };
        previous = Some(at);
        from = at + 1;
    }
    Some(score)
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
