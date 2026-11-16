//! Building the tracer's scene off the interface thread (P7.8): generating a city or an
//! asteroid field takes a while, so the scene of a render is converted on a worker.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use space3d_pathtracer::{PtCamera, PtScene};
use space3d_ui::RenderSettings;

use crate::path_scene::{self, SceneData};

/// A scene being built for a render that starts when it is ready.
pub struct Building {
    receiver: Receiver<PtScene>,
    /// The camera and settings of the render, as they were when it was asked for.
    pub camera: PtCamera,
    pub settings: RenderSettings,
}

/// How the build goes.
pub enum Built {
    /// Still working.
    Pending,
    /// The scene is ready.
    Ready(Box<PtScene>),
    /// The worker died without a scene.
    Failed,
}

impl Building {
    /// Starts converting `data` on its own thread (`Err` if the thread cannot start).
    pub fn spawn(
        data: SceneData,
        camera: PtCamera,
        settings: RenderSettings,
    ) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("render-scene".into())
            .spawn(move || {
                // The receiver is gone when the render was cancelled: nobody to tell.
                let _ = sender.send(path_scene::build(&data));
            })?;
        Ok(Self {
            receiver,
            camera,
            settings,
        })
    }

    /// Takes the scene if it is done. Never waits.
    pub fn poll(&self) -> Built {
        match self.receiver.try_recv() {
            Ok(scene) => Built::Ready(Box::new(scene)),
            Err(TryRecvError::Empty) => Built::Pending,
            Err(TryRecvError::Disconnected) => Built::Failed,
        }
    }
}
