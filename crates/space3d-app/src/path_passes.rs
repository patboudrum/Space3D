//! The tracer's data passes (depth, normal, emission, node identifier, ambient occlusion) as
//! pictures for the render preview, computed on a worker thread: the interface never waits for
//! them. They look through the scene and camera of the render they belong to.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use space3d_compositor::encode_id;
use space3d_pathtracer::{AoOptions, Passes, PathTracer, PtCamera, PtScene, RenderOptions, srgb8};
use space3d_ui::{AoParams, RenderFailure, RenderView};

use crate::path_render::{SourcePicture, pt_failure};

/// Rays per pixel of the occlusion pass: a preview, so few.
const AO_SAMPLES: u32 = 8;

/// The five passes as RGBA8 pictures of the render's size, and as linear values for the
/// compositor.
pub struct PassImages {
    linear: LinearPasses,
    depth: Vec<u8>,
    normal: Vec<u8>,
    emission: Vec<u8>,
    id: Vec<u8>,
    ao: Vec<u8>,
}

/// The passes as the compositor reads them: linear RGBA floats, row by row from the top.
struct LinearPasses {
    size: [u32; 2],
    depth: Vec<f32>,
    normal: Vec<f32>,
    emission: Vec<f32>,
    id: Vec<f32>,
    ao: Vec<f32>,
}

impl PassImages {
    /// The pass a compositing source is named after (see `SOURCE_NAMES`), as a picture.
    pub fn source(&self, name: &str) -> Option<SourcePicture> {
        let l = &self.linear;
        let rgba = match name {
            "depth" => &l.depth,
            "normal" => &l.normal,
            "emission" => &l.emission,
            "id" => &l.id,
            "ao" => &l.ao,
            _ => return None,
        };
        Some(SourcePicture {
            size: l.size,
            rgba: rgba.clone(),
        })
    }

    /// The picture of `view` (`None` for the image itself, which is not a pass).
    pub fn picture(&self, view: RenderView) -> Option<&[u8]> {
        match view {
            RenderView::Image => None,
            RenderView::Depth => Some(&self.depth),
            RenderView::Normal => Some(&self.normal),
            RenderView::Emission => Some(&self.emission),
            RenderView::Id => Some(&self.id),
            RenderView::Ao => Some(&self.ao),
        }
    }
}

/// The passes of a render: not drawn until a view asks for them.
pub enum PassState {
    /// Not asked for yet.
    Idle,
    /// Being drawn.
    Busy(PassJob),
    /// Drawn.
    Ready(Box<PassImages>),
    /// Could not be drawn (reported once).
    Failed,
}

/// What [`PassState::advance`] needs to start the drawing: tracer, scene, camera, image size,
/// tile side, occlusion settings.
pub type PassSource<'a> = (
    &'a Arc<PathTracer>,
    &'a Arc<PtScene>,
    PtCamera,
    [u32; 2],
    u32,
    AoParams,
);

impl PassState {
    /// Starts the drawing when `wanted` and not started, collects it once done. Returns why
    /// it failed, once.
    pub fn advance(&mut self, wanted: bool, source: PassSource) -> Option<RenderFailure> {
        if wanted && matches!(self, Self::Idle) {
            let (tracer, scene, camera, size, tile, ao) = source;
            *self = Self::Busy(PassJob::spawn(
                tracer.clone(),
                scene.clone(),
                camera,
                size,
                tile,
                ao,
            ));
        }
        let Self::Busy(work) = self else {
            return None;
        };
        match work.poll()? {
            Ok(images) => {
                *self = Self::Ready(Box::new(images));
                None
            }
            Err(error) => {
                *self = Self::Failed;
                Some(error)
            }
        }
    }

    /// Whether the passes are being drawn.
    pub fn busy(&self) -> bool {
        matches!(self, Self::Busy(_))
    }

    /// Whether the passes could not be drawn.
    pub fn failed(&self) -> bool {
        matches!(self, Self::Failed)
    }

    /// The pass a compositing source is named after, once the passes are drawn.
    pub fn source(&self, name: &str) -> Option<SourcePicture> {
        match self {
            Self::Ready(images) => images.source(name),
            _ => None,
        }
    }

    /// Whether the passes are drawn.
    pub fn ready(&self) -> bool {
        matches!(self, Self::Ready(_))
    }

    /// The picture of `view` once the passes are drawn.
    pub fn picture(&self, view: RenderView) -> Option<&[u8]> {
        match self {
            Self::Ready(images) => images.picture(view),
            _ => None,
        }
    }
}

/// Passes being computed on a worker thread.
pub struct PassJob {
    receiver: Receiver<Result<PassImages, RenderFailure>>,
}

impl PassJob {
    /// Starts drawing the passes of `scene` seen by `camera` at `size`. The occlusion radius is
    /// `ao`'s, or (automatic) a share of the typical distance to what the camera sees.
    pub fn spawn(
        tracer: Arc<PathTracer>,
        scene: Arc<PtScene>,
        camera: PtCamera,
        size: [u32; 2],
        tile: u32,
        ao: AoParams,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let work = move || {
            let options = RenderOptions {
                size,
                tile,
                samples: AO_SAMPLES,
                ..RenderOptions::default()
            };
            let result = compute(&tracer, &scene, &camera, &options, &ao);
            // The receiver is gone when the render was replaced: nobody wants the result.
            let _ = sender.send(result);
        };
        if let Err(err) = thread::Builder::new()
            .name("path-passes".into())
            .spawn(work)
        {
            // The closure (and its sender) is dropped: `poll` then reports the failure.
            tracing::error!("cannot start the passes thread: {err}");
        }
        Self { receiver }
    }

    /// The result once it is there; `None` while the worker is busy.
    pub fn poll(&self) -> Option<Result<PassImages, RenderFailure>> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(RenderFailure::PassesStopped)),
        }
    }
}

fn compute(
    tracer: &PathTracer,
    scene: &PtScene,
    camera: &PtCamera,
    options: &RenderOptions,
    ao: &AoParams,
) -> Result<PassImages, RenderFailure> {
    let passes = tracer
        .passes(scene, camera, options)
        .map_err(|e| pt_failure(&e))?;
    let radius = ao.reach(typical_depth(&passes.depth).unwrap_or(1.0));
    let occlusion = tracer
        .ambient_occlusion(
            scene,
            camera,
            options,
            &AoOptions {
                radius: radius as f32,
                intensity: ao.intensity,
            },
        )
        .map_err(|e| pt_failure(&e))?;
    Ok(images(&passes, &occlusion))
}

/// Median distance of what is seen: stands for the camera's orbit distance, which the tracer
/// does not know, to scale the automatic occlusion radius.
fn typical_depth(depth: &[f32]) -> Option<f64> {
    let mut seen: Vec<f32> = depth.iter().copied().filter(|d| d.is_finite()).collect();
    let mid = seen.len() / 2;
    (!seen.is_empty()).then(|| f64::from(*seen.select_nth_unstable_by(mid, f32::total_cmp).1))
}

/// The passes as pictures (see [`PassImages`]).
pub fn images(passes: &Passes, occlusion: &[f32]) -> PassImages {
    let rgba = |f: &mut dyn FnMut(usize) -> [u8; 3]| -> Vec<u8> {
        (0..passes.depth.len())
            .flat_map(|i| {
                let [r, g, b] = f(i);
                [r, g, b, 255]
            })
            .collect()
    };
    let gray = |v: f32| {
        let g = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        [g, g, g]
    };
    // Near is bright, far is dark; nothing is black.
    let (near, far) = passes
        .depth
        .iter()
        .filter(|d| d.is_finite())
        .fold((f32::INFINITY, 0.0_f32), |(a, b), &d| (a.min(d), b.max(d)));
    let span = (far - near).max(f32::EPSILON);
    let depth = rgba(&mut |i| {
        let d = passes.depth[i];
        gray(if d.is_finite() {
            0.1 + 0.9 * (1.0 - (d - near) / span)
        } else {
            0.0
        })
    });
    let normal = rgba(&mut |i| {
        passes.normal[i].map(|c| ((c * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
    });
    let emission = srgb8(
        &passes
            .emission
            .iter()
            .map(|e| [e[0], e[1], e[2], 1.0])
            .collect::<Vec<_>>(),
    );
    let id = rgba(&mut |i| id_color(passes.id[i]));
    let ao = rgba(&mut |i| gray(occlusion[i]));
    PassImages {
        linear: linear(passes, occlusion),
        depth,
        normal,
        emission,
        id,
        ao,
    }
}

/// The passes as linear RGBA. Depth is the distance in every colour channel, with an alpha of
/// 0 where nothing is seen (and a distance of 0 there); normals are the vectors themselves;
/// an identifier is its three bytes (see [`encode_id`]), exact, for the compositor's masks.
fn linear(passes: &Passes, occlusion: &[f32]) -> LinearPasses {
    let gray = |v: f32| [v, v, v, 1.0];
    let each = |f: &dyn Fn(usize) -> [f32; 4]| -> Vec<f32> {
        (0..passes.depth.len()).flat_map(f).collect()
    };
    LinearPasses {
        size: passes.size,
        depth: each(&|i| {
            let d = passes.depth[i];
            if d.is_finite() {
                [d, d, d, 1.0]
            } else {
                [0.0; 4]
            }
        }),
        normal: each(&|i| {
            let [x, y, z] = passes.normal[i];
            [x, y, z, 1.0]
        }),
        emission: each(&|i| {
            let [r, g, b] = passes.emission[i];
            [r, g, b, 1.0]
        }),
        id: each(&|i| {
            let [r, g, b] = encode_id(passes.id[i]);
            [r, g, b, 1.0]
        }),
        ao: each(&|i| gray(occlusion[i])),
    }
}

/// A colour for an identifier: the same number always has the same one, neighbours differ
/// (golden-ratio hue steps); zero ("nothing") is black.
pub fn id_color(id: u32) -> [u8; 3] {
    if id == 0 {
        return [0, 0, 0];
    }
    let hue = (f64::from(id) * 0.618_033_988_749_895).fract();
    let (s, v) = (0.65, 0.95);
    let h = hue * 6.0;
    let (i, f) = (h.floor() as u32, h.fract());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [r, g, b].map(|c| (c * 255.0 + 0.5) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passes() -> Passes {
        Passes {
            size: [2, 2],
            depth: vec![1.0, 3.0, f32::INFINITY, 2.0],
            normal: vec![[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0; 3], [0.0, -1.0, 0.0]],
            emission: vec![[0.0; 3], [2.0, 0.5, 0.0], [0.0; 3], [0.0; 3]],
            id: vec![1, 2, 0, 1],
        }
    }

    #[test]
    fn depth_is_bright_near_dark_far_and_black_where_nothing_is_seen() {
        let im = images(&passes(), &[1.0; 4]);
        let d = im.picture(RenderView::Depth).unwrap();
        let px = |i: usize| d[i * 4];
        assert!(
            px(0) > px(3) && px(3) > px(1),
            "{} {} {}",
            px(0),
            px(3),
            px(1)
        );
        assert_eq!(px(2), 0);
        assert!(d.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn normals_map_to_the_unit_cube_and_nothing_is_mid_gray_free() {
        let im = images(&passes(), &[1.0; 4]);
        let n = im.picture(RenderView::Normal).unwrap();
        assert_eq!(&n[0..3], &[128, 128, 255]);
        assert_eq!(&n[4..7], &[255, 128, 128]);
        assert_eq!(&n[12..15], &[128, 0, 128]);
    }

    #[test]
    fn emission_is_clipped_and_ao_is_the_visibility() {
        let im = images(&passes(), &[1.0, 0.5, 0.0, 0.25]);
        let e = im.picture(RenderView::Emission).unwrap();
        assert_eq!(&e[4..8], &[255, 188, 0, 255]);
        let ao = im.picture(RenderView::Ao).unwrap();
        assert_eq!((ao[0], ao[4], ao[8], ao[12]), (255, 128, 0, 64));
    }

    #[test]
    fn identifiers_keep_one_colour_each_and_zero_is_black() {
        let im = images(&passes(), &[1.0; 4]);
        let id = im.picture(RenderView::Id).unwrap();
        assert_eq!(&id[0..3], &id[12..15], "the same node, the same colour");
        assert_ne!(&id[0..3], &id[4..7]);
        assert_eq!(&id[8..11], &[0, 0, 0]);
        assert_ne!(id_color(1), id_color(2));
    }

    #[test]
    fn the_compositor_reads_the_passes_as_linear_values() {
        let im = images(&passes(), &[1.0, 0.5, 0.0, 0.25]);
        let depth = im.source("depth").unwrap();
        assert_eq!(depth.size, [2, 2]);
        assert_eq!(depth.rgba.len(), 16);
        assert_eq!(&depth.rgba[4..8], &[3.0, 3.0, 3.0, 1.0]);
        assert_eq!(&depth.rgba[8..12], &[0.0; 4], "nothing seen: no coverage");
        let normal = im.source("normal").unwrap();
        assert_eq!(
            &normal.rgba[12..16],
            &[0.0, -1.0, 0.0, 1.0],
            "not mapped to 0..1"
        );
        assert_eq!(
            &im.source("emission").unwrap().rgba[4..8],
            &[2.0, 0.5, 0.0, 1.0]
        );
        assert_eq!(&im.source("ao").unwrap().rgba[4..8], &[0.5, 0.5, 0.5, 1.0]);
        let id = im.source("id").unwrap().rgba;
        assert_eq!(&id[0..4], &id[12..16]);
        assert_ne!(&id[0..4], &id[4..8]);
        assert_eq!(&id[8..11], &[0.0; 3]);
        assert!(im.source("image").is_none() && im.source("nope").is_none());
    }

    #[test]
    fn the_image_is_not_a_pass_and_the_typical_depth_is_the_median() {
        assert!(
            images(&passes(), &[1.0; 4])
                .picture(RenderView::Image)
                .is_none()
        );
        assert_eq!(typical_depth(&passes().depth), Some(2.0));
        assert_eq!(typical_depth(&[f32::INFINITY]), None);
    }
}
