//! Logging: `tracing` events go to standard error and to a rotated file in the log directory.

use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    sync::Mutex,
};

use tracing_subscriber::{EnvFilter, fmt, prelude::*};

/// Name of the log file inside the log directory.
const FILE_NAME: &str = "space3d.log";
/// The log is rotated to `space3d.log.1` (replacing the previous one) above this size.
const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Starts logging. Returns the log file path, or `None` if the file could not be opened
/// (logging to standard error still works; the reason is logged).
pub fn init() -> Option<PathBuf> {
    let (file, problem) = match space3d_platform::log_dir() {
        Some(dir) => match open(&dir) {
            Ok(opened) => (Some(opened), None),
            Err(err) => (None, Some(format!("{}: {err}", dir.display()))),
        },
        None => (None, Some("no log directory".to_owned())),
    };
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,wgpu=warn,naga=warn"));
    let (file_layer, path) = match file {
        Some((file, path)) => (
            Some(fmt::layer().with_ansi(false).with_writer(Mutex::new(file))),
            Some(path),
        ),
        None => (None, None),
    };
    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer())
        .with(file_layer)
        .init();
    match (&path, problem) {
        (Some(path), _) => tracing::info!("logging to {}", path.display()),
        (None, Some(problem)) => tracing::warn!("no log file ({problem}); logging to stderr only"),
        (None, None) => {}
    }
    path
}

fn open(dir: &Path) -> std::io::Result<(File, PathBuf)> {
    fs::create_dir_all(dir)?;
    let path = dir.join(FILE_NAME);
    rotate(&path);
    let file = OpenOptions::new().create(true).append(true).open(&path)?;
    Ok((file, path))
}

/// Keeps one previous log: a file above [`MAX_BYTES`] becomes `<name>.1`.
fn rotate(path: &Path) {
    if fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let mut old = path.as_os_str().to_owned();
        old.push(".1");
        let _ = fs::rename(path, old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_logs_are_appended_and_big_ones_rotated() {
        let dir = std::env::temp_dir().join(format!("space3d-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (_, path) = open(&dir).expect("opens and creates the directory");
        fs::write(&path, "x").unwrap();
        open(&dir).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "x",
            "kept and appended to"
        );

        fs::write(&path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        open(&dir).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().len(),
            0,
            "fresh file after rotation"
        );
        assert!(dir.join("space3d.log.1").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
