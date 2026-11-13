//! Offscreen 3D viewport: renders the grid and the scene meshes into a texture that the UI shows.
//!
//! The target is `Rgba8UnormSrgb` (hardware gamma on write) with an extra `Rgba8Unorm` view so
//! egui, which expects gamma-encoded texels, can sample it directly.

use std::collections::HashMap;

use wgpu::{
    BindGroup, Buffer, BufferUsages, Device, LoadOp, Operations, Queue, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, StoreOp, Texture, TextureFormat,
    TextureView,
};

use crate::camera::Camera;
use crate::cull::View;
use crate::flare::{self, FlareBinds};
use crate::fog::FogUniform;
use crate::globals::{GLOBALS_SIZE, globals_bytes};
use crate::gpu_mesh::GpuMesh;
use crate::instances::{INSTANCE_STRIDE, InstanceBatch, InstanceBuffer, InstanceStats, prepare};
use crate::lights::DrawLight;
use crate::material::{MaterialBuffers, MaterialParams};
use crate::mesh::{DrawObject, MeshKey, OBJECT_SIZE, object_bytes};
use crate::pipelines::Pipelines;
use crate::shadow::CascadeSet;
use crate::shadow_pass::{self, Draws, ShadowMaps};
use crate::slots::ObjectSlots;
use crate::target::Target;
use space3d_mesh::{FlatMesh, primitives};
use space3d_spacekit::{FogParams, LensParams, ShadowParams, WorldParams, lighting};

/// Format rendered into (sRGB: the GPU gamma-encodes on write).
pub const COLOR_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
/// Same texels viewed as plain bytes, for egui and CPU read-back.
pub const DISPLAY_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
/// Reversed-Z depth buffer: cleared to 0 (far), nearer fragments have larger values.
pub const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Key of the unit sphere that serves as the selection hull of planets and stars, which are
/// drawn as analytic impostors (reserved: callers' keys stay below `2^63`).
pub const PLANET_MESH: MeshKey = 1 << 63;

/// Linear clear colour, close to the UI's deepest background.
const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.0056,
    g: 0.0065,
    b: 0.0098,
    a: 1.0,
};

/// Renders the viewport scene into an offscreen texture.
pub struct ViewportRenderer {
    device: Device,
    queue: Queue,
    globals: Buffer,
    globals_bind: BindGroup,
    pipelines: Pipelines,
    meshes: HashMap<MeshKey, GpuMesh>,
    materials: Vec<MaterialParams>,
    world: WorldParams,
    lights: Vec<DrawLight>,
    lens: LensParams,
    fog: FogParams,
    shadows: ShadowParams,
    shadow_maps: ShadowMaps,
    material_buffers: MaterialBuffers,
    slots: ObjectSlots,
    slot_stride: u64,
    instance_buffer: InstanceBuffer,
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
        let slots = ObjectSlots::new(device, &pipelines, slot_stride, 16);
        let material_buffers = MaterialBuffers::new(device, &pipelines.material_layout);
        let shadow_maps = ShadowMaps::new(
            device,
            &pipelines.shadow_map_layout,
            &pipelines.shadow_matrix_layout,
            1,
        );
        let mut meshes = HashMap::new();
        if let Ok(sphere) = primitives::uv_sphere(1.0, 96, 48) {
            meshes.insert(PLANET_MESH, GpuMesh::upload(device, &sphere.flat_mesh()));
        }
        Self {
            device: device.clone(),
            queue: queue.clone(),
            globals,
            globals_bind,
            pipelines,
            meshes,
            materials: Vec::new(),
            world: WorldParams::default(),
            lights: Vec::new(),
            lens: LensParams::default(),
            fog: FogParams::default(),
            shadows: ShadowParams::default(),
            shadow_maps,
            material_buffers,
            slots,
            slot_stride,
            instance_buffer: InstanceBuffer::new(device),
            target: None,
        }
    }

    /// Sets the materials objects can refer to: [`DrawObject::material`] `i` (from 1) is
    /// `materials[i - 1]`; 0 and any index past the end are the built-in default material.
    pub fn set_materials(&mut self, materials: &[MaterialParams]) {
        self.materials = materials.to_vec();
    }

    /// Sets the world: the starfield and nebula drawn behind the scene, which also set the
    /// ambient and key light of every object. Invalid parameters are ignored (the previous
    /// world stays), so a bad value can never blank the view.
    pub fn set_world(&mut self, world: &WorldParams) {
        match world.validate() {
            Ok(()) => self.world = *world,
            Err(err) => tracing::warn!("world ignored: {err}"),
        }
    }

    /// Sets the scene's lights, added to the sky's key light. Invalid ones are dropped, and only
    /// the first [`space3d_spacekit::MAX_LIGHTS`] shade.
    pub fn set_lights(&mut self, lights: &[DrawLight]) {
        self.lights = crate::lights::valid(lights);
    }

    /// Sets the camera's lens: with depth of field on, what is out of focus is blurred. An invalid
    /// lens is ignored. The caller sets [`Camera::fov_y`] itself (see [`LensParams::fov_y`]).
    pub fn set_lens(&mut self, lens: &LensParams) {
        match lens.validate() {
            Ok(()) => self.lens = *lens,
            Err(err) => tracing::warn!("lens ignored: {err}"),
        }
    }

    /// Sets the fog blended over the scene (off by default). An invalid fog is ignored.
    pub fn set_fog(&mut self, fog: &FogParams) {
        match fog.validate() {
            Ok(()) => self.fog = *fog,
            Err(err) => tracing::warn!("fog ignored: {err}"),
        }
    }

    /// Sets the shadows of the key light (off by default). Invalid ones are ignored.
    pub fn set_shadows(&mut self, shadows: &ShadowParams) {
        match shadows.validate() {
            Ok(()) => self.shadows = *shadows,
            Err(err) => tracing::warn!("shadows ignored: {err}"),
        }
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
        self.meshes.insert(key, GpuMesh::upload(&self.device, mesh));
    }

    /// Frees the GPU buffers of every uploaded mesh for which `keep` returns `false`.
    /// The planet sphere is always kept.
    pub fn retain_meshes(&mut self, keep: impl Fn(MeshKey) -> bool) {
        self.meshes
            .retain(|&key, _| key == PLANET_MESH || keep(key));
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
        self.target = Some(Target::new(&self.device, &self.pipelines, size));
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
        self.render_instanced(camera, objects, &[]);
    }

    /// Like [`Self::render`], also drawing `batches` of instanced meshes with culling and level
    /// of detail (see [`InstanceBatch`]). Returns what was drawn.
    pub fn render_instanced(
        &mut self,
        camera: &Camera,
        objects: &[DrawObject],
        batches: &[InstanceBatch],
    ) -> InstanceStats {
        // The maps are one texel while shadows are off: the lit pipelines still bind them.
        let side = if self.shadows.enabled {
            self.shadows.resolution
        } else {
            1
        };
        if self.shadow_maps.size != side {
            self.shadow_maps = ShadowMaps::new(
                &self.device,
                &self.pipelines.shadow_map_layout,
                &self.pipelines.shadow_matrix_layout,
                side,
            );
        }
        let Some(target) = &self.target else {
            return InstanceStats::default();
        };
        // With depth of field the scene goes to a texture that the blur reads.
        let blur = self.lens.dof;
        let fog = self.fog.enabled;
        let scene_view = if blur {
            &target.scene_view
        } else {
            &target.color_view
        };

        let drawable: Vec<(&DrawObject, &GpuMesh)> = objects
            .iter()
            .filter_map(|o| {
                let key = if o.planet.is_some() || o.star.is_some() {
                    PLANET_MESH
                } else {
                    o.mesh
                };
                self.meshes.get(&key).map(|m| (o, m))
            })
            .collect();
        let view = View::new(camera, target.size);
        let prepared = prepare(batches, &self.meshes, &view);
        // The mesh and box proxy of every instanced draw, in draw order.
        let instanced: Vec<&GpuMesh> = prepared
            .draws
            .iter()
            .filter_map(|d| {
                let mesh = self.meshes.get(&d.mesh)?;
                if d.proxy {
                    mesh.proxy.as_deref()
                } else {
                    Some(mesh)
                }
            })
            .collect();
        // The key light, and with shadows on the cascades that fit the view and what casts.
        let world_light = lighting(&self.world);
        let shadow = self.shadows.enabled.then(|| {
            let to_light = glam::DVec3::from_array(world_light.key_dir.map(f64::from));
            let aspect = f64::from(target.size[0]) / f64::from(target.size[1].max(1));
            let base = u32::try_from(prepared.bytes.len() / INSTANCE_STRIDE as usize)
                .expect("instance count fits u32");
            shadow_pass::plan(
                (camera, aspect),
                (&self.shadows, to_light),
                &drawable,
                (batches, &self.meshes, &view),
                base,
            )
        });
        let shadow_set = shadow.as_ref().map(|(set, _)| set);
        self.queue.write_buffer(
            &self.globals,
            0,
            &globals_bytes(
                camera,
                target.size,
                (&self.world, &world_light),
                &self.lights,
                (
                    crate::dof::lens_uniform(&self.lens, camera.distance, target.size[1] as f32),
                    FogUniform::new(&self.fog, camera.eye().y),
                    &CascadeSet::floats(shadow_set.map(|set| (set, &self.shadows))),
                ),
            ),
        );
        let slot_count = drawable.len() + instanced.len();
        if slot_count > self.slots.capacity {
            let capacity = slot_count.next_power_of_two();
            self.slots =
                ObjectSlots::new(&self.device, &self.pipelines, self.slot_stride, capacity);
        }
        let eye = camera.eye();
        let stride = self.slot_stride as usize;
        let mut block = vec![0u8; stride * slot_count];
        let mut face_table: Vec<u32> = Vec::new();
        let mut write_slot = |i: usize, object: &DrawObject, open: bool| {
            let faces = object.face_materials.as_deref().unwrap_or(&[]);
            let offset = u32::try_from(face_table.len()).expect("face table fits u32");
            face_table.extend_from_slice(faces);
            let len = u32::try_from(faces.len()).expect("face table fits u32");
            let bytes = object_bytes(object, eye, open, (offset, len));
            block[i * stride..i * stride + bytes.len()].copy_from_slice(&bytes);
        };
        for (i, (object, mesh)) in drawable.iter().enumerate() {
            write_slot(i, object, !mesh.closed);
        }
        for (k, (draw, mesh)) in prepared.draws.iter().zip(&instanced).enumerate() {
            let object = DrawObject {
                material: draw.material,
                face_materials: draw.face_materials.clone(),
                ..DrawObject::new(draw.mesh, glam::DMat4::IDENTITY)
            };
            write_slot(drawable.len() + k, &object, !mesh.closed);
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
        let cast_bytes = shadow.as_ref().map_or(&[][..], |(_, inst)| &inst.bytes[..]);
        self.instance_buffer
            .upload(&self.device, &self.queue, &[&prepared.bytes, cast_bytes]);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("viewport"),
            });
        if let Some((set, cast)) = &shadow {
            let draws = Draws {
                objects: &drawable,
                shadow: cast,
                slots: &self.slots,
                stride,
                instances: &self.instance_buffer,
            };
            let pipelines = (&self.pipelines.shadow, &self.pipelines.shadow_instanced);
            shadow_pass::encode(
                &mut encoder,
                &self.queue,
                pipelines,
                &self.shadow_maps,
                set,
                &draws,
            );
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("viewport_pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: scene_view,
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
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.globals_bind, &[]);
            pass.set_pipeline(&self.pipelines.sky);
            pass.draw(0..3, 0..1);
            pass.set_bind_group(2, self.material_buffers.bind_group(), &[]);
            pass.set_bind_group(3, &self.shadow_maps.bind, &[]);
            for outline in [false, true] {
                for (i, (object, mesh)) in drawable.iter().enumerate() {
                    if outline && !object.selected {
                        continue;
                    }
                    pass.set_pipeline(
                        match (outline, object.planet.is_some(), object.star.is_some()) {
                            (true, _, _) => &self.pipelines.outline,
                            (false, true, _) => &self.pipelines.planet,
                            (false, false, true) => &self.pipelines.star,
                            (false, false, false) => &self.pipelines.mesh,
                        },
                    );
                    let offset = u32::try_from(i * stride).expect("object offset fits u32");
                    pass.set_bind_group(1, &self.slots.bind_group, &[offset]);
                    if !outline && (object.planet.is_some() || object.star.is_some()) {
                        // Spheres are impostors: one full-screen triangle, no mesh.
                        pass.draw(0..3, 0..1);
                        continue;
                    }
                    pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                    pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..1);
                }
            }
            pass.set_pipeline(&self.pipelines.instanced);
            for (k, (draw, mesh)) in prepared.draws.iter().zip(&instanced).enumerate() {
                let offset = u32::try_from((drawable.len() + k) * stride).expect("offset fits u32");
                pass.set_bind_group(1, &self.slots.bind_group, &[offset]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_vertex_buffer(1, self.instance_buffer.slice(draw.first, draw.count));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..draw.count);
            }
            // Rings are blended over the planets (and hidden by them where they pass behind).
            pass.set_pipeline(&self.pipelines.ring);
            for (i, (object, _)) in drawable.iter().enumerate() {
                if object.planet.is_none_or(|p| p.ring <= 0.0) {
                    continue;
                }
                let offset = u32::try_from(i * stride).expect("object offset fits u32");
                pass.set_bind_group(1, &self.slots.bind_group, &[offset]);
                pass.draw(0..6, 0..1);
            }
            // The grid draws after opaque geometry so the depth test hides it behind objects.
            // With depth of field or fog it comes after them instead, to stay sharp and clear.
            if !blur && !fog {
                pass.set_pipeline(&self.pipelines.grid);
                pass.draw(0..3, 0..1);
            }
        }
        // Atmospheres are blended, then lens flares added, over the finished image.
        let (atmospheres, stars) = flare::draws(&drawable, stride);
        let binds = FlareBinds {
            globals: &self.globals_bind,
            objects: &self.slots.bind_group,
            materials: self.material_buffers.bind_group(),
            depth: &target.depth_bind,
        };
        flare::encode(
            &mut encoder,
            scene_view,
            &self.pipelines,
            &binds,
            &atmospheres,
            &stars,
            fog,
        );
        if blur {
            crate::dof::finish(&mut encoder, &self.pipelines, &self.globals_bind, target);
        } else if fog {
            crate::dof::encode_grid(
                &mut encoder,
                &self.pipelines.grid,
                &self.globals_bind,
                scene_view,
                &target.depth_view,
            );
        }
        self.queue.submit([encoder.finish()]);
        let mut stats = prepared.stats;
        if let Some((_, cast)) = &shadow {
            stats.shadow_drawn = cast.counts();
        }
        stats
    }
}
