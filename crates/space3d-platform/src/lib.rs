//! Only place for OS-specific code: GPU capability detection, paths, windowing glue.

pub mod gpu;

use std::path::PathBuf;

pub use gpu::GpuCapabilities;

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
