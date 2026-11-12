//! Offscreen 3D viewport: renders the grid and the scene meshes into a texture that the UI shows.
//!
//! The target is `Rgba8UnormSrgb` (hardware gamma on write) with an extra `Rgba8Unorm` view so
//! egui, which expects gamma-encoded texels, can sample it directly.

use std::collections::HashMap;

use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    BindGroup, Buffer, BufferUsages, Device, Extent3d, LoadOp, Operations, Queue,
    RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp,
    Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView,
    TextureViewDescriptor,
};

use crate::camera::Camera;
use crate::globals::{GLOBALS_SIZE, globals_bytes};
use crate::material::{MaterialBuffers, MaterialParams};
use crate::mesh::{DrawObject, MeshKey, OBJECT_SIZE, object_bytes, u32_bytes, vertex_bytes};
use crate::pipelines::Pipelines;
use space3d_mesh::FlatMesh;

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

struct GpuMesh {
    vertices: Buffer,
    indices: Buffer,
    index_count: u32,
    closed: bool,
}

/// Per-object uniform blocks, one dynamic-offset slot each; grows on demand.
struct ObjectSlots {
    buffer: Buffer,
    bind_group: BindGroup,
    capacity: usize,
}

/// Renders the viewport scene into an offscreen texture.
pub struct ViewportRenderer {
    device: Device,
    queue: Queue,
    globals: Buffer,
    globals_bind: BindGroup,
    pipelines: Pipelines,
    meshes: HashMap<MeshKey, GpuMesh>,
    materials: Vec<MaterialParams>,
    material_buffers: MaterialBuffers,
    slots: ObjectSlots,
    slot_stride: u64,
    target: Option<Target>,
}

impl ViewportRenderer {
    /// Creates pipelines and static buffers; call [`Self::resize`] before [`Self::render`].
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let pipelines = Pipelines::new(device);
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport_globals"),
            size: GLOBALS_SIZE,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport_globals_bind"),
            layout: &pipelines.globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let slot_stride = OBJECT_SIZE.div_ceil(alignment) * alignment;
        let slots = Self::make_slots(device, &pipelines, slot_stride, 16);
        let material_buffers = MaterialBuffers::new(device, &pipelines.material_layout);
        Self {
            device: device.clone(),
            queue: queue.clone(),
            globals,
            globals_bind,
            pipelines,
            meshes: HashMap::new(),
            materials: Vec::new(),
            material_buffers,
            slots,
            slot_stride,
            target: None,
        }
    }

    fn make_slots(
        device: &Device,
        pipelines: &Pipelines,
        stride: u64,
        capacity: usize,
    ) -> ObjectSlots {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport_objects"),
            size: stride * capacity as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport_objects_bind"),
            layout: &pipelines.object_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(OBJECT_SIZE),
                }),
            }],
        });
        ObjectSlots {
            buffer,
            bind_group,
            capacity,
        }
    }

    /// Sets the materials objects can refer to: [`DrawObject::material`] `i` (from 1) is
    /// `materials[i - 1]`; 0 and any index past the end are the built-in default material.
    pub fn set_materials(&mut self, materials: &[MaterialParams]) {
        self.materials = materials.to_vec();
    }

    /// `true` if a mesh was uploaded under `key`.
    pub fn has_mesh(&self, key: MeshKey) -> bool {
        self.meshes.contains_key(&key)
    }

    /// Uploads `mesh` under `key` (replacing any previous one). Empty meshes are ignored.
    pub fn upload_mesh(&mut self, key: MeshKey, mesh: &FlatMesh) {
        if mesh.indices.is_empty() {
            self.meshes.remove(&key);
            return;
        }
        let vertices = self.device.create_buffer_init(&BufferInitDescriptor {
            label: Some("mesh_vertices"),
            contents: &vertex_bytes(mesh),
            usage: BufferUsages::VERTEX,
        });
        let indices = self.device.create_buffer_init(&BufferInitDescriptor {
            label: Some("mesh_indices"),
            contents: &u32_bytes(&mesh.indices),
            usage: BufferUsages::INDEX,
        });
        let index_count = u32::try_from(mesh.indices.len()).expect("index count fits u32");
        self.meshes.insert(
            key,
            GpuMesh {
                vertices,
                indices,
                index_count,
                closed: mesh.closed,
            },
        );
    }

    /// Frees the GPU buffers of every uploaded mesh for which `keep` returns `false`.
    pub fn retain_meshes(&mut self, keep: impl Fn(MeshKey) -> bool) {
        self.meshes.retain(|&key, _| keep(key));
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

    /// Renders one frame from `camera` into the target and submits it. Objects whose mesh was
    /// not uploaded are skipped. No-op before `resize`.
    pub fn render(&mut self, camera: &Camera, objects: &[DrawObject]) {
        let Some(target) = &self.target else {
            return;
        };
        self.queue.write_buffer(
            &self.globals,
            0,
            &globals_bytes(camera, target.size, LIGHT_DIR),
        );

        let drawable: Vec<(&DrawObject, &GpuMesh)> = objects
            .iter()
            .filter_map(|o| self.meshes.get(&o.mesh).map(|m| (o, m)))
            .collect();
        if drawable.len() > self.slots.capacity {
            let capacity = drawable.len().next_power_of_two();
            self.slots =
                Self::make_slots(&self.device, &self.pipelines, self.slot_stride, capacity);
        }
        let eye = camera.eye();
        let stride = self.slot_stride as usize;
        let mut block = vec![0u8; stride * drawable.len()];
        let mut face_table: Vec<u32> = Vec::new();
        for (i, (object, mesh)) in drawable.iter().enumerate() {
            let faces = object.face_materials.as_deref().unwrap_or(&[]);
            let offset = u32::try_from(face_table.len()).expect("face table fits u32");
            face_table.extend_from_slice(faces);
            let table = (
                offset,
                u32::try_from(faces.len()).expect("face table fits u32"),
            );
            let bytes = object_bytes(object, eye, !mesh.closed, table);
            block[i * stride..i * stride + bytes.len()].copy_from_slice(&bytes);
        }
        self.material_buffers.update(
            (&self.device, &self.queue),
            &self.pipelines.material_layout,
            &self.materials,
            &face_table,
        );
        if !block.is_empty() {
            self.queue.write_buffer(&self.slots.buffer, 0, &block);
        }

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
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_bind_group(2, self.material_buffers.bind_group(), &[]);
            for outline in [false, true] {
                pass.set_pipeline(if outline {
                    &self.pipelines.outline
                } else {
                    &self.pipelines.mesh
                });
                for (i, (object, mesh)) in drawable.iter().enumerate() {
                    if outline && !object.selected {
                        continue;
                    }
                    let offset = u32::try_from(i * stride).expect("object offset fits u32");
                    pass.set_bind_group(1, &self.slots.bind_group, &[offset]);
                    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                }
            }
            // The grid draws after opaque geometry so the depth test hides it behind objects.
            pass.set_pipeline(&self.pipelines.grid);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }
}
