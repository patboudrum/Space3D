//! Offscreen 3D viewport: renders the grid and a lit test cube into a texture that the UI shows.
//!
//! The target is `Rgba8UnormSrgb` (hardware gamma on write) with an extra `Rgba8Unorm` view so
//! egui, which expects gamma-encoded texels, can sample it directly.

use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    BindGroup, BlendState, Buffer, BufferUsages, ColorTargetState, ColorWrites, CompareFunction,
    DepthBiasState, DepthStencilState, Device, Extent3d, Face, FragmentState, FrontFace, LoadOp,
    MultisampleState, Operations, PrimitiveState, Queue, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, ShaderModuleDescriptor, ShaderSource, StencilState, StoreOp, Texture,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor, VertexState,
};

use crate::camera::Camera;
use crate::cube::{self, VERTEX_LAYOUT};
use crate::globals::{GLOBALS_SIZE, globals_bytes};

/// Format rendered into (sRGB: the GPU gamma-encodes on write).
pub const COLOR_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
/// Same texels viewed as plain bytes, for egui and CPU read-back.
pub const DISPLAY_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
/// Reversed-Z depth buffer: cleared to 0 (far), nearer fragments have larger values.
pub const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Linear clear colour, close to the UI's deepest background.
const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.0056,
    g: 0.0065,
    b: 0.0098,
    a: 1.0,
};
/// Direction towards the key light (world space, not normalized).
const LIGHT_DIR: [f32; 3] = [0.55, 0.75, 0.20];

struct Target {
    size: [u32; 2],
    color: Texture,
    color_view: TextureView,
    display_view: TextureView,
    depth_view: TextureView,
}

/// Renders the viewport scene into an offscreen texture.
pub struct ViewportRenderer {
    device: Device,
    queue: Queue,
    globals: Buffer,
    bind_group: BindGroup,
    grid_pipeline: RenderPipeline,
    mesh_pipeline: RenderPipeline,
    cube_vertices: Buffer,
    cube_indices: Buffer,
    index_count: u32,
    target: Option<Target>,
}

impl ViewportRenderer {
    /// Creates pipelines and static buffers; call [`Self::resize`] before [`Self::render`].
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let common = include_str!("../../../shaders/viewport_common.wgsl");
        let module = |label, body: &str| {
            device.create_shader_module(ShaderModuleDescriptor {
                label: Some(label),
                source: ShaderSource::Wgsl(format!("{common}\n{body}").into()),
            })
        };
        let grid_module = module("grid", include_str!("../../../shaders/grid.wgsl"));
        let mesh_module = module("mesh_lit", include_str!("../../../shaders/mesh_lit.wgsl"));

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport_globals"),
            size: GLOBALS_SIZE,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport_globals_layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport_globals_bind"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport_pipeline_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });

        let pipeline =
            |label, module: &wgpu::ShaderModule, vertex_buffers, depth_write, blend, cull| {
                device.create_render_pipeline(&RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&pipeline_layout),
                    vertex: VertexState {
                        module,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: vertex_buffers,
                    },
                    primitive: PrimitiveState {
                        front_face: FrontFace::Ccw,
                        cull_mode: cull,
                        ..Default::default()
                    },
                    depth_stencil: Some(DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(depth_write),
                        depth_compare: Some(CompareFunction::Greater),
                        stencil: StencilState::default(),
                        bias: DepthBiasState::default(),
                    }),
                    multisample: MultisampleState::default(),
                    fragment: Some(FragmentState {
                        module,
                        entry_point: Some("fs_main"),
                        compilation_options: Default::default(),
                        targets: &[Some(ColorTargetState {
                            format: COLOR_FORMAT,
                            blend,
                            write_mask: ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        let grid_pipeline = pipeline(
            "grid",
            &grid_module,
            &[],
            false,
            Some(BlendState::ALPHA_BLENDING),
            None,
        );
        let mesh_pipeline = pipeline(
            "mesh_lit",
            &mesh_module,
            &[Some(VERTEX_LAYOUT)],
            true,
            None,
            Some(Face::Back),
        );

        let (vertices, indices) = cube::geometry();
        let cube_vertices = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("cube_vertices"),
            contents: &cube::f32_bytes(&vertices),
            usage: BufferUsages::VERTEX,
        });
        let cube_indices = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("cube_indices"),
            contents: &cube::u16_bytes(&indices),
            usage: BufferUsages::INDEX,
        });
        Self {
            device: device.clone(),
            queue: queue.clone(),
            globals,
            bind_group,
            grid_pipeline,
            mesh_pipeline,
            cube_vertices,
            cube_indices,
            index_count: u32::try_from(indices.len()).expect("small index count"),
            target: None,
        }
    }

    /// Current target size in pixels, if any.
    pub fn size(&self) -> Option<[u32; 2]> {
        self.target.as_ref().map(|t| t.size)
    }

    /// (Re)creates the render target at `size` pixels (clamped to >= 1). Returns `true` if a new
    /// texture was allocated, in which case [`Self::display_view`] changed and must be re-bound.
    pub fn resize(&mut self, size: [u32; 2]) -> bool {
        let max = self.device.limits().max_texture_dimension_2d;
        let size = size.map(|s| s.clamp(1, max));
        if self.size() == Some(size) {
            return false;
        }
        let extent = Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let color = self.device.create_texture(&TextureDescriptor {
            label: Some("viewport_color"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
            view_formats: &[DISPLAY_FORMAT],
        });
        let color_view = color.create_view(&TextureViewDescriptor::default());
        let display_view = color.create_view(&TextureViewDescriptor {
            format: Some(DISPLAY_FORMAT),
            ..Default::default()
        });
        let depth = self.device.create_texture(&TextureDescriptor {
            label: Some("viewport_depth"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        self.target = Some(Target {
            size,
            color,
            color_view,
            display_view,
            depth_view: depth.create_view(&TextureViewDescriptor::default()),
        });
        true
    }

    /// View of the rendered image (gamma-encoded bytes) for sampling by the UI.
    pub fn display_view(&self) -> Option<&TextureView> {
        self.target.as_ref().map(|t| &t.display_view)
    }

    /// The colour texture (`COPY_SRC`), e.g. for read-back in tests and image export.
    pub fn color_texture(&self) -> Option<&Texture> {
        self.target.as_ref().map(|t| &t.color)
    }

    /// Renders one frame from `camera` into the target and submits it. No-op before `resize`.
    pub fn render(&mut self, camera: &Camera) {
        let Some(target) = &self.target else {
            return;
        };
        let aspect = target.size[0] as f32 / target.size[1] as f32;
        self.queue
            .write_buffer(&self.globals, 0, &globals_bytes(camera, aspect, LIGHT_DIR));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("viewport"),
            });
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("viewport_pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &target.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(CLEAR),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &target.depth_view,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(0.0),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_pipeline(&self.mesh_pipeline);
            pass.set_vertex_buffer(0, self.cube_vertices.slice(..));
            pass.set_index_buffer(self.cube_indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
            // The grid draws after opaque geometry so the depth test hides it behind the cube.
            pass.set_pipeline(&self.grid_pipeline);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}
