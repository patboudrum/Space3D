//! The thread that evaluates compositing graphs: the interface hands it a graph and a picture
//! and keeps drawing; the result (an 8-bit sRGB picture) comes back through a channel.
//!
//! Only the newest job counts: while the worker is busy, jobs pile up and all but the last are
//! dropped, so dragging a slider never builds a backlog.

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

use egui::Context;
use space3d_compositor::{Compositor, Graph, SourceImage};
use space3d_ui::ImageFailure;

use super::export::{self, ExportJob, Exported};
use crate::path_render::SourcePicture;

/// One evaluation to run.
pub struct Job {
    /// Tells the reply apart from those of older jobs.
    pub id: u64,
    /// The graph, as it was when the job was made.
    pub graph: Graph,
    /// The pictures the graph's source nodes read, by name (the render's, the tracer's passes).
    pub sources: Vec<(String, SourcePicture)>,
}

/// What an evaluation produced.
pub enum Outcome {
    /// The composited picture: size and RGBA8 (sRGB, straight alpha).
    Picture([u32; 2], Vec<u8>),
    /// The graph could not be evaluated (or the picture read back).
    Failed(ImageFailure),
    /// An export finished: the files written, or why it failed.
    Exported(Result<Exported, ImageFailure>),
}

/// What the interface asks of the thread.
enum Request {
    /// Evaluate for the preview (only the newest counts).
    Preview(Job),
    /// Evaluate and write files (every one is done).
    Export(Box<ExportJob>),
}

/// The answer to a [`Job`].
pub struct Reply {
    /// The `id` of the job.
    pub id: u64,
    /// Its result.
    pub outcome: Outcome,
}

/// What [`Worker::poll`] found.
pub enum Poll {
    /// Nothing yet.
    Empty,
    /// A result.
    Reply(Reply),
    /// The thread is gone (it panicked, for instance on a lost device).
    Stopped,
}

/// A running evaluation thread.
pub struct Worker {
    /// `None` once dropped: closing the channel ends the thread.
    jobs: Option<Sender<Request>>,
    replies: Receiver<Reply>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// Starts the thread on this device. `ctx` is asked to repaint whenever a result is ready.
    pub fn spawn(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ctx: &Context,
    ) -> Result<Self, std::io::Error> {
        let (jobs, job_rx) = mpsc::channel::<Request>();
        let (reply_tx, replies) = mpsc::channel();
        let (device, queue, ctx) = (device.clone(), queue.clone(), ctx.clone());
        let thread = thread::Builder::new()
            .name("compositor".into())
            .spawn(move || {
                // Built here, on first use: a GPU that cannot run it costs nothing elsewhere.
                let mut compositor: Option<Compositor> = None;
                while let Ok(first) = job_rx.recv() {
                    // Only the newest preview is worth evaluating; every export is.
                    let mut preview = None;
                    let mut exports = Vec::new();
                    let mut next = Some(first);
                    while let Some(request) = next {
                        match request {
                            Request::Preview(job) => preview = Some(job),
                            Request::Export(job) => exports.push(job),
                        }
                        next = job_rx.try_recv().ok();
                    }
                    let compositor =
                        compositor.get_or_insert_with(|| Compositor::new(&device, &queue));
                    let mut replies = Vec::new();
                    for job in exports {
                        replies.push(Reply {
                            id: 0,
                            outcome: Outcome::Exported(export::run(compositor, &job)),
                        });
                    }
                    if let Some(job) = preview {
                        replies.push(Reply {
                            id: job.id,
                            outcome: evaluate(compositor, &job),
                        });
                    }
                    for reply in replies {
                        if reply_tx.send(reply).is_err() {
                            return; // nobody is listening any more
                        }
                    }
                    ctx.request_repaint();
                }
            })?;
        Ok(Self {
            jobs: Some(jobs),
            replies,
            thread: Some(thread),
        })
    }

    /// Queues a job. Returns whether the thread is still there to take it.
    pub fn send(&self, job: Job) -> bool {
        self.request(Request::Preview(job))
    }

    /// Queues an export (it is never dropped for a newer job). Returns whether the thread is
    /// still there to take it.
    pub fn send_export(&self, job: ExportJob) -> bool {
        self.request(Request::Export(Box::new(job)))
    }

    fn request(&self, request: Request) -> bool {
        self.jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(request).is_ok())
    }

    /// The next result, if there is one. Never waits.
    pub fn poll(&self) -> Poll {
        match self.replies.try_recv() {
            Ok(reply) => Poll::Reply(reply),
            Err(TryRecvError::Empty) => Poll::Empty,
            Err(TryRecvError::Disconnected) => Poll::Stopped,
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // The thread leaves its loop once the channel is closed; an evaluation in flight ends
        // first (it is short).
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The pictures of `sources` as the compositor reads them.
pub fn images(sources: &[(String, SourcePicture)]) -> Vec<SourceImage<'_>> {
    sources
        .iter()
        .map(|(name, picture)| SourceImage {
            name,
            size: picture.size,
            rgba: &picture.rgba,
        })
        .collect()
}

fn evaluate(compositor: &Compositor, job: &Job) -> Outcome {
    let images = images(&job.sources);
    match compositor
        .evaluate(&job.graph, &images)
        .and_then(|done| Ok((done.size(), done.read_srgb8()?)))
    {
        Ok((size, bytes)) => Outcome::Picture(size, bytes),
        Err(err) => Outcome::Failed(err.into()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use space3d_compositor::{CompositeError, NodeKind};

    use super::*;
    use crate::path_render_tests::device;

    fn job(id: u64, graph: Graph) -> Job {
        Job {
            id,
            graph,
            // A pixel pair with some colour: (0.5, 0.2, 0.1).
            sources: vec![(
                "image".into(),
                SourcePicture {
                    size: [2, 1],
                    rgba: [0.5, 0.2, 0.1, 1.0].repeat(2),
                },
            )],
        }
    }

    /// The graph `image → saturation(amount) → output`.
    fn grey(amount: f32) -> Graph {
        let mut graph = Graph::default();
        let saturation = graph
            .nodes()
            .iter()
            .find(|n| matches!(n.kind, NodeKind::Saturation { .. }))
            .map(|n| n.id)
            .unwrap();
        graph
            .set_kind(saturation, NodeKind::Saturation { amount })
            .unwrap();
        graph
    }

    fn wait_for(worker: &Worker, id: u64) -> Reply {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            match worker.poll() {
                Poll::Reply(reply) if reply.id == id => return reply,
                Poll::Reply(_) | Poll::Empty => {}
                Poll::Stopped => panic!("the worker stopped"),
            }
            assert!(Instant::now() < end, "no reply for job {id}");
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn the_newest_job_wins_and_a_bad_graph_does_not_stop_the_worker() {
        let Some((device, queue)) = device() else {
            return;
        };
        let worker = Worker::spawn(&device, &queue, &Context::default()).unwrap();
        // Three jobs at once: whatever is skipped, the last one is answered.
        for id in 1..=3 {
            let amount = if id == 3 { 0.0 } else { 1.0 };
            assert!(worker.send(job(id, grey(amount))));
        }
        let Outcome::Picture(size, bytes) = wait_for(&worker, 3).outcome else {
            panic!("the evaluation failed");
        };
        assert_eq!(size, [2, 1]);
        // Saturation 0: the pixel is grey (its three channels agree).
        assert!(bytes[0] == bytes[1] && bytes[1] == bytes[2], "{bytes:?}");
        // A graph without an output fails…
        let mut empty = Graph::default();
        let output = empty.output().unwrap();
        empty.remove(output).unwrap();
        assert!(worker.send(job(4, empty)));
        let Outcome::Failed(why) = wait_for(&worker, 4).outcome else {
            panic!("an empty graph cannot be evaluated");
        };
        assert!(
            matches!(why, ImageFailure::Composite(CompositeError::NoOutput)),
            "{why:?}"
        );
        // …and the worker is still there for the next job.
        assert!(worker.send(job(5, grey(1.0))));
        let Outcome::Picture(_, bytes) = wait_for(&worker, 5).outcome else {
            panic!("the worker did not recover");
        };
        assert!(bytes[0] > bytes[1], "colour kept at full saturation");
    }

    #[test]
    fn dropping_the_worker_ends_its_thread() {
        let Some((device, queue)) = device() else {
            return;
        };
        let worker = Worker::spawn(&device, &queue, &Context::default()).unwrap();
        assert!(worker.send(job(1, grey(1.0))));
        drop(worker); // joins: the test hangs if the thread never leaves its loop
    }
}
