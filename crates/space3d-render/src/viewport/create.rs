//! Building the renderer: pipelines, static buffers and the default state.

use super::*;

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
}
