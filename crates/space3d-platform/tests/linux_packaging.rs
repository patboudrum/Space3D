//! The Linux launcher files (`packaging/linux`) and the window identity must agree: the desktop
//! matches a window to its launcher and icon by the `app_id` / `WM_CLASS`.

use space3d_platform::APP_ID;

const DESKTOP: &str = include_str!("../../../packaging/linux/space3d.desktop");
const METAINFO: &str = include_str!("../../../packaging/linux/space3d.metainfo.xml");

fn desktop_value(key: &str) -> Option<&'static str> {
    DESKTOP
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
}

#[test]
fn launcher_matches_the_window_identity() {
    assert_eq!(
        desktop_value("StartupWMClass"),
        Some(APP_ID),
        "window class"
    );
    assert_eq!(
        desktop_value("Icon"),
        Some(APP_ID),
        "icon name = svg file stem"
    );
    assert_eq!(desktop_value("Exec"), Some("space3d"), "binary name");
}

#[test]
fn metainfo_names_the_same_launcher_and_binary() {
    assert!(METAINFO.contains(&format!("<id>{APP_ID}</id>")));
    assert!(METAINFO.contains(&format!(
        "<launchable type=\"desktop-id\">{APP_ID}.desktop</launchable>"
    )));
    assert!(METAINFO.contains("<binary>space3d</binary>"));
}

#[test]
fn metainfo_version_follows_the_workspace() {
    let want = format!("<release version=\"{}\"", env!("CARGO_PKG_VERSION"));
    assert!(
        METAINFO.contains(&want),
        "update the <release> of space3d.metainfo.xml"
    );
}
