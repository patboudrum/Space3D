//! Persistence of the per-workspace dock layouts (versioned JSON).

use std::collections::BTreeMap;

use egui_dock::DockState;
use serde::{Deserialize, Serialize};

use crate::layout_scale;
use crate::workspace::{Panel, Workspace, default_layout};

/// Version of the layout file; bump when the format changes incompatibly.
pub const LAYOUT_FORMAT_VERSION: u32 = 1;

/// Why a layout file could not be used.
#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    /// The file is not valid JSON for this schema.
    #[error("invalid layout file: {0}")]
    Parse(#[from] serde_json::Error),
    /// The file was written by an incompatible version.
    #[error("unsupported layout version {found} (expected {LAYOUT_FORMAT_VERSION})")]
    Version {
        /// Version found in the file.
        found: u32,
    },
}

#[derive(Serialize, Deserialize)]
struct LayoutFile {
    version: u32,
    active: Workspace,
    layouts: BTreeMap<Workspace, DockState<Panel>>,
    /// Text scale the split fractions were laid out for (files from before it: 1.0).
    #[serde(default = "default_text_scale")]
    text_scale: f32,
}

fn default_text_scale() -> f32 {
    1.0
}

/// The dock layout of every workspace plus the active workspace.
pub struct Layouts {
    /// Currently displayed workspace.
    pub active: Workspace,
    docks: BTreeMap<Workspace, DockState<Panel>>,
    /// Text scale the side panels are sized for (see [`crate::layout_scale`]).
    text_scale: f32,
}

impl Default for Layouts {
    fn default() -> Self {
        Self {
            active: Workspace::Model,
            docks: Workspace::ALL.map(|ws| (ws, default_layout(ws))).into(),
            text_scale: 1.0,
        }
    }
}

impl Layouts {
    /// Mutable dock state of a workspace (always present).
    pub fn dock_mut(&mut self, ws: Workspace) -> &mut DockState<Panel> {
        self.docks.entry(ws).or_insert_with(|| default_layout(ws))
    }

    /// Restores the default layout of one workspace (side panels sized for the current text).
    pub fn reset(&mut self, ws: Workspace) {
        let mut dock = default_layout(ws);
        layout_scale::scale_side_panels(&mut dock, self.text_scale);
        self.docks.insert(ws, dock);
    }

    /// Widens or narrows the side panels of every workspace for a new text scale.
    pub fn fit_text_scale(&mut self, scale: f32) {
        if !(scale.is_finite() && scale > 0.0) {
            return;
        }
        let ratio = scale / self.text_scale;
        if (ratio - 1.0).abs() > 1e-3 {
            for dock in self.docks.values_mut() {
                layout_scale::scale_side_panels(dock, ratio);
            }
        }
        self.text_scale = scale;
    }

    /// Serialises to the on-disk JSON format.
    pub fn to_json(&self) -> String {
        let file = LayoutFile {
            version: LAYOUT_FORMAT_VERSION,
            active: self.active,
            layouts: self.docks.clone(),
            text_scale: self.text_scale,
        };
        let mut value = serde_json::to_value(&file).expect("layout serialisation cannot fail");
        zero_non_finite_rects(&mut value, false);
        serde_json::to_string_pretty(&value).expect("layout serialisation cannot fail")
    }

    /// Parses the on-disk JSON format; workspaces missing from the file get their default layout.
    ///
    /// # Errors
    /// [`LayoutError`] if the text is invalid or written by an incompatible version.
    pub fn from_json(text: &str) -> Result<Self, LayoutError> {
        // Check the version first so a future format fails as "version", not as "parse".
        #[derive(Deserialize)]
        struct Probe {
            version: u32,
        }
        let probe: Probe = serde_json::from_str(text)?;
        if probe.version != LAYOUT_FORMAT_VERSION {
            return Err(LayoutError::Version {
                found: probe.version,
            });
        }
        let file: LayoutFile = serde_json::from_str(text)?;
        let mut layouts = Self {
            active: file.active,
            docks: file.layouts,
            text_scale: if file.text_scale.is_finite() && file.text_scale > 0.0 {
                file.text_scale
            } else {
                1.0
            },
        };
        for ws in Workspace::ALL {
            layouts.dock_mut(ws);
        }
        // The Composite layout saved before its preview panel existed would show no picture.
        let dock = layouts.dock_mut(Workspace::Composite);
        if !dock
            .iter_all_tabs()
            .any(|(_, p)| *p == Panel::CompositePreview)
        {
            layouts.reset(Workspace::Composite);
        }
        Ok(layouts)
    }
}

/// Dock nodes of a workspace that was never shown hold `Rect::NOTHING` (infinite bounds),
/// which JSON writes as `null` and cannot read back. These rects are recomputed by egui_dock
/// on every frame, so any number will do: replace the nulls found under `rect`/`viewport`.
fn zero_non_finite_rects(value: &mut serde_json::Value, in_rect: bool) {
    use serde_json::Value;
    match value {
        Value::Null if in_rect => *value = Value::from(0.0),
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                zero_non_finite_rects(child, in_rect || key == "rect" || key == "viewport");
            }
        }
        Value::Array(items) => {
            for child in items {
                zero_non_finite_rects(child, in_rect);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(dock: &DockState<Panel>) -> Vec<Panel> {
        dock.iter_all_tabs().map(|(_, p)| *p).collect()
    }

    #[test]
    fn a_composite_layout_saved_before_the_preview_existed_is_reset() {
        let mut old = Layouts::default();
        *old.dock_mut(Workspace::Composite) =
            DockState::new(vec![Panel::RenderPreview, Panel::NodeGraph]);
        let mut loaded = Layouts::from_json(&old.to_json()).unwrap();
        let panels = tabs(loaded.dock_mut(Workspace::Composite));
        assert!(panels.contains(&Panel::CompositePreview));
        // A layout that has it (here: a user's own arrangement) is kept as saved.
        *loaded.dock_mut(Workspace::Composite) =
            DockState::new(vec![Panel::CompositePreview, Panel::Log]);
        let mut again = Layouts::from_json(&loaded.to_json()).unwrap();
        assert_eq!(
            tabs(again.dock_mut(Workspace::Composite)),
            vec![Panel::CompositePreview, Panel::Log]
        );
    }

    #[test]
    fn default_layouts_contain_expected_panels() {
        let mut l = Layouts::default();
        assert!(tabs(l.dock_mut(Workspace::Model)).contains(&Panel::Viewport));
        assert!(tabs(l.dock_mut(Workspace::Composite)).contains(&Panel::NodeGraph));
    }

    #[test]
    fn round_trip_preserves_active_workspace_and_edits() {
        let mut l = Layouts {
            active: Workspace::Render,
            ..Layouts::default()
        };
        l.dock_mut(Workspace::Model)
            .push_to_focused_leaf(Panel::Log);
        let back = Layouts::from_json(&l.to_json()).expect("round trip");
        assert_eq!(back.active, Workspace::Render);
        let mut back = back;
        assert_eq!(
            tabs(back.dock_mut(Workspace::Model)),
            tabs(l.dock_mut(Workspace::Model))
        );
        assert_eq!(back.to_json(), l.to_json());
    }

    #[test]
    fn reset_restores_default() {
        let mut l = Layouts::default();
        let before = tabs(l.dock_mut(Workspace::Model));
        l.dock_mut(Workspace::Model)
            .push_to_focused_leaf(Panel::Log);
        l.reset(Workspace::Model);
        assert_eq!(tabs(l.dock_mut(Workspace::Model)), before);
    }

    #[test]
    fn missing_workspace_falls_back_to_default() {
        let text = r#"{"version":1,"active":"Scene","layouts":{}}"#;
        let mut l = Layouts::from_json(text).expect("lenient");
        assert_eq!(l.active, Workspace::Scene);
        assert!(!tabs(l.dock_mut(Workspace::Render)).is_empty());
    }

    #[test]
    fn bad_input_is_rejected() {
        assert!(matches!(
            Layouts::from_json(r#"{"version":99}"#),
            Err(LayoutError::Version { found: 99 })
        ));
        assert!(matches!(
            Layouts::from_json("not json"),
            Err(LayoutError::Parse(_))
        ));
    }
}
