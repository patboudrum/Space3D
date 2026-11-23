//! Offscreen 3D viewport: renders the grid and the scene meshes into a texture that the UI shows.
//!
//! The target is `Rgba8UnormSrgb` (hardware gamma on write) with an extra `Rgba8Unorm` view so
//! egui, which expects gamma-encoded texels, can sample it directly.

use std::collections::HashMap;
use std::time::Instant;

use wgpu::{BindGroup, Buffer, BufferUsages, Device, Queue, Texture, TextureFormat, TextureView};

use crate::ao::AoUniform;
use crate::camera::Camera;
use crate::casters::Casters;
use crate::cull::View;
use crate::flare::{self, FlareBinds, Overlays};
use crate::fog::FogUniform;
use crate::globals::{GLOBALS_SIZE, globals_bytes};
use crate::gpu_mesh::GpuMesh;
use crate::gpu_timer::{GpuTimer, Mark};
use crate::halo_light::halos;
use crate::instances::{INSTANCE_STRIDE, InstanceBatch, InstanceBuffer, InstanceStats, prepare};
use crate::lamp_shadow;
use crate::lights::DrawLight;
use crate::material::{MaterialBuffers, MaterialParams};
use crate::mesh::{DrawObject, MeshKey, OBJECT_SIZE};
use crate::pass::Pass;
use crate::perf::{self, FrameStats};
use crate::pipelines::Pipelines;
use crate::postfx::PostFx;
use crate::scene_pass::ScenePass;
use crate::shadow::CascadeSet;
use crate::shadow_pass::{self, Draws, ShadowMaps};
use crate::slots::{self, ObjectSlots};
use crate::target::Target;
use crate::volumes::{DrawVolume, VolumeBuffer};
use crate::window::Window;
use space3d_mesh::ImageData;
use space3d_mesh::{FlatMesh, primitives};
use space3d_spacekit::{
    AoParams, FogParams, LensParams, PostParams, ShadowParams, WorldParams, lighting,
};

/// Format rendered into (sRGB: the GPU gamma-encodes on write).
pub const COLOR_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
/// Same texels viewed as plain bytes, for egui and CPU read-back.
pub const DISPLAY_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
/// Reversed-Z depth buffer: cleared to 0 (far), nearer fragments have larger values.
pub const DEPTH_FORMAT: TextureFormat = TextureFormat::Depth32Float;

/// Key of the unit sphere that serves as the selection hull of planets and stars, which are
/// drawn as analytic impostors (reserved: callers' keys stay below `2^63`).
pub const PLANET_MESH: MeshKey = 1 << 63;

mod export;
mod settings;
mod tiles;

pub use export::{Export, ExportError, ExportOptions, ExportStatus, MAX_SAMPLES, MAX_SIDE};

/// Renders the viewport scene into an offscreen texture.
pub struct ViewportRenderer {
    device: Device,
    queue: Queue,
    globals: Buffer,
    globals_bind: BindGroup,
    pipelines: Pipelines,
    meshes: HashMap<MeshKey, GpuMesh>,
    materials: Vec<MaterialParams>,
    images: Vec<ImageData>,
    world: WorldParams,
    lights: Vec<DrawLight>,
    lens: LensParams,
    fog: FogParams,
    volumes: Vec<DrawVolume>,
    volume_buffer: VolumeBuffer,
    shadows: ShadowParams,
    ao: AoParams,
    post: PostParams,
    post_fx: PostFx,
    shadow_maps: ShadowMaps,
    material_buffers: MaterialBuffers,
    slots: ObjectSlots,
    slot_stride: u64,
    instance_buffer: InstanceBuffer,
    target: Option<Target>,
    /// The part of a larger image the target shows, while an export tile is drawn.
    window: Option<Window>,
    /// The image drawn: the picture, or (while an export tile is drawn) one of its other passes.
    pass: Pass,
    /// What the last frame cost and drew.
    stats: FrameStats,
    /// GPU timestamps, when the device was created with them.
    timer: Option<GpuTimer>,
    /// Whether the editing grid is drawn (an export never draws it).
    grid: bool,
    /// Whether small plain objects are drawn with a coarser mesh (see `perf::detail`).
    lod: bool,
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
        let volume_buffer = VolumeBuffer::new(device, &pipelines.volumes_layout);
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let slot_stride = OBJECT_SIZE.div_ceil(alignment) * alignment;
        let slots = ObjectSlots::new(device, &pipelines, slot_stride, 16);
        let material_buffers = MaterialBuffers::new(device, queue, &pipelines.material_layout);
        let shadow_maps = ShadowMaps::new(
            device,
            &pipelines.shadow_map_layout,
            &pipelines.shadow_matrix_layout,
            (1, 1),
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
            images: Vec::new(),
            world: WorldParams::default(),
            lights: Vec::new(),
            lens: LensParams::default(),
            fog: FogParams::default(),
            volumes: Vec::new(),
            volume_buffer,
            shadows: ShadowParams::default(),
            ao: AoParams::default(),
            post: PostParams::default(),
            post_fx: PostFx::default(),
            grid: true,
            lod: true,
            shadow_maps,
            material_buffers,
            slots,
            slot_stride,
            instance_buffer: InstanceBuffer::new(device),
            target: None,
            window: None,
            pass: Pass::Beauty,
            stats: FrameStats::default(),
            timer: GpuTimer::new(device, queue),
        }
    }

    /// What the last [`Self::render_instanced`] cost and drew, and the GPU memory held.
    pub fn frame_stats(&self) -> &FrameStats {
        &self.stats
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
        self.post_fx.reset();
        true
    }

    /// Turns on (the default) or off the coarser meshes of plain objects that look small. Off,
    /// every object is drawn whole: to compare, or when the triangle count does not matter.
    pub fn set_lod(&mut self, enabled: bool) {
        self.lod = enabled;
    }

    /// Shows or hides the editing grid in the live view (an export never draws it).
    pub fn set_grid(&mut self, visible: bool) {
        self.grid = visible;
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
        let started = Instant::now();
        // The maps are one texel while shadows are off: the lit pipelines still bind them. The
        // lamps have maps (for the surfaces and the volumes of haze) only in a beauty pass.
        let side = if self.shadows.enabled {
            self.shadows.resolution
        } else {
            1
        };
        let lamp_shadows = if self.shadows.enabled && self.pass == Pass::Beauty {
            lamp_shadow::select(camera, &self.lights, &self.shadows)
        } else {
            Vec::new()
        };
        let lamp_side = lamp_shadow::side(&self.shadows, &lamp_shadows);
        self.shadow_maps
            .resize(&self.device, &self.pipelines, (side, lamp_side));
        let Some(target) = &self.target else {
            return InstanceStats::default();
        };
        // With depth of field or TAA the scene goes to a texture that the next pass reads.
        let pass = self.pass;
        let aov = pass != Pass::Beauty;
        // The occlusion pass shows the occlusion even where the view has it off.
        let ao_params = AoParams {
            enabled: self.ao.enabled || pass == Pass::Ao,
            ..self.ao
        };
        let blur = self.lens.dof;
        let grid = self.grid;
        let taa = self.post.taa;
        let fog = self.fog.enabled;
        let ao = ao_params.enabled;
        let volume_draws =
            crate::volumes::prepare(&self.volumes, camera, target.size, self.window.as_ref());
        let volumes = volume_draws.records.len();
        let post = fog || ao || taa || volumes > 0;
        let mut post_uniform = self.post_fx.begin(&self.post, target.size);
        // What the screen-space effects and the projection see: the whole image, of which an
        // export tile is a part.
        let window = self.window;
        let full = window.map_or(target.size, |w| w.full);
        if let Some(w) = &window {
            post_uniform.jitter = w.jitter_ndc(target.size);
            post_uniform.frame = (w.sample % 1024) as f32;
        }
        let scene_view = if blur || taa {
            &target.scene_view
        } else {
            &target.color_view
        };

        let drawable = slots::drawable(objects, &self.meshes);
        let view = View::new(camera, full);
        let detail = perf::detail(&drawable, &view, self.lod);
        let prepared = prepare(batches, &self.meshes, &view);
        let prepare_ms = started.elapsed().as_secs_f32() * 1e3;
        let instanced = slots::instanced(&prepared.draws, &self.meshes);
        // The key light, and with shadows on the cascades that fit the view and what casts.
        let world_light = lighting(&self.world);
        let shadow = (self.shadows.enabled && !aov).then(|| {
            let to_light = glam::DVec3::from_array(world_light.key_dir.map(f64::from));
            let aspect = f64::from(full[0]) / f64::from(full[1].max(1));
            let base = u32::try_from(prepared.bytes.len() / INSTANCE_STRIDE as usize)
                .expect("instance count fits u32");
            shadow_pass::plan(
                (camera, aspect),
                (&self.shadows, to_light),
                &drawable,
                (batches, &self.meshes, &view),
                lamp_shadows,
                base,
            )
        });
        let shadow_set = shadow.as_ref().map(|plan| &plan.set);
        let lamp_list = shadow.as_ref().map_or(&[][..], |plan| &plan.lamps[..]);
        // The other bodies that shade a planet's halo.
        let casters = Casters::new(drawable.iter().map(|(object, _)| *object), camera.eye());
        let world_key = glam::DVec3::from_array(world_light.key_dir.map(f64::from));
        let halos = halos(
            drawable.iter().map(|(object, _)| *object),
            &casters,
            &self.lights,
            world_key,
        );
        self.queue.write_buffer(
            &self.globals,
            0,
            &globals_bytes(
                camera,
                (target.size, window.as_ref()),
                (&self.world, &world_light),
                &self.lights,
                (
                    crate::dof::lens_uniform(&self.lens, camera.distance, full[1] as f32),
                    FogUniform::new(&self.fog, camera.eye().to_array()),
                    &CascadeSet::floats(shadow_set.map(|set| (set, &self.shadows))),
                    AoUniform::new(&ao_params, camera.distance),
                    post_uniform,
                ),
                pass,
                (
                    &casters.floats(camera.eye()),
                    &lamp_shadow::floats(lamp_list, lamp_side),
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
        let (block, face_table) =
            slots::blocks(&drawable, &instanced, (camera.eye(), &halos), stride);
        self.material_buffers.update(
            (&self.device, &self.queue),
            &self.pipelines.material_layout,
            (&self.materials, &self.images),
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
        if let Some(timer) = &mut self.timer {
            timer.begin(&mut encoder);
        }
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
            lamp_shadow::encode(&mut encoder, &self.queue, (plain, inst), &maps.lamp, &draws);
        }
        if let Some(timer) = &self.timer {
            timer.mark(&mut encoder, Mark::Shadows);
        }
        let counts = ScenePass {
            pipelines: &self.pipelines,
            globals: &self.globals_bind,
            materials: self.material_buffers.bind_group(),
            shadow_maps: &self.shadow_maps.bind,
            slots: &self.slots,
            stride,
            instance_buffer: &self.instance_buffer,
            drawable: &drawable,
            detail: &detail,
            instanced: &instanced,
            // A data pass is written as plain bytes, not gamma-encoded.
            color: if aov {
                &target.display_view
            } else {
                scene_view
            },
            depth: &target.depth_view,
            // With depth of field, fog, volumes, occlusion or TAA the grid comes after them instead, sharp
            // and clear.
            grid: grid && !blur && !post && !aov,
            // Emitted light is opaque (black where nothing glows); the rest is transparent there.
            aov: aov.then_some(if pass == Pass::Emission {
                wgpu::Color::BLACK
            } else {
                wgpu::Color::TRANSPARENT
            }),
        }
        .encode(&mut encoder);
        if let Some(timer) = &self.timer {
            timer.mark(&mut encoder, Mark::Scene);
        }
        let binds = FlareBinds {
            globals: &self.globals_bind,
            objects: &self.slots.bind_group,
            materials: self.material_buffers.bind_group(),
            depth: &target.depth_bind,
            shadow_maps: &self.shadow_maps.bind,
            volumes: (&self.volume_buffer.bind, self.volume_buffer.stride),
            volume_rects: (&volume_draws.rects, target.size),
        };
        if aov {
            if pass == Pass::Ao {
                crate::aov::occlusion(&mut encoder, &target.color_view, &self.pipelines, &binds);
            }
        } else {
            // Atmospheres are blended, then lens flares added, over the finished image.
            let (atmospheres, stars) = flare::draws(&drawable, stride);
            self.volume_buffer
                .upload(&self.queue, &volume_draws.records);
            let overlays = Overlays {
                ao,
                fog,
                volumes: volumes as u32,
            };
            flare::encode(
                &mut encoder,
                scene_view,
                &self.pipelines,
                &binds,
                &atmospheres,
                &stars,
                overlays,
            );
            self.post_fx.finish(
                (&self.device, &self.queue, &mut encoder),
                (&self.pipelines, &self.globals_bind),
                (target, camera),
                (&self.post, scene_view, blur, post, grid),
            );
        }
        if let Some(timer) = &self.timer {
            timer.finish(&mut encoder);
        }
        self.queue.submit([encoder.finish()]);
        if let Some(timer) = &mut self.timer {
            timer.read_back();
        }
        let culled = detail.iter().filter(|d| d.is_none()).count();
        let reduced = detail
            .iter()
            .filter(|d| d.is_some_and(|level| level > 0))
            .count();
        self.stats = FrameStats {
            prepare_ms,
            total_ms: started.elapsed().as_secs_f32() * 1e3,
            draw_calls: counts.draw_calls,
            triangles: counts.triangles,
            objects_drawn: u32::try_from(detail.len() - culled).unwrap_or(u32::MAX),
            objects_culled: u32::try_from(culled).unwrap_or(u32::MAX),
            objects_reduced: u32::try_from(reduced).unwrap_or(u32::MAX),
            mesh_bytes: self.meshes.values().map(GpuMesh::bytes).sum(),
            buffer_bytes: self.instance_buffer.capacity() + self.slots.bytes(),
            target_bytes: self.target.as_ref().map_or(0, Target::bytes),
            gpu: self
                .timer
                .as_ref()
                .and_then(|timer| timer.latest(&self.device)),
        };
        let mut stats = prepared.stats;
        if let Some(plan) = &shadow {
            stats.shadow_drawn = plan.instances.counts();
            stats.shadow_drawn.truncate(plan.set.cascades.len());
            stats.shadow_objects = plan.objects.iter().map(Vec::len).collect();
        }
        stats
    }
}
