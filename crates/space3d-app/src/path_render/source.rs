//! The render's picture as the compositor's source image (linear RGBA).

use super::{PathRender, Shown};

/// A render's picture, as the compositor reads it.
pub struct SourcePicture {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// Linear RGBA, row by row from the top.
    pub rgba: Vec<f32>,
}

/// The linear value of an 8-bit sRGB component.
pub(crate) fn srgb_to_linear(byte: u8) -> f32 {
    let c = f32::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

impl PathRender {
    /// Identifies the picture on offer: it changes when a new one comes (a raw picture, a
    /// denoised one, another render). `None` while there is none.
    pub fn source_stamp(&self) -> Option<u64> {
        let job = self.job.as_ref()?;
        let (kind, count) = match job.image {
            Shown::Raw(0) | Shown::Pass(_) => return None,
            Shown::Raw(n) => (0, n),
            Shown::Frame(samples) => (1, u64::from(samples)),
        };
        Some(job.serial << 40 | kind << 39 | count)
    }

    /// The tracer's pass a compositing source is named after, once it is drawn.
    pub fn source_pass(&self, name: &str) -> Option<SourcePicture> {
        self.job.as_ref()?.passes.source(name)
    }

    /// Why the passes cannot come, if they cannot: the render runs on the processor (which has
    /// none), or drawing them failed.
    pub fn passes_unavailable(&self) -> Option<&'static str> {
        let job = self.job.as_ref()?;
        if job.tracer.is_none() {
            Some("the passes need a render on the graphics card")
        } else if job.passes.failed() {
            Some("the passes could not be drawn")
        } else {
            None
        }
    }

    /// Whether the passes are drawn (they come once per render).
    pub fn passes_ready(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.passes.ready())
    }

    /// The picture of the render (the denoised one when it is on show, else the raw one),
    /// whatever pass the preview shows. Raw pictures come as 8-bit sRGB and are made linear;
    /// the denoised ones are the tracer's own linear values.
    pub fn source_picture(&self) -> Option<SourcePicture> {
        let job = self.job.as_ref()?;
        let rgba = match job.image {
            Shown::Raw(0) | Shown::Pass(_) => return None,
            Shown::Raw(_) => {
                let raw = job.raw.as_ref()?;
                raw.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| {
                        let [r, g, b] = [p[0], p[1], p[2]].map(srgb_to_linear);
                        [r, g, b, f32::from(p[3]) / 255.0]
                    })
                    .collect()
            }
            Shown::Frame(_) => job
                .frame
                .as_ref()?
                .image
                .pixels
                .iter()
                .flatten()
                .copied()
                .collect(),
        };
        Some(SourcePicture {
            size: job.size,
            rgba,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_srgb_decode_inverts_the_encode_and_keeps_the_ends() {
        assert_eq!(srgb_to_linear(0), 0.0);
        assert!((srgb_to_linear(255) - 1.0).abs() < 1e-6);
        let encoded = space3d_pathtracer::srgb8(&[[0.2, 0.5, 0.8, 1.0]]);
        for (byte, want) in encoded.iter().zip([0.2, 0.5, 0.8]) {
            assert!((srgb_to_linear(*byte) - want).abs() < 0.004);
        }
    }
}
