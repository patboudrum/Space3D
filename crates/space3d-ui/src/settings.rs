//! User settings: language and autosave (versioned JSON, written by the application).

use std::{ops::RangeInclusive, time::Duration};

use serde::{Deserialize, Serialize};
use space3d_i18n::LanguagePref;

use crate::appearance::Appearance;
use crate::keymap::Keymap;
use crate::render_settings::RenderSettings;

/// Version of the settings file; bump when the format changes incompatibly.
pub const SETTINGS_FORMAT_VERSION: u32 = 1;

/// Allowed autosave intervals, in minutes.
pub const AUTOSAVE_MINUTES: RangeInclusive<u32> = 1..=60;

/// Why a settings file could not be used.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// The file is not valid JSON for this schema.
    #[error("invalid settings file: {0}")]
    Parse(#[from] serde_json::Error),
    /// The file was written by a newer version of Space3D.
    #[error(
        "unsupported settings version {found} (this build reads up to {SETTINGS_FORMAT_VERSION})"
    )]
    Version {
        /// Version found in the file.
        found: u32,
    },
}

/// How much of the interface is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    /// All workspaces and panels.
    #[default]
    Advanced,
    /// The three-step assistant: a ship, a setting, a picture.
    Easy,
}

/// The user's preferences. Missing fields take their default, so adding a setting later does
/// not invalidate existing files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Format version of the file this was read from.
    pub version: u32,
    /// Interface language (OS language by default).
    pub language: LanguagePref,
    /// Periodically save unsaved work so a crash loses little.
    pub autosave: bool,
    /// Minutes between two autosaves.
    pub autosave_minutes: u32,
    /// Size, samples and denoising of the path-traced render.
    pub render: RenderSettings,
    /// Easy assistant or the full set of workspaces.
    pub ui_mode: UiMode,
    /// The welcome window was answered (or closed): it is not shown again by itself.
    pub onboarded: bool,
    /// Keyboard shortcuts that differ from the defaults.
    pub keymap: Keymap,
    /// Show the performance overlay (frame cost, draw calls, memory) over the 3D view.
    pub show_perf: bool,
    /// Text size and high contrast.
    pub appearance: Appearance,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_FORMAT_VERSION,
            language: LanguagePref::Auto,
            autosave: true,
            autosave_minutes: 2,
            render: RenderSettings::default(),
            ui_mode: UiMode::default(),
            onboarded: false,
            keymap: Keymap::default(),
            show_perf: false,
            appearance: Appearance::default(),
        }
    }
}

impl Settings {
    /// Time between two autosaves.
    pub fn autosave_interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.autosave_minutes) * 60)
    }

    /// Serializes to pretty JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Parses a settings file; out-of-range values are clamped, files from a newer
    /// version are refused (the caller falls back to the defaults).
    pub fn from_json(text: &str) -> Result<Settings, SettingsError> {
        let mut settings: Settings = serde_json::from_str(text)?;
        if settings.version > SETTINGS_FORMAT_VERSION {
            return Err(SettingsError::Version {
                found: settings.version,
            });
        }
        settings.version = SETTINGS_FORMAT_VERSION;
        settings.autosave_minutes = settings
            .autosave_minutes
            .clamp(*AUTOSAVE_MINUTES.start(), *AUTOSAVE_MINUTES.end());
        settings.render = settings.render.clamped();
        settings.keymap = std::mem::take(&mut settings.keymap).sanitized();
        settings.appearance = settings.appearance.clamped();
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_settings::DenoiseMode;

    #[test]
    fn round_trip_keeps_every_field() {
        let settings = Settings {
            language: LanguagePref::En,
            autosave: false,
            autosave_minutes: 10,
            render: RenderSettings {
                denoise: DenoiseMode::ATrous,
                atrous_samples: 8,
                samples: 200,
                size: [1280, 720],
                device: crate::RenderDevice::Cpu,
                oidn_device: crate::OidnDevice::Gpu,
            },
            ui_mode: UiMode::Easy,
            onboarded: true,
            show_perf: true,
            ..Settings::default()
        };
        assert_eq!(Settings::from_json(&settings.to_json()).unwrap(), settings);
        assert!(
            !Settings::from_json(r#"{"language":"fr"}"#)
                .unwrap()
                .show_perf
        );
    }

    #[test]
    fn the_mode_is_saved_and_old_files_open_in_advanced_mode() {
        let json = Settings {
            ui_mode: UiMode::Easy,
            ..Settings::default()
        }
        .to_json();
        assert!(json.contains(r#""ui_mode": "easy""#), "{json}");
        assert_eq!(Settings::from_json(&json).unwrap().ui_mode, UiMode::Easy);
        let old = Settings::from_json(r#"{"language":"fr"}"#).unwrap();
        assert_eq!(old.ui_mode, UiMode::Advanced);
        assert!(Settings::from_json(r#"{"ui_mode":"expert"}"#).is_err());
    }

    #[test]
    fn an_old_file_has_not_seen_the_welcome_yet() {
        assert!(
            !Settings::from_json(r#"{"language":"fr"}"#)
                .unwrap()
                .onboarded
        );
        assert!(
            Settings::from_json(r#"{"onboarded":true}"#)
                .unwrap()
                .onboarded
        );
    }

    #[test]
    fn missing_fields_take_defaults_and_unknown_ones_are_ignored() {
        let settings = Settings::from_json(r#"{"language":"fr","future":1}"#).unwrap();
        assert_eq!(settings.language, LanguagePref::Fr);
        assert_eq!(
            settings.autosave_minutes,
            Settings::default().autosave_minutes
        );
        assert_eq!(Settings::from_json("{}").unwrap(), Settings::default());
    }

    #[test]
    fn render_settings_are_clamped_and_default_when_missing() {
        let s = Settings::from_json(r#"{"render":{"samples":0,"denoise":"Off"}}"#).unwrap();
        assert_eq!(s.render.samples, 1);
        assert_eq!(s.render.denoise, DenoiseMode::Off);
        assert_eq!(s.render.size, RenderSettings::default().size);
    }

    #[test]
    fn interval_is_clamped_and_bad_files_are_rejected() {
        let high = Settings::from_json(r#"{"autosave_minutes":9999}"#).unwrap();
        assert_eq!(high.autosave_minutes, 60);
        let low = Settings::from_json(r#"{"autosave_minutes":0}"#).unwrap();
        assert_eq!(low.autosave_minutes, 1);
        assert!(matches!(
            Settings::from_json(r#"{"version":99}"#),
            Err(SettingsError::Version { found: 99 })
        ));
        assert!(Settings::from_json("not json").is_err());
        assert!(Settings::from_json(r#"{"language":"klingon"}"#).is_err());
    }
}
