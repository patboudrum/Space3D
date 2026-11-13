//! Offscreen 3D viewport: renders the grid and the scene meshes into a texture that the UI shows.
//!
//! The target is `Rgba8UnormSrgb` (hardware gamma on write) with an extra `Rgba8Unorm` view so
//! egui, which expects gamma-encoded texels, can sample it directly.

use std::collections::HashMap;

use wgpu::{BindGroup, Buffer, BufferUsages, Device, Queue, Texture, TextureFormat, TextureView};

use crate::camera::Camera;
use crate::cull::View;
use crate::flare::{self, FlareBinds};
use crate::fog::FogUniform;
use crate::globals::{GLOBALS_SIZE, globals_bytes};
use crate::gpu_mesh::GpuMesh;
use crate::instances::{
    Draw, INSTANCE_STRIDE, InstanceBatch, InstanceBuffer, InstanceStats, prepare,
};
use crate::lights::DrawLight;
use crate::material::{MaterialBuffers, MaterialParams};
use crate::mesh::{DrawObject, MeshKey, OBJECT_SIZE};
use crate::pipelines::Pipelines;
use crate::scene_pass::ScenePass;
use crate::shadow::CascadeSet;
use crate::shadow_pass::{self, Draws, ShadowMaps};
use crate::slots::{self, ObjectSlots};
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
        self.shadow_maps.resize(&self.device, &self.pipelines, side);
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
        let instanced: Vec<(&Draw, &GpuMesh)> = prepared
            .draws
            .iter()
            .filter_map(|d| {
                let mesh = self.meshes.get(&d.mesh)?;
                let mesh = if d.proxy {
                    mesh.proxy.as_deref()?
                } else {
                    mesh
                };
                Some((d, mesh))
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
        let shadow_set = shadow.as_ref().map(|plan| &plan.set);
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
        self.slots.ensure(
            &self.device,
            &self.pipelines,
            self.slot_stride,
            drawable.len() + instanced.len(),
        );
        let stride = self.slot_stride as usize;
        let (block, face_table) = slots::blocks(&drawable, &instanced, camera.eye(), stride);
        self.material_buffers.update(
            (&self.device, &self.queue),
            &self.pipelines.material_layout,
            &self.materials,
            &face_table,
        );
        if !block.is_empty() {
            self.queue.write_buffer(&self.slots.buffer, 0, &block);
        }
        let cast_bytes = shadow
            .as_ref()
            .map_or(&[][..], |plan| &plan.instances.bytes[..]);
        self.instance_buffer
            .upload(&self.device, &self.queue, &[&prepared.bytes, cast_bytes]);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("viewport"),
            });
        if let Some(plan) = &shadow {
            let draws = Draws {
                objects: &drawable,
                plan,
                slots: &self.slots,
                stride,
                instances: &self.instance_buffer,
            };
            let (plain, inst) = (&self.pipelines.shadow, &self.pipelines.shadow_instanced);
            let maps = &self.shadow_maps;
            shadow_pass::encode(&mut encoder, &self.queue, (plain, inst), maps, &draws);
        }
        ScenePass {
            pipelines: &self.pipelines,
            globals: &self.globals_bind,
            materials: self.material_buffers.bind_group(),
            shadow_maps: &self.shadow_maps.bind,
            slots: &self.slots,
            stride,
            instance_buffer: &self.instance_buffer,
            drawable: &drawable,
            instanced: &instanced,
            color: scene_view,
            depth: &target.depth_view,
            // With depth of field or fog the grid comes after them instead, sharp and clear.
            grid: !blur && !fog,
        }
        .encode(&mut encoder);
        // Atmospheres are blended, then lens flares added, over the finished image.
        let (atmospheres, stars) = flare::draws(&drawable, stride);
        let binds = FlareBinds {
            globals: &self.globals_bind,
            objects: &self.slots.bind_group,
            materials: self.material_buffers.bind_group(),
            depth: &target.depth_bind,
            shadow_maps: &self.shadow_maps.bind,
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
        if let Some(plan) = &shadow {
            stats.shadow_drawn = plan.instances.counts();
            stats.shadow_objects = plan.objects.iter().map(Vec::len).collect();
        }
        stats
    }
}
