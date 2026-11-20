//! The tracer's errors as the render panel is told them (see `space3d_ui::RenderFailure`).

use space3d_pathtracer::{DenoiseError, PtError};
use space3d_ui::{DenoiseFailure, RenderFailure};

/// What the tracer says went wrong, for the panel.
pub fn pt_failure(error: &PtError) -> RenderFailure {
    match *error {
        PtError::Size(width, height) => RenderFailure::Size { width, height },
        PtError::TooLarge(triangles) => RenderFailure::TooLarge { triangles },
        PtError::Readback => RenderFailure::Readback,
        PtError::Crashed => RenderFailure::Crashed,
    }
}

/// What the denoiser says went wrong, for the panel.
pub fn denoise_failure(error: &DenoiseError) -> RenderFailure {
    RenderFailure::Denoise(match error {
        DenoiseError::Size(width, height, pixels) => DenoiseFailure::Size {
            width: *width,
            height: *height,
            pixels: *pixels,
        },
        DenoiseError::OidnUnavailable(detail) => DenoiseFailure::OidnUnavailable(detail.clone()),
        DenoiseError::Oidn(detail) => DenoiseFailure::Oidn(detail.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tracer_error_keeps_its_data() {
        assert_eq!(
            pt_failure(&PtError::Size(0, 7)),
            RenderFailure::Size {
                width: 0,
                height: 7
            }
        );
        assert_eq!(
            pt_failure(&PtError::TooLarge(12)),
            RenderFailure::TooLarge { triangles: 12 }
        );
        assert_eq!(pt_failure(&PtError::Readback), RenderFailure::Readback);
        assert_eq!(pt_failure(&PtError::Crashed), RenderFailure::Crashed);
    }

    #[test]
    fn every_denoise_error_keeps_its_data() {
        assert_eq!(
            denoise_failure(&DenoiseError::Size(64, 36, 100)),
            RenderFailure::Denoise(DenoiseFailure::Size {
                width: 64,
                height: 36,
                pixels: 100
            })
        );
        assert_eq!(
            denoise_failure(&DenoiseError::OidnUnavailable("no lib".into())),
            RenderFailure::Denoise(DenoiseFailure::OidnUnavailable("no lib".into()))
        );
        assert_eq!(
            denoise_failure(&DenoiseError::Oidn("oom".into())),
            RenderFailure::Denoise(DenoiseFailure::Oidn("oom".into()))
        );
    }
}
