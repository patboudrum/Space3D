//! The compositor in the application: evaluates the shell's graph on the render's picture (on a
//! worker thread) and shows the result in the compositing preview.

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use space3d_compositor::{Graph, is_pass_source};
use space3d_ui::{ImageFailure, Shell, Workspace};

use crate::path_render::PathRender;
use worker::{Job, Outcome, Poll, Reply, Worker};

mod export;
mod worker;

#[cfg(test)]
mod passes_tests;

#[cfg(test)]
mod export_tests;

/// Sends the graph to the worker when it or the picture changed (and only while the compositing
/// workspace is on screen), and shows the newest result that comes back.
pub struct Composite {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Started when the compositing workspace first has something to evaluate.
    worker: Option<Worker>,
    texture: Option<TextureHandle>,
    /// The graph revision, the picture stamp and whether the passes were there, as the last job
    /// was made from them.
    shown: Option<(u64, Option<u64>, bool)>,
    /// Identifier of the newest job (or of the newest "nothing to show"): older replies are stale.
    latest: u64,
    /// Whether the job `latest` is still being evaluated.
    busy: bool,
    /// Exports handed to the thread and not answered yet.
    exporting: u32,
}

impl Composite {
    /// A compositor on the application's device (its thread starts on first use).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            worker: None,
            texture: None,
            shown: None,
            latest: 0,
            busy: false,
            exporting: 0,
        }
    }

    /// Whether a result is awaited.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Brings the preview up to date without waiting: collects what the worker finished and hands
    /// it the work that changed. Returns whether the preview changed.
    pub fn wire(&mut self, shell: &mut Shell, render: &PathRender, ctx: &Context) -> bool {
        if !shell.composite_visible() {
            return false;
        }
        let mut changed = self.collect(shell, ctx);
        shell.set_composite_export_state(
            self.exporting > 0,
            render.passes_ready() || render.passes_unavailable().is_some(),
        );
        if let Some(request) = shell.take_composite_export() {
            self.export(request, shell, render, ctx);
        }
        let names: Vec<String> = shell
            .composite_graph()
            .source_names()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let wants_passes = names.iter().any(|n| is_pass_source(n));
        let passes = wants_passes && render.passes_ready();
        let key = (shell.composite_revision(), render.source_stamp(), passes);
        if self.shown == Some(key) {
            return changed;
        }
        self.shown = Some(key);
        // Whatever is in flight is about something else now.
        self.latest += 1;
        if key.1.is_none() {
            self.texture = None;
            self.busy = false;
            shell.set_composite_texture(None);
            self.report(shell, None);
            return true;
        }
        if wants_passes && !passes {
            // The passes are being drawn (the render tick brings them): the last picture stays
            // on show; the key changes when they are there, which starts the evaluation.
            self.busy = render.passes_unavailable().is_none();
            let why = render.passes_unavailable().map(ImageFailure::from);
            self.report(shell, why);
            return true;
        }
        let sources = export::gather(&names, render);
        if let Err(err) = self.ensure_worker(ctx) {
            self.busy = false;
            self.report(shell, Some(err));
            return true;
        }
        let job = Job {
            id: self.latest,
            graph: shell.composite_graph().clone(),
            sources,
        };
        if self.worker.as_ref().is_some_and(|w| w.send(job)) {
            self.busy = true;
            shell.set_composite_busy(true);
        } else {
            self.lost_worker(shell);
            changed = true;
        }
        changed
    }

    /// Starts the thread if it is not running.
    fn ensure_worker(&mut self, ctx: &Context) -> Result<(), ImageFailure> {
        if self.worker.is_none() {
            let worker = Worker::spawn(&self.device, &self.queue, ctx)
                .inspect_err(|err| {
                    tracing::error!("cannot start the compositing thread: {err}");
                })
                .map_err(ImageFailure::WorkerStart)?;
            self.worker = Some(worker);
        }
        Ok(())
    }

    /// Takes in every reply the worker has ready. Returns whether the preview changed.
    fn collect(&mut self, shell: &mut Shell, ctx: &Context) -> bool {
        let mut changed = false;
        while let Some(poll) = self.worker.as_ref().map(Worker::poll) {
            match poll {
                Poll::Empty => break,
                Poll::Reply(reply) => changed |= self.apply(reply, shell, ctx),
                Poll::Stopped => {
                    self.lost_worker(shell);
                    return true;
                }
            }
        }
        changed
    }

    /// The thread is gone: say so and start a new one at the next change.
    fn lost_worker(&mut self, shell: &mut Shell) {
        tracing::error!("the compositing thread stopped");
        self.worker = None;
        self.busy = false;
        self.report(shell, Some(ImageFailure::WorkerStopped));
    }

    /// Shows the result of a job unless a newer one was started since.
    fn apply(&mut self, reply: Reply, shell: &mut Shell, ctx: &Context) -> bool {
        if let Outcome::Exported(result) = reply.outcome {
            self.exporting = self.exporting.saturating_sub(1);
            match result {
                Ok(done) => shell.image_exported(&done.path, done.size),
                Err(err) => shell.image_failed(err),
            }
            shell.set_composite_export_state(self.exporting > 0, true);
            return true;
        }
        if reply.id != self.latest {
            return false;
        }
        self.busy = false;
        match reply.outcome {
            Outcome::Picture(size, bytes) => {
                let picture = ColorImage::from_rgba_unmultiplied(size.map(|s| s as usize), &bytes);
                match &mut self.texture {
                    Some(texture) => texture.set(picture, TextureOptions::LINEAR),
                    None => {
                        self.texture =
                            Some(ctx.load_texture("composite", picture, TextureOptions::LINEAR));
                    }
                }
                shell.set_composite_texture(self.texture.as_ref().map(|t| (t.id(), size)));
                self.report(shell, None);
            }
            Outcome::Exported(_) => unreachable!("handled above"),
            Outcome::Failed(err) => {
                tracing::error!("compositing failed: {err}");
                // The last good picture stays on show next to the message.
                self.report(shell, Some(err));
            }
        }
        true
    }

    /// Tells the panel the state of the evaluation: why it failed (if it did), and whether a
    /// result is still awaited.
    fn report(&self, shell: &mut Shell, error: Option<ImageFailure>) {
        shell.set_composite_error(error);
        shell.set_composite_busy(self.busy);
    }
}

/// Dev hook `SPACE3D_DEV_COMPOSITE=<graph file>` (with `SPACE3D_DEV_RENDER`): once the render is
/// over, loads that graph file (`1` = the starting graph) and opens the compositing workspace;
/// the dev screenshot waits for it.
pub struct DevHook {
    file: Option<std::ffi::OsString>,
    /// Frame at which the workspace was opened.
    opened: Option<u64>,
    /// Last frame at which an evaluation was awaited: the picture needs a few more frames to
    /// reach the screen.
    busy_at: u64,
}

impl DevHook {
    /// The hook the environment asks for (none if the variable is not set).
    pub fn from_env() -> Self {
        Self {
            file: std::env::var_os("SPACE3D_DEV_COMPOSITE"),
            opened: None,
            busy_at: 0,
        }
    }

    /// Opens the workspace the first time the render is over (`dev_frames`: frames the dev
    /// render has counted).
    pub fn step(&mut self, shell: &mut Shell, render: &PathRender, dev_frames: u32, frame: u64) {
        let Some(file) = &self.file else { return };
        let status = render.status();
        let over = dev_frames >= 10 && status.total > 0 && !status.running && !render.passes_busy();
        if !over || self.opened.is_some() {
            return;
        }
        if file != "1" {
            let graph = std::fs::read_to_string(file)
                .map_err(|e| e.to_string())
                .and_then(|text| Graph::from_json(&text).map_err(|e| e.to_string()));
            match graph {
                Ok(graph) => shell.set_composite_graph(graph),
                Err(err) => tracing::error!("dev composite graph: {err}"),
            }
        }
        shell.set_active(Workspace::Composite);
        self.opened = Some(frame);
    }

    /// Whether the screenshot must wait for the workspace to be opened and drawn (`busy`:
    /// an evaluation is awaited).
    pub fn pending(&mut self, frame: u64, busy: bool) -> bool {
        if busy {
            self.busy_at = frame;
        }
        self.file.is_some()
            && self
                .opened
                .is_none_or(|at| frame < at + 6 || frame < self.busy_at + 4)
    }
}

#[cfg(test)]
mod tests {
    use space3d_ui::{DenoiseMode, GpuSummary, Layouts};

    use super::*;
    use crate::path_render_tests::{settle, started};

    fn shell() -> Shell {
        let gpu = GpuSummary {
            name: "test".into(),
            backend: "test".into(),
            device_type: "test".into(),
        };
        Shell::new(Layouts::default(), gpu)
    }

    #[test]
    fn the_render_reaches_the_compositor_as_linear_light() {
        let Some((mut render, ctx, s)) = started(4, DenoiseMode::Off) else {
            return;
        };
        assert!(render.source_stamp().is_none() && render.source_picture().is_none());
        settle(&mut render, &ctx, &s);
        let picture = render.source_picture().expect("a picture");
        assert_eq!(picture.size, [32, 24]);
        assert_eq!(picture.rgba.len(), 32 * 24 * 4);
        // The sky of the test scene is (0.3, 0.4, 0.6) in linear light, seen in a corner.
        for (got, want) in picture.rgba[..3].iter().zip([0.3, 0.4, 0.6]) {
            assert!((got - want).abs() < 0.02, "{got} vs {want}");
        }
        assert_eq!(picture.rgba[3], 1.0);
        let stamp = render.source_stamp().expect("a stamp");
        assert_eq!(
            render.source_stamp(),
            Some(stamp),
            "stable while nothing changes"
        );
    }

    /// Calls `wire` until the evaluation in flight has landed.
    fn wire_until_idle(
        composite: &mut Composite,
        shell: &mut Shell,
        render: &PathRender,
        ctx: &Context,
    ) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        composite.wire(shell, render, ctx);
        while composite.busy() {
            assert!(
                std::time::Instant::now() < end,
                "the evaluation never ended"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
            composite.wire(shell, render, ctx);
        }
    }

    #[test]
    fn the_preview_is_made_only_when_visible_and_only_when_something_changed() {
        let Some((mut render, ctx, s)) = started(4, DenoiseMode::Off) else {
            return;
        };
        let (device, queue) = crate::path_render_tests::device().expect("a device");
        let mut composite = Composite::new(&device, &queue);
        let mut shell = shell();
        settle(&mut render, &ctx, &s);
        // Not on screen: nothing is evaluated.
        shell.set_active(Workspace::Model);
        assert!(!composite.wire(&mut shell, &render, &ctx));
        assert!(!composite.busy() && shell.composite_texture().is_none());
        // On screen: the job leaves at once, the picture comes later, without the caller waiting.
        shell.set_active(Workspace::Composite);
        assert!(!composite.wire(&mut shell, &render, &ctx));
        assert!(composite.busy() && shell.composite_busy());
        assert!(shell.composite_texture().is_none(), "not there yet");
        wire_until_idle(&mut composite, &mut shell, &render, &ctx);
        assert_eq!(shell.composite_texture().map(|t| t.1), Some([32, 24]));
        assert!(shell.composite_error().is_none());
        assert!(!shell.composite_busy());
        // Nothing changed: nothing is evaluated again.
        assert!(!composite.wire(&mut shell, &render, &ctx));
        assert!(!composite.busy());
        // A new graph is evaluated, and the old picture stays on show meanwhile.
        shell.set_composite_graph(Graph::default());
        assert!(!composite.wire(&mut shell, &render, &ctx));
        assert!(composite.busy() && shell.composite_texture().is_some());
        assert_eq!(
            composite.latest, 2,
            "each change makes the previous job stale"
        );
        wire_until_idle(&mut composite, &mut shell, &render, &ctx);
        // A new render brings a new stamp, and with it a new evaluation.
        let before = render.source_stamp();
        let (scene, camera) = crate::path_render_tests::scene();
        render.start(&scene, &camera, &s);
        settle(&mut render, &ctx, &s);
        assert_ne!(render.source_stamp(), before);
        composite.wire(&mut shell, &render, &ctx);
        assert!(composite.busy());
        wire_until_idle(&mut composite, &mut shell, &render, &ctx);
        assert!(shell.composite_texture().is_some());
    }

    #[test]
    fn a_reply_to_an_older_job_is_not_shown() {
        let (device, queue) =
            crate::path_render_tests::device().map_or((None, None), |(d, q)| (Some(d), Some(q)));
        let (Some(device), Some(queue)) = (device, queue) else {
            return;
        };
        let ctx = Context::default();
        let mut composite = Composite::new(&device, &queue);
        let mut shell = shell();
        composite.latest = 7;
        composite.busy = true;
        let stale = Reply {
            id: 6,
            outcome: Outcome::Picture([1, 1], vec![255; 4]),
        };
        assert!(!composite.apply(stale, &mut shell, &ctx));
        assert!(composite.busy() && shell.composite_texture().is_none());
        let failed = Reply {
            id: 7,
            outcome: Outcome::Failed(ImageFailure::NoRender),
        };
        assert!(composite.apply(failed, &mut shell, &ctx));
        assert!(matches!(
            shell.composite_error(),
            Some(ImageFailure::NoRender)
        ));
        assert!(!composite.busy() && !shell.composite_busy());
        let fresh = Reply {
            id: 7,
            outcome: Outcome::Picture([1, 1], vec![255; 4]),
        };
        assert!(composite.apply(fresh, &mut shell, &ctx));
        assert_eq!(shell.composite_texture().map(|t| t.1), Some([1, 1]));
        assert!(shell.composite_error().is_none());
    }
}
