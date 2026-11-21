//! Native file pickers (open / save) through `rfd` (ADR-0160).
//!
//! The dialog is built on the caller's thread (so it can name its parent window), then waited
//! for on a worker thread: the interface never blocks. The caller polls the returned channel.
//! On Linux `rfd` talks to the `xdg-desktop-portal` (no GTK); on Windows it uses the system
//! dialogs.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

/// An answer faster than this that picked nothing is not a user cancelling: no dialog could be
/// shown (no portal, no desktop service).
const UNAVAILABLE_BELOW: Duration = Duration::from_millis(300);

/// Environment variable turning the native pickers off when set to `0` (headless runs, tests,
/// screenshots): the application then uses its own path window.
pub const NATIVE_DIALOGS_ENV: &str = "SPACE3D_NATIVE_DIALOGS";

/// Whether the native pickers are wanted: yes, unless `$SPACE3D_NATIVE_DIALOGS` is `0`.
pub fn native_dialogs_enabled() -> bool {
    enabled_by(std::env::var_os(NATIVE_DIALOGS_ENV).as_deref())
}

fn enabled_by(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_none_or(|v| v != "0")
}

/// A group of file extensions shown under one name in the dialog's type list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFilter {
    /// Name shown to the user (already translated).
    pub name: String,
    /// Extensions without the dot (`"glb"`), lower case.
    pub extensions: Vec<String>,
}

/// What kind of file the user picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    /// An existing file.
    Open,
    /// A file to write (the system asks before replacing one).
    Save,
}

/// Everything a native dialog needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickSpec {
    /// Open or save.
    pub kind: PickKind,
    /// Dialog title (already translated).
    pub title: String,
    /// Folder shown first, if known.
    pub directory: Option<PathBuf>,
    /// File name proposed (save).
    pub file_name: Option<String>,
    /// File type groups; the first one is selected.
    pub filters: Vec<FileFilter>,
}

/// How a native dialog ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickOutcome {
    /// The user chose this path.
    Picked(PathBuf),
    /// The user closed the dialog without choosing.
    Cancelled,
    /// No dialog could be shown (no desktop portal / service): use the built-in one.
    Unavailable,
}

/// Classifies the end of a dialog: nothing picked after a very short time means none appeared.
pub fn classify(picked: Option<PathBuf>, elapsed: Duration) -> PickOutcome {
    match picked {
        Some(path) => PickOutcome::Picked(path),
        None if elapsed < UNAVAILABLE_BELOW => PickOutcome::Unavailable,
        None => PickOutcome::Cancelled,
    }
}

/// Opens the dialog and returns the channel its outcome arrives on (exactly one message).
///
/// `parent` is the application window (modality and placement); pass `None` if there is none.
/// Fails only if the worker thread cannot start.
pub fn pick<W>(spec: &PickSpec, parent: Option<&W>) -> io::Result<Receiver<PickOutcome>>
where
    W: HasWindowHandle + HasDisplayHandle + ?Sized,
{
    let mut dialog = rfd::AsyncFileDialog::new().set_title(spec.title.as_str());
    for filter in &spec.filters {
        dialog = dialog.add_filter(filter.name.as_str(), &filter.extensions);
    }
    if let Some(dir) = spec.directory.as_ref().filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    if let Some(name) = &spec.file_name {
        dialog = dialog.set_file_name(name.as_str());
    }
    if let Some(parent) = parent {
        dialog = dialog.set_parent(parent);
    }
    match spec.kind {
        PickKind::Open => wait(dialog.pick_file()),
        PickKind::Save => wait(dialog.save_file()),
    }
}

/// Waits for the dialog on a worker thread and reports how it ended.
fn wait(
    future: impl Future<Output = Option<rfd::FileHandle>> + Send + 'static,
) -> io::Result<Receiver<PickOutcome>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("file-dialog".into())
        .spawn(move || {
            let started = Instant::now();
            let picked = pollster::block_on(future).map(|handle| handle.path().to_path_buf());
            // The receiver is gone when the application closed: nobody to tell.
            let _ = sender.send(classify(picked, started.elapsed()));
        })?;
    Ok(receiver)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_zero_turns_the_pickers_off() {
        use std::ffi::OsStr;
        assert!(enabled_by(None));
        assert!(enabled_by(Some(OsStr::new("1"))));
        assert!(enabled_by(Some(OsStr::new(""))));
        assert!(!enabled_by(Some(OsStr::new("0"))));
    }

    #[test]
    fn a_path_is_always_picked() {
        let path = PathBuf::from("/tmp/a.space3d");
        assert_eq!(
            classify(Some(path.clone()), Duration::ZERO),
            PickOutcome::Picked(path)
        );
    }

    #[test]
    fn nothing_after_a_blink_means_no_dialog_appeared() {
        assert_eq!(
            classify(None, Duration::from_millis(50)),
            PickOutcome::Unavailable
        );
        assert_eq!(
            classify(None, UNAVAILABLE_BELOW),
            PickOutcome::Cancelled,
            "the threshold itself is a human decision"
        );
        assert_eq!(
            classify(None, Duration::from_secs(5)),
            PickOutcome::Cancelled
        );
    }
}
