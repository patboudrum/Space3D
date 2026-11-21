//! Opens a native "open file" dialog and prints how it ended (manual check of the portal).
//! Run: `cargo run -p space3d-platform --example pick`.

use std::time::Instant;

use space3d_platform::dialog::{FileFilter, PickKind, PickSpec, pick};

fn main() {
    let spec = PickSpec {
        kind: PickKind::Open,
        title: "Space3D picker check".into(),
        directory: std::env::current_dir().ok(),
        file_name: None,
        filters: vec![FileFilter {
            name: "Models (.glb, .gltf, .obj)".into(),
            extensions: ["glb", "gltf", "obj"].map(str::to_owned).to_vec(),
        }],
    };
    let started = Instant::now();
    let receiver = pick::<winit_free::NoWindow>(&spec, None).expect("worker thread");
    println!("dialog requested, interface thread free");
    let outcome = receiver.recv().expect("outcome");
    println!("{outcome:?} after {:?}", started.elapsed());
}

/// A window type for the `None` parent (this example has no window).
mod winit_free {
    use space3d_platform::raw_window_handle::{
        DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
    };

    pub struct NoWindow;

    impl HasWindowHandle for NoWindow {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            Err(HandleError::Unavailable)
        }
    }

    impl HasDisplayHandle for NoWindow {
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            Err(HandleError::Unavailable)
        }
    }
}
