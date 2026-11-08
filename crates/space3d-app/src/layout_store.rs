//! Reads and writes the dock layouts file in the user configuration directory.

use std::path::PathBuf;

use space3d_ui::Layouts;

const FILE_NAME: &str = "layouts.json";

fn path() -> Option<PathBuf> {
    space3d_platform::config_dir().map(|d| d.join(FILE_NAME))
}

/// Loads the saved layouts; falls back to the defaults (and logs why) on any problem.
pub fn load() -> Layouts {
    let Some(path) = path() else {
        tracing::warn!("no configuration directory: using default layouts");
        return Layouts::default();
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Layouts::default(),
        Err(err) => {
            tracing::warn!(
                "cannot read {}: {err}; using default layouts",
                path.display()
            );
            return Layouts::default();
        }
    };
    match Layouts::from_json(&text) {
        Ok(layouts) => {
            tracing::info!("layouts loaded from {}", path.display());
            layouts
        }
        Err(err) => {
            tracing::warn!("{}: {err}; using default layouts", path.display());
            Layouts::default()
        }
    }
}

/// Saves the layouts atomically (temp file + rename). Returns `false` (and logs) on failure.
pub fn save(json: &str) -> bool {
    let Some(path) = path() else {
        return false;
    };
    let result = (|| {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, &path)
    })();
    match result {
        Ok(()) => true,
        Err(err) => {
            tracing::error!("cannot save layouts to {}: {err}", path.display());
            false
        }
    }
}
