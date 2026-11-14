//! Bloom: what is brighter than a threshold glows (`shaders/bloom.wgsl`). The finished image is
//! reduced through a chain of half-size textures (the first keeps only the bright part), the
//! levels are added back from the smallest to the largest, and the result is added to the image.
//! Off, nothing is drawn and the image is unchanged.

use wgpu::{
    BindGroup, BindGroupLayout, BlendComponent, BlendFactor, BlendOperation, BlendState,
    ColorTargetState, ColorWrites, CommandEncoder, Device, FragmentState, LoadOp, MultisampleState,
    Operations, PipelineLayout, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, ShaderStages, StoreOp, Texture, TextureView,
    VertexState,
};

use crate::taa::HISTORY_FORMAT;
use crate::viewport::COLOR_FORMAT;

/// Most levels of the chain; the glow of the last one spreads over about 1/64 of the view.
const MAX_LEVELS: u32 = 6;

/// How many levels a target of `size` pixels gets: down to one pixel at most.
pub(crate) fn level_count(size: [u32; 2]) -> u32 {
    let smallest = size[0].min(size[1]).max(1);
    smallest.ilog2().clamp(1, MAX_LEVELS)
}

/// Size of level `i` (0 = half the target).
fn level_size(size: [u32; 2], i: u32) -> [u32; 2] {
    size.map(|s| (s >> (i + 1)).max(1))
}

/// Layout of the bind group that shows one texture and a sampler to the pass (group 1).
pub(crate) fn layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bloom_layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// The four pipelines of the effect.
pub(crate) struct BloomPipelines {
    /// Bright part, half size, replacing the level.
    first: RenderPipeline,
    /// Half size, replacing the level.
    down: RenderPipeline,
    /// Smoothed copy of a smaller level, added to the level.
    up: RenderPipeline,
    /// The largest level, added to the picture.
    composite: RenderPipeline,
}

impl BloomPipelines {
    pub fn new(device: &Device, module: &wgpu::ShaderModule, layout: &PipelineLayout) -> Self {
        let add = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        let additive = Some(BlendState {
            color: add,
            alpha: add,
        });
        let make = |label, entry, format, blend| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: VertexState {
                    module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: PrimitiveState::default(),
                depth_stencil: None,
                multisample: MultisampleState::default(),
                fragment: Some(FragmentState {
                    module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend,
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            first: make("bloom_first", "fs_first", HISTORY_FORMAT, None),
            down: make("bloom_down", "fs_down", HISTORY_FORMAT, None),
            up: make("bloom_up", "fs_up", HISTORY_FORMAT, additive),
            composite: make("bloom_composite", "fs_composite", COLOR_FORMAT, additive),
        }
    }
}

/// The chain of half-size textures for one render target size.
pub(crate) struct BloomTargets {
    levels: Vec<TextureView>,
    /// `binds[i]` shows level `i`; `from_color` shows the finished image.
    binds: Vec<BindGroup>,
    from_color: BindGroup,
    _textures: Vec<Texture>,
}

impl BloomTargets {
    /// Allocates the chain for a target of `size` pixels whose image is `color`.
    pub fn new(
        device: &Device,
        layout: &BindGroupLayout,
        size: [u32; 2],
        color: &TextureView,
    ) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bind = |view: &TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bloom_bind"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            })
        };
        let textures: Vec<Texture> = (0..level_count(size))
            .map(|i| {
                let [width, height] = level_size(size, i);
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("bloom_level"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: HISTORY_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
            })
            .collect();
        let levels: Vec<TextureView> = textures
            .iter()
            .map(|t| t.create_view(&wgpu::TextureViewDescriptor::default()))
            .collect();
        Self {
            binds: levels.iter().map(&bind).collect(),
            from_color: bind(color),
            levels,
            _textures: textures,
        }
    }

    /// Records the whole effect, adding the glow to `color`.
    pub fn encode(
        &self,
        encoder: &mut CommandEncoder,
        pipelines: &BloomPipelines,
        globals: &BindGroup,
        color: &TextureView,
    ) {
        let n = self.levels.len();
        draw(
            encoder,
            &self.levels[0],
            true,
            &pipelines.first,
            globals,
            &self.from_color,
        );
        for i in 1..n {
            draw(
                encoder,
                &self.levels[i],
                true,
                &pipelines.down,
                globals,
                &self.binds[i - 1],
            );
        }
        for i in (0..n - 1).rev() {
            draw(
                encoder,
                &self.levels[i],
                false,
                &pipelines.up,
                globals,
                &self.binds[i + 1],
            );
        }
        draw(
            encoder,
            color,
            false,
            &pipelines.composite,
            globals,
            &self.binds[0],
        );
    }
}

/// One full-screen pass into `target`, reading `source`.
fn draw(
    encoder: &mut CommandEncoder,
    target: &TextureView,
    clear: bool,
    pipeline: &RenderPipeline,
    globals: &BindGroup,
    source: &BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("bloom_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: if clear {
                    LoadOp::Clear(wgpu::Color::BLACK)
                } else {
                    LoadOp::Load
                },
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, globals, &[]);
    pass.set_bind_group(1, source, &[]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chain_is_as_deep_as_the_target_allows() {
        assert_eq!(level_count([1, 1]), 1);
        assert_eq!(level_count([64, 48]), 5);
        assert_eq!(level_count([1920, 1080]), MAX_LEVELS);
        assert_eq!(level_count([4096, 16]), 4);
    }

    #[test]
    fn levels_halve_and_never_vanish() {
        assert_eq!(level_size([100, 50], 0), [50, 25]);
        assert_eq!(level_size([100, 50], 2), [12, 6]);
        assert_eq!(level_size([3, 1], 4), [1, 1]);
    }
}
