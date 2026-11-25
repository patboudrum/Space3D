//! The light / dark choice of the desktop.
//!
//! Windows reports it through the window itself (winit). On Linux winit does not (neither
//! Wayland nor X11), so the colour scheme is read from the XDG desktop portal
//! (`org.freedesktop.appearance` / `color-scheme`, served by KDE, GNOME and others) and followed
//! when it changes. Anywhere else, or without a portal, nothing is reported.

/// What the desktop asks applications to look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemTheme {
    /// Dark surfaces, light text.
    Dark,
    /// Light surfaces, dark text.
    Light,
}

impl SystemTheme {
    /// The portal's `color-scheme` value: 1 = prefers dark, 2 = prefers light, 0 (no
    /// preference) or anything else = the desktop does not say.
    pub fn from_portal(value: u32) -> Option<SystemTheme> {
        match value {
            1 => Some(SystemTheme::Dark),
            2 => Some(SystemTheme::Light),
            _ => None,
        }
    }
}

/// Reads the desktop theme now and calls `on_change` with it, then again at every change, on
/// a background thread that lives as long as the process. `on_change` gets `None` when the
/// desktop stops saying. Does nothing where the desktop theme is not available this way.
pub fn watch(on_change: impl Fn(Option<SystemTheme>) + Send + 'static) {
    #[cfg(target_os = "linux")]
    portal::spawn(on_change);
    #[cfg(not(target_os = "linux"))]
    drop(on_change);
}

#[cfg(target_os = "linux")]
mod portal {
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::Value;

    use super::SystemTheme;

    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";

    pub(super) fn spawn(on_change: impl Fn(Option<SystemTheme>) + Send + 'static) {
        let spawned = std::thread::Builder::new()
            .name("system-theme".into())
            .spawn(move || {
                if let Err(err) = run(&on_change) {
                    // No session bus or no portal: the setting just stays on the stored look.
                    tracing::debug!("desktop theme not available: {err}");
                }
            });
        if let Err(err) = spawned {
            tracing::warn!("could not start the desktop theme watcher: {err}");
        }
    }

    fn run(on_change: &impl Fn(Option<SystemTheme>)) -> zbus::Result<()> {
        let connection = Connection::session()?;
        let proxy = Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
        )?;
        // Subscribe first so a change between the read and the loop is not lost.
        let changes = proxy.receive_signal("SettingChanged")?;
        let now: zbus::zvariant::OwnedValue = proxy.call("Read", &(NAMESPACE, KEY))?;
        on_change(scheme_of(&now));
        for message in changes {
            let Ok((namespace, key, value)) =
                message
                    .body()
                    .deserialize::<(String, String, zbus::zvariant::OwnedValue)>()
            else {
                continue;
            };
            if namespace == NAMESPACE && key == KEY {
                on_change(scheme_of(&value));
            }
        }
        Ok(())
    }

    /// The theme in a portal value: `Read` wraps the number in two variants, the signal in one.
    pub(super) fn scheme_of(value: &Value<'_>) -> Option<SystemTheme> {
        match value {
            Value::U32(n) => SystemTheme::from_portal(*n),
            Value::Value(inner) => scheme_of(inner),
            _ => None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_number_is_found_through_one_or_two_variants() {
            let one = Value::new(2u32);
            assert_eq!(scheme_of(&one), Some(SystemTheme::Light));
            let two = Value::Value(Box::new(Value::Value(Box::new(Value::U32(1)))));
            assert_eq!(scheme_of(&two), Some(SystemTheme::Dark));
            assert_eq!(scheme_of(&Value::Value(Box::new(Value::U32(0)))), None);
            assert_eq!(scheme_of(&Value::new("dark")), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portal_numbers_map_to_themes_and_no_preference_to_none() {
        assert_eq!(SystemTheme::from_portal(1), Some(SystemTheme::Dark));
        assert_eq!(SystemTheme::from_portal(2), Some(SystemTheme::Light));
        assert_eq!(SystemTheme::from_portal(0), None);
        assert_eq!(SystemTheme::from_portal(3), None);
    }
}
