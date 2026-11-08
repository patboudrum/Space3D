//! Crash-safe autosave: unsaved work is written periodically to a recovery file, offered back
//! at the next start, and deleted as soon as the work is saved or deliberately discarded.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use space3d_io::{load_project, save_project};
use space3d_ui::Shell;

/// File name of the recovery copy, inside the configuration directory.
const FILE_NAME: &str = "autosave.space3d";

/// Autosave bookkeeping (single window, hence a single recovery file).
pub struct Autosave {
    path: Option<PathBuf>,
    /// Last autosave, or last moment the project was seen clean.
    since: Instant,
}

impl Autosave {
    /// Uses the recovery file of the configuration directory.
    pub fn new() -> Self {
        Self::at(space3d_platform::config_dir().map(|d| d.join(FILE_NAME)))
    }

    fn at(path: Option<PathBuf>) -> Self {
        Self {
            path,
            since: Instant::now(),
        }
    }

    /// If a previous session left a recovery file, hands its project to the shell.
    pub fn offer_recovery(&self, shell: &mut Shell) {
        let Some(path) = self.path.as_ref().filter(|p| p.exists()) else {
            return;
        };
        match load_project(path) {
            Ok(scene) => {
                tracing::warn!("found an autosaved project at {}", path.display());
                shell.offer_recovery(scene);
            }
            Err(err) => {
                tracing::error!("unusable autosave {}: {err}; deleting it", path.display());
                self.discard();
            }
        }
    }

    /// Call once per frame. Writes the recovery file when due, deletes it when the project is
    /// clean. Returns how long until the next autosave is due, so the caller can wake up.
    pub fn tick(&mut self, shell: &Shell) -> Option<Duration> {
        self.tick_at(shell, Instant::now())
    }

    fn tick_at(&mut self, shell: &Shell, now: Instant) -> Option<Duration> {
        if shell.recovery_pending() {
            return None; // the file still holds the only copy of the lost work
        }
        if !shell.has_unsaved_changes() {
            self.discard();
            self.since = now;
            return None;
        }
        let settings = shell.settings();
        if !settings.autosave {
            return None;
        }
        let interval = settings.autosave_interval();
        let elapsed = now.saturating_duration_since(self.since);
        if elapsed < interval {
            return Some(interval - elapsed);
        }
        self.since = now;
        self.write(shell);
        Some(interval)
    }

    fn write(&self, shell: &Shell) {
        let Some(path) = &self.path else {
            return;
        };
        match save_project(path, shell.scene()) {
            Ok(()) => tracing::debug!("autosaved to {}", path.display()),
            Err(err) => tracing::error!("autosave failed: {err}"),
        }
    }

    /// Deletes the recovery file (work saved, or discarded on purpose).
    pub fn discard(&self) {
        if let Some(path) = self.path.as_ref().filter(|p| p.exists())
            && let Err(err) = std::fs::remove_file(path)
        {
            tracing::warn!("cannot delete {}: {err}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use space3d_ui::{GpuSummary, Layouts, Settings};

    use super::*;

    fn shell() -> Shell {
        let gpu = GpuSummary {
            name: "t".into(),
            backend: "Vulkan".into(),
            device_type: "Cpu".into(),
        };
        Shell::new(Layouts::default(), gpu)
    }

    fn temp_file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("space3d-autosave-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join(FILE_NAME)
    }

    fn dirty(shell: &mut Shell) {
        shell.mark_modified();
    }

    #[test]
    fn writes_when_due_and_deletes_when_clean() {
        let path = temp_file("cycle");
        let mut autosave = Autosave::at(Some(path.clone()));
        let mut shell = shell();
        let start = autosave.since;
        let interval = shell.settings().autosave_interval();

        assert_eq!(
            autosave.tick_at(&shell, start),
            None,
            "clean: nothing to do"
        );
        dirty(&mut shell);
        let wait = autosave.tick_at(&shell, start + Duration::from_secs(30));
        assert_eq!(wait, Some(interval - Duration::from_secs(30)));
        assert!(!path.exists(), "not due yet");

        assert_eq!(autosave.tick_at(&shell, start + interval), Some(interval));
        assert!(path.exists(), "written when due");
        assert!(
            load_project(&path).is_ok(),
            "the recovery file is a valid project"
        );

        shell.project_saved(PathBuf::from("/x/a.space3d"));
        assert_eq!(autosave.tick_at(&shell, start + interval * 2), None);
        assert!(!path.exists(), "deleted once the work is saved");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn disabled_autosave_writes_nothing_and_pending_recovery_keeps_the_file() {
        let path = temp_file("off");
        let mut autosave = Autosave::at(Some(path.clone()));
        let mut shell = shell();
        dirty(&mut shell);
        shell.set_settings(Settings {
            autosave: false,
            ..Settings::default()
        });
        let late = autosave.since + Duration::from_secs(3600);
        assert_eq!(autosave.tick_at(&shell, late), None);
        assert!(!path.exists());

        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "x").unwrap();
        let mut clean = self::shell();
        let scene = clean.scene().clone();
        clean.offer_recovery(scene);
        assert_eq!(autosave.tick_at(&clean, late), None);
        assert!(
            path.exists(),
            "unanswered recovery must not delete the copy"
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn recovery_offer_loads_a_valid_file_and_drops_a_corrupt_one() {
        let path = temp_file("offer");
        let autosave = Autosave::at(Some(path.clone()));
        let mut shell = shell();
        autosave.offer_recovery(&mut shell);
        assert!(!shell.recovery_pending(), "no file, no offer");

        save_project(&path, shell.scene()).unwrap();
        autosave.offer_recovery(&mut shell);
        assert!(shell.recovery_pending());

        let mut other = self::shell();
        std::fs::write(&path, "garbage").unwrap();
        autosave.offer_recovery(&mut other);
        assert!(!other.recovery_pending());
        assert!(!path.exists(), "corrupt copy is removed");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
