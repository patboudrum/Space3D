//! Dev helper: `SPACE3D_SCREENSHOT=out.png` saves one capture of the window, then exits.
//! Works on any compositor (the frame is read back from the GPU, not from the screen).

use std::path::PathBuf;

use egui::{Event, UserData};

/// Frames to wait before capturing so the first layout pass has settled.
const WARMUP_FRAMES: u64 = 15;

/// Pending screenshot request read from the environment.
pub struct Screenshot {
    path: PathBuf,
    requested: bool,
}

impl Screenshot {
    /// Reads `SPACE3D_SCREENSHOT`; `None` when unset.
    pub fn from_env() -> Option<Self> {
        let path = std::env::var_os("SPACE3D_SCREENSHOT")?;
        Some(Self {
            path: PathBuf::from(path),
            requested: false,
        })
    }

    /// Capture request to hand to the painter for this frame (empty = no capture).
    pub fn capture_request(&mut self, frame: u64) -> Vec<UserData> {
        if frame >= WARMUP_FRAMES && !self.requested {
            self.requested = true;
            vec![UserData::default()]
        } else {
            Vec::new()
        }
    }

    /// Saves the screenshot if one arrived in `events`; returns `true` once written (or failed).
    pub fn save_if_received(&self, events: &[Event]) -> bool {
        for event in events {
            if let Event::Screenshot { image, .. } = event {
                match write_png(&self.path, image) {
                    Ok(()) => tracing::info!("screenshot saved to {}", self.path.display()),
                    Err(err) => tracing::error!("cannot save screenshot: {err}"),
                }
                return true;
            }
        }
        false
    }
}

fn write_png(path: &std::path::Path, image: &egui::ColorImage) -> anyhow::Result<()> {
    let [w, h] = image.size;
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, u32::try_from(w)?, u32::try_from(h)?);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
    encoder.write_header()?.write_image_data(&bytes)?;
    Ok(())
}
