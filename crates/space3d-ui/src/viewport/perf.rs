//! The performance overlay of the 3D view (P9.5): what the last frame cost and drew.

use egui::{Align2, FontId, Rect, Ui, Vec2};
use space3d_i18n::{t, t_args};

use super::ViewportPanel;
use crate::theme;

/// What the renderer reports about its last frame (the UI never touches the renderer, so the
/// application copies the numbers here). Times are CPU times.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PerfReport {
    /// Milliseconds the frame took on the CPU.
    pub cpu_ms: f32,
    /// Of which, culling and packing the instances.
    pub prepare_ms: f32,
    /// Draw calls of the main pass.
    pub draw_calls: u32,
    /// Triangles submitted.
    pub triangles: u64,
    /// Plain objects drawn, and left out (outside the view or too small).
    pub objects_drawn: u32,
    /// See `objects_drawn`.
    pub objects_culled: u32,
    /// Of the objects drawn, those drawn with a coarser mesh because they look small.
    pub objects_reduced: u32,
    /// Instances in the scene, drawn, outside the view, and too small to draw.
    pub instances_total: usize,
    /// See `instances_total`.
    pub instances_drawn: usize,
    /// See `instances_total`.
    pub instances_culled: usize,
    /// See `instances_total`.
    pub instances_small: usize,
    /// GPU memory of the meshes, in bytes.
    pub mesh_bytes: u64,
    /// GPU memory of the per-frame buffers, in bytes.
    pub buffer_bytes: u64,
    /// GPU memory of the render targets of the view, in bytes.
    pub target_bytes: u64,
    /// GPU milliseconds of the shadow maps, the main pass and the rest (post-processing), from
    /// the latest finished frame; `None` when the GPU cannot time its work.
    pub gpu_ms: Option<[f32; 3]>,
}

/// A count that stays short: `1234`, `13.0 k`, `2.5 M`.
fn short(n: u64) -> String {
    match n {
        0..10_000 => n.to_string(),
        10_000..1_000_000 => format!("{:.1} k", n as f64 / 1e3),
        _ => format!("{:.1} M", n as f64 / 1e6),
    }
}

/// Mebibytes with one decimal.
fn mebibytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / f64::from(1 << 20))
}

impl PerfReport {
    /// The lines of the overlay, in the current language.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![
            t_args(
                "perf-cpu",
                &[
                    ("total", &format!("{:.1}", self.cpu_ms)),
                    ("prepare", &format!("{:.1}", self.prepare_ms)),
                ],
            ),
            t_args(
                "perf-draws",
                &[
                    ("calls", &self.draw_calls.to_string()),
                    ("triangles", &short(self.triangles)),
                ],
            ),
            t_args(
                // The longer line only when some object is simplified.
                if self.objects_reduced > 0 {
                    "perf-objects-lod"
                } else {
                    "perf-objects"
                },
                &[
                    ("drawn", &self.objects_drawn.to_string()),
                    ("reduced", &self.objects_reduced.to_string()),
                    ("culled", &self.objects_culled.to_string()),
                ],
            ),
        ];
        if self.instances_total > 0 {
            lines.push(t_args(
                "perf-instances",
                &[
                    ("drawn", &short(self.instances_drawn as u64)),
                    ("total", &short(self.instances_total as u64)),
                    ("culled", &short(self.instances_culled as u64)),
                    ("small", &short(self.instances_small as u64)),
                ],
            ));
        }
        lines.push(match self.gpu_ms {
            Some([shadows, scene, post]) => t_args(
                "perf-gpu",
                &[
                    ("total", &format!("{:.1}", shadows + scene + post)),
                    ("shadows", &format!("{shadows:.1}")),
                    ("scene", &format!("{scene:.1}")),
                    ("post", &format!("{post:.1}")),
                ],
            ),
            None => t("perf-gpu-none"),
        });
        lines.push(t_args(
            "perf-memory",
            &[
                ("meshes", &mebibytes(self.mesh_bytes)),
                ("buffers", &mebibytes(self.buffer_bytes)),
                ("targets", &mebibytes(self.target_bytes)),
            ],
        ));
        lines
    }
}

impl ViewportPanel {
    /// Draws the report in the top right corner, if the user asked for it.
    pub(super) fn overlay_perf(&self, ui: &Ui, rect: Rect) {
        let Some(report) = &self.perf else { return };
        let text = report.lines().join("\n");
        let painter = ui.painter();
        let galley =
            painter.layout_no_wrap(text, FontId::monospace(theme::scaled(11.0)), theme::text());
        // Under the row of tool buttons.
        let anchor = rect.right_top() + Vec2::new(-10.0, 42.0);
        let frame = Align2::RIGHT_TOP
            .anchor_size(anchor, galley.size())
            .expand2(Vec2::new(6.0, 3.0));
        painter.rect_filled(frame, 4.0, theme::bg_deep().gamma_multiply(0.8));
        painter.galley(frame.min + Vec2::new(6.0, 3.0), galley, theme::text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_stay_short() {
        assert_eq!(short(999), "999");
        assert_eq!(short(13_037), "13.0 k");
        assert_eq!(short(2_500_000), "2.5 M");
    }

    #[test]
    fn instances_are_listed_only_when_there_are_some() {
        let mut report = PerfReport::default();
        assert_eq!(report.lines().len(), 5);
        report.instances_total = 100_000;
        report.instances_drawn = 13_037;
        report.instances_culled = 86_963;
        let lines = report.lines();
        assert_eq!(lines.len(), 6);
        assert!(
            lines[3].contains("13.0 k") && lines[3].contains("100.0 k"),
            "{lines:?}"
        );
    }

    #[test]
    fn gpu_times_are_shown_when_measured_and_say_so_when_not() {
        space3d_i18n::set_language(space3d_i18n::Language::En);
        let mut report = PerfReport::default();
        let line = |r: &PerfReport| r.lines()[3].clone();
        assert!(line(&report).contains("n/a"), "{}", line(&report));
        report.gpu_ms = Some([0.5, 2.0, 1.25]);
        let shown = line(&report);
        assert!(
            shown.contains("3.8") && shown.contains("0.5") && shown.contains("2.0"),
            "{shown}"
        );
        assert!(shown.contains("1.2") || shown.contains("1.3"), "{shown}");
    }

    #[test]
    fn the_memory_line_includes_the_render_targets() {
        space3d_i18n::set_language(space3d_i18n::Language::En);
        let report = PerfReport {
            target_bytes: 24 << 20,
            ..PerfReport::default()
        };
        let lines = report.lines();
        assert!(
            lines.last().is_some_and(|l| l.contains("24.0")),
            "{lines:?}"
        );
    }

    #[test]
    fn the_overlay_text_follows_the_language_and_never_shows_a_raw_key() {
        let report = PerfReport {
            cpu_ms: 1.25,
            prepare_ms: 0.5,
            draw_calls: 7,
            triangles: 120_000,
            mesh_bytes: 3 << 20,
            buffer_bytes: 1 << 20,
            gpu_ms: Some([0.5, 1.0, 0.25]),
            ..PerfReport::default()
        };
        for lang in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
            space3d_i18n::set_language(lang);
            let text = report.lines().join("\n");
            assert!(!text.contains("perf-"), "{text}");
            assert!(text.contains("1.3") || text.contains("1.2"), "{text}");
            assert!(text.contains("120.0 k") && text.contains("3.0"), "{text}");
        }
    }
}
