//! Writing the compositing result to files (EXR / PNG / JPEG), and the tracer's passes next to
//! it. The evaluation and the writing run on the compositor's thread; the interface only asks.

use std::path::{Path, PathBuf};

use egui::Context;
use space3d_compositor::{Compositor, Graph, SOURCE_NAMES, is_pass_source};
use space3d_io::{ImageFormat, ImageOptions, Transfer, write_image};
use space3d_ui::{CompositeExport, Shell};

use super::Composite;
use super::worker::images;
use crate::path_render::{PathRender, SourcePicture};

/// One export to run: the graph on its sources, then the passes as they are.
pub struct ExportJob {
    /// The graph, as it was when the export was asked for.
    pub graph: Graph,
    /// The pictures the graph's source nodes read.
    pub sources: Vec<(String, SourcePicture)>,
    /// The tracer's passes to write by themselves, by source name.
    pub passes: Vec<(String, SourcePicture)>,
    /// The file of the composited picture.
    pub path: PathBuf,
    /// Its format and quality.
    pub options: ImageOptions,
}

/// What an export wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct Exported {
    /// The file of the composited picture.
    pub path: PathBuf,
    /// Its size in pixels.
    pub size: [u32; 2],
    /// How many files were written (the picture and its passes).
    pub files: usize,
}

/// Where a pass goes: next to the picture, `name.depth.exr`.
pub fn pass_path(path: &Path, pass: &str) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{stem}.{pass}.exr"))
}

/// Evaluates and writes. A failure removes every file this export wrote.
pub fn run(compositor: &Compositor, job: &ExportJob) -> Result<Exported, String> {
    let done = compositor
        .evaluate(&job.graph, &images(&job.sources))
        .map_err(|e| e.to_string())?;
    let size = done.size();
    let rgba = done.read_linear().map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    let mut write = |path: PathBuf, size, rgba: &[f32], options| {
        write_image(&path, size, rgba, options).map_err(|e| e.to_string())?;
        written.push(path);
        Ok::<(), String>(())
    };
    let mut outcome = write(job.path.clone(), size, &rgba, job.options);
    // Passes are data: full floats, nothing curved (identifiers stay exact, depth in units).
    let data = ImageOptions {
        format: ImageFormat::Exr32,
        transfer: Transfer::Linear,
        ..job.options
    };
    for (name, picture) in &job.passes {
        if outcome.is_err() {
            break;
        }
        outcome = write(
            pass_path(&job.path, name),
            picture.size,
            &picture.rgba,
            data,
        );
    }
    match outcome {
        Ok(()) => Ok(Exported {
            path: job.path.clone(),
            size,
            files: written.len(),
        }),
        Err(err) => {
            written.iter().for_each(|p| {
                let _ = std::fs::remove_file(p);
            });
            Err(err)
        }
    }
}

/// The pictures the sources `names` stand for (an unknown name is left out: the evaluation
/// reports it as a missing source).
pub fn gather(names: &[String], render: &PathRender) -> Vec<(String, SourcePicture)> {
    names
        .iter()
        .filter_map(|name| {
            let picture = if name == space3d_compositor::IMAGE_SOURCE {
                render.source_picture()
            } else {
                render.source_pass(name)
            };
            Some((name.clone(), picture?))
        })
        .collect()
}

impl Composite {
    /// Hands the request to the compositor's thread; says at once if it cannot be done.
    pub(super) fn export(
        &mut self,
        request: CompositeExport,
        shell: &mut Shell,
        render: &PathRender,
        ctx: &Context,
    ) {
        match self.export_job(&request, shell, render, ctx) {
            Ok(job) => {
                if self.worker.as_ref().is_some_and(|w| w.send_export(job)) {
                    self.exporting += 1;
                } else {
                    self.lost_worker(shell);
                    shell.image_failed(&"the compositing thread stopped");
                }
            }
            Err(why) => shell.image_failed(&why),
        }
    }

    fn export_job(
        &mut self,
        request: &CompositeExport,
        shell: &Shell,
        render: &PathRender,
        ctx: &Context,
    ) -> Result<ExportJob, String> {
        let graph = shell.composite_graph().clone();
        let names: Vec<String> = graph
            .source_names()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let needs_passes = names.iter().any(|n| is_pass_source(n));
        if (needs_passes || request.passes)
            && let Some(why) = render.passes_unavailable()
        {
            return Err(why.to_owned());
        }
        if (needs_passes || request.passes) && !render.passes_ready() {
            return Err("the passes are still being drawn".to_owned());
        }
        if render.source_picture().is_none() {
            return Err("there is no render to composite yet".to_owned());
        }
        let passes = if request.passes {
            SOURCE_NAMES
                .iter()
                .filter(|n| is_pass_source(n))
                .filter_map(|n| Some((n.to_string(), render.source_pass(n)?)))
                .collect()
        } else {
            Vec::new()
        };
        self.ensure_worker(ctx)?;
        Ok(ExportJob {
            sources: gather(&names, render),
            graph,
            passes,
            path: request.path.clone(),
            options: request.options,
        })
    }
}
