//! Reads and writes the settings file in the user configuration directory.

use std::path::PathBuf;

use space3d_ui::Settings;

use crate::fsutil::atomic_write;

const FILE_NAME: &str = "settings.json";

fn path() -> Option<PathBuf> {
    space3d_platform::config_dir().map(|d| d.join(FILE_NAME))
}

/// Loads the settings; falls back to the defaults (and logs why) on any problem.
pub fn load() -> Settings {
    let Some(path) = path() else {
        tracing::warn!("no configuration directory: using default settings");
        return Settings::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => Settings::from_json(&text).unwrap_or_else(|err| {
            tracing::warn!("{}: {err}; using default settings", path.display());
            Settings::default()
        }),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(err) => {
            tracing::warn!(
                "cannot read {}: {err}; using default settings",
                path.display()
            );
            Settings::default()
        }
    }
}

/// Saves the settings atomically. Returns `false` (and logs) on failure.
pub fn save(settings: &Settings) -> bool {
    let Some(path) = path() else {
        return false;
    };
    match atomic_write(&path, &settings.to_json()) {
        Ok(()) => true,
        Err(err) => {
            tracing::error!("cannot save settings to {}: {err}", path.display());
            false
        }
    }
}
