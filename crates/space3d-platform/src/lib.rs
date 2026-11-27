//! Only place for OS-specific code: GPU capability detection, paths, windowing glue.

pub mod dialog;
pub use raw_window_handle;
pub mod gpu;
pub mod system_theme;
pub mod window_identity;

use std::path::PathBuf;

pub use gpu::{GpuCapabilities, optional_features};
pub use system_theme::SystemTheme;
pub use window_identity::{APP_ID, with_app_id};

/// Environment variable overriding the user configuration directory (tests, screenshots).
pub const CONFIG_DIR_ENV: &str = "SPACE3D_CONFIG_DIR";

/// Directory where Space3D stores user settings and UI layouts.
///
/// `$SPACE3D_CONFIG_DIR` wins; otherwise the per-OS standard location
/// (`~/.config/space3d` on Linux, `%APPDATA%\Space3D` on Windows). `None` if no home
/// directory can be determined.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(CONFIG_DIR_ENV).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    directories::ProjectDirs::from("", "", "Space3D").map(|d| d.config_dir().to_path_buf())
}

/// Environment variable overriding the default projects directory (tests, screenshots).
pub const PROJECTS_DIR_ENV: &str = "SPACE3D_PROJECTS_DIR";

/// Default directory proposed for saving and opening projects: `Documents/Space3D`.
///
/// `$SPACE3D_PROJECTS_DIR` wins. `None` if the user's documents folder cannot be determined.
pub fn projects_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(PROJECTS_DIR_ENV).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    directories::UserDirs::new().and_then(|d| d.document_dir().map(|docs| docs.join("Space3D")))
}

/// Environment variable overriding the log directory (tests, screenshots).
pub const LOG_DIR_ENV: &str = "SPACE3D_LOG_DIR";

/// Directory holding the log file: `$SPACE3D_LOG_DIR`, else the per-OS state directory
/// (`~/.local/state/Space3D` on Linux), else `<local data>/Space3D/logs` (Windows:
/// `%LOCALAPPDATA%\Space3D\logs`).
pub fn log_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(LOG_DIR_ENV).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let dirs = directories::ProjectDirs::from("", "", "Space3D")?;
    Some(
        dirs.state_dir()
            .map_or_else(|| dirs.data_local_dir().join("logs"), PathBuf::from),
    )
}
