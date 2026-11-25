//! The desktop's light / dark choice, handed to egui as the "system theme".
//!
//! winit reports it itself on Windows; on Linux `space3d-platform` reads it from the desktop
//! portal. Whether the interface follows it is the user's setting (`Appearance::follow_system`).

use egui::{RawInput, Theme};
use space3d_platform::SystemTheme;
use winit::event_loop::EventLoopProxy;

use crate::access::AppEvent;

/// Starts watching the desktop theme; every reading wakes the event loop with an event.
pub fn watch(proxy: EventLoopProxy<AppEvent>) {
    space3d_platform::system_theme::watch(move |theme| {
        // The loop may already be gone at exit: nothing to tell then.
        let _ = proxy.send_event(AppEvent::DesktopTheme(theme));
    });
}

/// egui's name for a desktop theme.
fn to_egui(theme: SystemTheme) -> Theme {
    match theme {
        SystemTheme::Dark => Theme::Dark,
        SystemTheme::Light => Theme::Light,
    }
}

/// Puts the desktop theme into the frame's input when the desktop said one; otherwise what
/// the window system reported (winit, on Windows) stays.
pub fn apply(input: &mut RawInput, desktop: Option<SystemTheme>) {
    if let Some(theme) = desktop {
        input.system_theme = Some(to_egui(theme));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(theme: Option<Theme>) -> RawInput {
        RawInput {
            system_theme: theme,
            ..RawInput::default()
        }
    }

    #[test]
    fn the_desktop_theme_replaces_what_the_window_said() {
        for (desktop, expected) in [
            (SystemTheme::Dark, Theme::Dark),
            (SystemTheme::Light, Theme::Light),
        ] {
            for window in [None, Some(Theme::Dark), Some(Theme::Light)] {
                let mut i = input(window);
                apply(&mut i, Some(desktop));
                assert_eq!(i.system_theme, Some(expected));
            }
        }
    }

    #[test]
    fn a_silent_desktop_leaves_the_window_theme_alone() {
        for window in [None, Some(Theme::Dark), Some(Theme::Light)] {
            let mut i = input(window);
            apply(&mut i, None);
            assert_eq!(i.system_theme, window);
        }
    }
}
