//! The post-processing state of the renderer: bloom and temporal anti-aliasing (see `bloom.rs`
//! and `taa.rs`). Their textures are only allocated once the effect is first asked for, and
//! dropped when the target is resized.

use space3d_spacekit::{PostParams, taa_jitter};
use wgpu::{BindGroup, CommandEncoder, Device, Queue, TextureView};

use crate::bloom::BloomTargets;
use crate::camera::Camera;
use crate::dof;
use crate::pipelines::Pipelines;
use crate::taa::{Previous, TaaTargets};
use crate::target::Target;

/// What the shaders need of the post-processing this frame (`post0` and `post1` of the globals).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct PostUniform {
    /// The shift of the projection, in NDC units (0 without TAA).
    pub jitter: [f32; 2],
    /// Counter that moves the noise of the other passes (0 without TAA).
    pub frame: f32,
    /// Bloom: threshold, intensity and spread of the levels; 0 intensity when off.
    pub bloom: [f32; 3],
    /// Bloom on.
    pub bloom_on: bool,
}

impl PostUniform {
    /// The two `vec4` of the globals block.
    pub fn floats(&self) -> [f32; 8] {
        [
            self.jitter[0],
            self.jitter[1],
            self.frame,
            0.0,
            self.bloom[0],
            self.bloom[1],
            self.bloom[2],
            f32::from(self.bloom_on),
        ]
    }
}

/// Bloom and TAA, with what the TAA remembers from the previous frame.
#[derive(Default)]
pub(crate) struct PostFx {
    taa: Option<TaaTargets>,
    bloom: Option<BloomTargets>,
    /// The previous frame's view, `None` when there is no usable history.
    previous: Option<Previous>,
    /// Number of frames drawn with TAA since it was turned on.
    frame: u32,
    /// The history texture the next resolve reads.
    read: usize,
}

impl PostFx {
    /// Forgets everything: the target was recreated.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Starts a frame: the uniform to draw it with. With TAA this advances the jitter; without,
    /// whatever the TAA remembered is dropped, so turning it back on starts from a clean history.
    pub fn begin(&mut self, post: &PostParams, size: [u32; 2]) -> PostUniform {
        let mut uniform = PostUniform {
            bloom: [
                post.bloom_threshold,
                post.bloom_intensity,
                post.bloom_spread(),
            ],
            bloom_on: post.bloom,
            ..PostUniform::default()
        };
        if !post.bloom {
            self.bloom = None;
        }
        if post.taa {
            self.frame = self.frame.wrapping_add(1);
            let [x, y] = taa_jitter(self.frame);
            uniform.jitter = [
                x * 2.0 / size[0].max(1) as f32,
                y * 2.0 / size[1].max(1) as f32,
            ];
            uniform.frame = (self.frame % 1024) as f32;
        } else {
            self.frame = 0;
            self.previous = None;
            self.taa = None;
        }
        uniform
    }

    /// The end of a frame, once the scene and its overlays are drawn into `scene_view`: the TAA
    /// resolve, the depth-of-field blur if `blur`, the grid (when `any` full-screen effect moved
    /// it out of the main pass, and `grid` is on) and the bloom, ending in the visible texture.
    pub fn finish(
        &mut self,
        (device, queue, encoder): (&Device, &Queue, &mut CommandEncoder),
        (pipelines, globals): (&Pipelines, &BindGroup),
        (target, camera): (&Target, &Camera),
        (post, scene_view, blur, any, grid): (&PostParams, &TextureView, bool, bool, bool),
    ) {
        let taa = post.taa;
        if taa {
            // The grid joins the picture before the resolve, with its depth: tested against the
            // shifted depth after it, it would blink along the silhouettes, and without a depth
            // the resolve would drag it along when the camera moves.
            let depth = &target.depth_view;
            if grid {
                dof::encode_grid(encoder, &pipelines.grid_taa, globals, scene_view, depth);
            }
            self.resolve(
                (device, queue, encoder),
                (pipelines, globals),
                (target, camera),
                (post, blur),
            );
        }
        if blur {
            // What the blur reads: the resolved picture with TAA, else the scene as drawn.
            let source = self.dof_bind().filter(|_| taa).unwrap_or(&target.dof_bind);
            dof::finish(encoder, pipelines, globals, (target, source), !taa && grid);
        } else if any && !taa && grid {
            let (color, depth) = (&target.color_view, &target.depth_view);
            dof::encode_grid(encoder, &pipelines.grid, globals, color, depth);
        }
        if post.bloom {
            self.bloom(
                (device, encoder),
                (pipelines, globals),
                target,
                &target.color_view,
            );
        }
    }

    /// Resolves the scene (drawn in `target.scene_view`) into the visible texture, or into a
    /// texture for the depth-of-field blur to read when `blur` (see [`Self::dof_bind`]).
    pub fn resolve(
        &mut self,
        (device, queue, encoder): (&Device, &Queue, &mut CommandEncoder),
        (pipelines, globals): (&Pipelines, &BindGroup),
        (target, camera): (&Target, &Camera),
        (post, blur): (&PostParams, bool),
    ) {
        let taa = self
            .taa
            .get_or_insert_with(|| TaaTargets::new(device, pipelines, target));
        let out = if blur {
            &taa.out_view
        } else {
            &target.color_view
        };
        let aspect = target.size[0] as f32 / target.size[1].max(1) as f32;
        taa.encode(
            (encoder, queue),
            &pipelines.taa,
            globals,
            self.read,
            out,
            (camera.eye(), self.previous.as_ref(), post.taa_feedback),
        );
        self.previous = Some(Previous {
            view_proj: camera.view_proj(aspect),
            eye: camera.eye(),
        });
        self.read = 1 - self.read;
    }

    /// What the depth-of-field blur reads after a [`Self::resolve`] with `blur`.
    pub fn dof_bind(&self) -> Option<&BindGroup> {
        self.taa.as_ref().map(|t| &t.dof_bind)
    }

    /// Adds the bloom to `color` (the finished image of `target`).
    pub fn bloom(
        &mut self,
        (device, encoder): (&Device, &mut CommandEncoder),
        (pipelines, globals): (&Pipelines, &BindGroup),
        target: &Target,
        color: &TextureView,
    ) {
        let chain = self.bloom.get_or_insert_with(|| {
            BloomTargets::new(
                device,
                &pipelines.bloom_layout,
                target.size,
                &target.color_view,
            )
        });
        chain.encode(encoder, &pipelines.bloom, globals, color);
    }
}
