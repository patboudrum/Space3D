//! A window onto a larger image: the tiles of a high-resolution export are drawn through the part
//! of the full image's frustum they cover, so every tile sees the same camera, the same lens and
//! the same shadows as one render of the whole image would.

use glam::{Mat4, Vec4};

/// Which part of an image of `full` pixels the render target shows, and where in its pixel the
/// projection is sampled (the export averages several shifted samples to anti-alias).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Window {
    /// Size of the whole image, in pixels.
    pub full: [u32; 2],
    /// Pixel of the whole image under the top-left pixel of the target (negative in a margin).
    pub origin: [i32; 2],
    /// Shift of the projection, in pixels (`-0.5..0.5`).
    pub jitter: [f32; 2],
    /// Number of this sample; moves the noise of the passes that use one.
    pub sample: u32,
}

impl Window {
    /// Aspect ratio of the whole image.
    pub fn aspect(&self) -> f32 {
        self.full[0] as f32 / self.full[1].max(1) as f32
    }

    /// `[sx, sy, bx, by]` with `ndc_full = ndc_target * s + b`, for a target of `size` pixels.
    pub fn scale_offset(&self, size: [u32; 2]) -> [f32; 4] {
        let [wf, hf] = self.full.map(|v| f64::from(v.max(1)));
        let [w, h] = size.map(f64::from);
        let [ox, oy] = self.origin.map(f64::from);
        [
            (w / wf) as f32,
            (h / hf) as f32,
            ((2.0 * ox + w) / wf - 1.0) as f32,
            (1.0 - (2.0 * oy + h) / hf) as f32,
        ]
    }

    /// Clip space of the whole image to clip space of the target (applied after the projection).
    pub fn matrix(&self, size: [u32; 2]) -> Mat4 {
        let [sx, sy, bx, by] = self.scale_offset(size);
        Mat4::from_cols(
            Vec4::new(1.0 / sx, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0 / sy, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(-bx / sx, -by / sy, 0.0, 1.0),
        )
    }

    /// The jitter in NDC units of the target.
    pub fn jitter_ndc(&self, size: [u32; 2]) -> [f32; 2] {
        [
            self.jitter[0] * 2.0 / size[0].max(1) as f32,
            self.jitter[1] * 2.0 / size[1].max(1) as f32,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(origin: [i32; 2]) -> Window {
        Window {
            full: [400, 200],
            origin,
            jitter: [0.0; 2],
            sample: 0,
        }
    }

    #[test]
    fn the_whole_image_is_the_identity() {
        let w = window([0, 0]);
        assert_eq!(w.scale_offset([400, 200]), [1.0, 1.0, 0.0, 0.0]);
        assert!(w.matrix([400, 200]).abs_diff_eq(Mat4::IDENTITY, 1e-6));
    }

    #[test]
    fn a_tile_maps_its_corners_to_the_corners_of_its_pixels() {
        // The tile covers pixels 100..200 x 50..150 of the image.
        let w = window([100, 50]);
        let [sx, sy, bx, by] = w.scale_offset([100, 100]);
        // Left / top edge of the tile in full NDC.
        assert!((-sx + bx - (100.0 / 400.0 * 2.0 - 1.0)).abs() < 1e-6);
        assert!((sy + by - (1.0 - 50.0 / 200.0 * 2.0)).abs() < 1e-6);
        // Right / bottom edge.
        assert!((sx + bx - (200.0 / 400.0 * 2.0 - 1.0)).abs() < 1e-6);
        assert!((-sy + by - (1.0 - 150.0 / 200.0 * 2.0)).abs() < 1e-6);
    }

    #[test]
    fn the_matrix_undoes_the_scale_and_offset() {
        let w = window([-30, 70]);
        let size = [128, 96];
        let [sx, sy, bx, by] = w.scale_offset(size);
        let full = Vec4::new(0.3, -0.2, 0.5, 1.0);
        let tile = w.matrix(size) * full;
        assert!((tile.x * sx + bx - full.x).abs() < 1e-5);
        assert!((tile.y * sy + by - full.y).abs() < 1e-5);
        assert_eq!((tile.z, tile.w), (full.z, full.w));
    }
}
