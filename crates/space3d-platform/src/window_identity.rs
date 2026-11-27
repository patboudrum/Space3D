//! Window identity on Linux desktops.
//!
//! The desktop matches a window to its launcher (`space3d.desktop`) and its icon by the Wayland
//! `app_id` or the X11 `WM_CLASS`. Without it the packaged app shows a generic icon.

use winit::window::WindowAttributes;

/// The identifier of the application: the stem of `packaging/linux/space3d.desktop`.
pub const APP_ID: &str = "space3d";

/// Gives the window its `app_id` / `WM_CLASS` (no-op outside Linux).
pub fn with_app_id(attrs: WindowAttributes) -> WindowAttributes {
    #[cfg(target_os = "linux")]
    {
        use winit::platform::{wayland::WindowAttributesExtWayland, x11::WindowAttributesExtX11};
        let attrs = WindowAttributesExtWayland::with_name(attrs, APP_ID, APP_ID);
        WindowAttributesExtX11::with_name(attrs, APP_ID, APP_ID)
    }
    #[cfg(not(target_os = "linux"))]
    attrs
}
