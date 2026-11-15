//! Local volumes of haze in the viewport: a full-screen pass per volume (`shaders/volumes.wgsl`),
//! blended over the finished scene after the fog, far to near. The medium is lit by the key light
//! and the ambient light of the world; with the viewport's shadows on, the key light is cut by
//! the shadow maps (objects) and by the haze itself; the scene lamps (sun, point, area) light it
//! too, and the haze cuts the first two of them when the shadows are on. The path tracer does the
//! real thing.
//! With no volume nothing is drawn, so the image is unchanged.

use glam::{DMat4, DVec3};
use space3d_spacekit::{VolumeParams, VolumeShape, glow_anisotropy};
use wgpu::{
    BindGroup, BindGroupLayout, BlendState, Buffer, BufferBindingType, BufferUsages,
    ColorTargetState, ColorWrites, Device, FragmentState, MultisampleState, PipelineLayout,
    PrimitiveState, Queue, RenderPipeline, RenderPipelineDescriptor, ShaderStages, VertexState,
};

use crate::viewport::COLOR_FORMAT;

/// Most volumes drawn (the first ones given; more are ignored), like the path tracer's.
pub const MAX_DRAWN: usize = 8;

/// `vec4` of one volume record: three rows of the camera-relative-to-local matrix, albedo and
/// phase asymmetry, density / shape / soft edge / largest noise factor, noise amount / cells per
/// local unit / octaves, noise offset.
const RECORD_VEC4: usize = 7;
const RECORD_FLOATS: usize = RECORD_VEC4 * 4;
const RECORD_BYTES: u64 = (RECORD_FLOATS * 4) as u64;

/// A volume as the viewport draws it: the medium and the matrix that places its unit shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawVolume {
    /// The medium and its shape.
    pub params: VolumeParams,
    /// Local-to-world matrix of the node (`f64`): places, scales and rotates the unit shape.
    pub world: DMat4,
}

impl DrawVolume {
    /// A volume that can be drawn: valid settings and an invertible, finite matrix.
    fn is_valid(&self) -> bool {
        let det = self.world.determinant();
        self.params.validate().is_ok()
            && self.world.is_finite()
            && det.is_finite()
            && det.abs() > 1e-12
    }

    /// The record the shader reads, seen from a camera at `eye`.
    fn record(&self, eye: DVec3) -> [f32; RECORD_FLOATS] {
        let params = &self.params;
        let to_local = self.world.inverse() * DMat4::from_translation(eye);
        let cols = to_local.to_cols_array_2d();
        let mut out = [0.0; RECORD_FLOATS];
        for row in 0..3 {
            for col in 0..4 {
                out[row * 4 + col] = cols[col][row] as f32;
            }
        }
        let [r, g, b] = params.color;
        out[12..16].copy_from_slice(&[r, g, b, glow_anisotropy(params.glow)]);
        let shape = match params.shape {
            VolumeShape::Sphere => 1.0,
            VolumeShape::Box => 2.0,
        };
        let noise = &params.noise;
        let largest = if noise.is_active() {
            noise.max_factor()
        } else {
            1.0
        };
        out[16..20].copy_from_slice(&[params.density, shape, params.edge, largest]);
        if noise.is_active() {
            // Noise coordinate = local position * (size / cell) + offset, in cells.
            let size = self.world.determinant().abs().cbrt();
            let freq = (size / f64::from(noise.scale)) as f32;
            let [ox, oy, oz] = noise.offset().map(|c| c as f32);
            out[20..24].copy_from_slice(&[noise.amount, freq, noise.octaves as f32, 0.0]);
            out[24..28].copy_from_slice(&[ox, oy, oz, 0.0]);
        }
        out
    }
}

/// The records of the volumes to draw, far to near (so that blending them one over the other
/// is right), for a camera at `eye`. Invalid volumes are dropped and only the first
/// [`MAX_DRAWN`] count.
pub(crate) fn records(volumes: &[DrawVolume], eye: DVec3) -> Vec<[f32; RECORD_FLOATS]> {
    if !eye.is_finite() {
        return Vec::new();
    }
    let mut kept: Vec<(f64, [f32; RECORD_FLOATS])> = volumes
        .iter()
        .filter(|v| v.is_valid())
        .take(MAX_DRAWN)
        .map(|v| {
            let centre = v.world.transform_point3(DVec3::ZERO);
            (centre.distance_squared(eye), v.record(eye))
        })
        .collect();
    kept.sort_by(|a, b| b.0.total_cmp(&a.0));
    kept.into_iter().map(|(_, record)| record).collect()
}

/// Layout of the records (group 1): one uniform buffer, bound at a dynamic offset per volume.
pub(crate) fn layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("volumes_layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(RECORD_BYTES),
            },
            count: None,
        }],
    })
}

/// The records of the frame's volumes, `stride` bytes apart.
pub(crate) struct VolumeBuffer {
    buffer: Buffer,
    /// Bind group over the buffer; bind it with offset `i * stride` to draw volume `i`.
    pub bind: BindGroup,
    /// Distance between two records (the device's uniform offset alignment).
    pub stride: u32,
}

impl VolumeBuffer {
    /// A buffer for [`MAX_DRAWN`] records.
    pub fn new(device: &Device, layout: &BindGroupLayout) -> Self {
        let alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let stride = RECORD_BYTES.div_ceil(alignment) * alignment;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("volumes"),
            size: stride * MAX_DRAWN as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("volumes_bind"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(RECORD_BYTES),
                }),
            }],
        });
        Self {
            buffer,
            bind,
            stride: stride as u32,
        }
    }

    /// Writes `records` (at most [`MAX_DRAWN`]).
    pub fn upload(&self, queue: &Queue, records: &[[f32; RECORD_FLOATS]]) {
        for (i, record) in records.iter().take(MAX_DRAWN).enumerate() {
            let bytes: Vec<u8> = record.iter().flat_map(|f| f.to_le_bytes()).collect();
            queue.write_buffer(&self.buffer, u64::from(self.stride) * i as u64, &bytes);
        }
    }
}

/// The volumes pipeline: premultiplied blending over the image, no depth attachment (the shader
/// reads the scene depth itself). Groups: globals (0), the record (1), the depth (3).
pub(crate) fn pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &PipelineLayout,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("volumes"),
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
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, scale: f64) -> DrawVolume {
        DrawVolume {
            params: VolumeParams::default(),
            world: DMat4::from_scale_rotation_translation(
                DVec3::splat(scale),
                glam::DQuat::IDENTITY,
                DVec3::new(x, 0.0, 0.0),
            ),
        }
    }

    #[test]
    fn volumes_are_drawn_far_to_near_and_invalid_ones_dropped() {
        let bad_matrix = DrawVolume {
            world: DMat4::from_scale(DVec3::new(1.0, 0.0, 1.0)),
            ..at(5.0, 1.0)
        };
        let bad_params = DrawVolume {
            params: VolumeParams {
                density: 0.0,
                ..VolumeParams::default()
            },
            ..at(6.0, 1.0)
        };
        let drawn = records(
            &[
                at(1.0, 1.0),
                bad_matrix,
                at(9.0, 1.0),
                bad_params,
                at(4.0, 1.0),
            ],
            DVec3::ZERO,
        );
        assert_eq!(drawn.len(), 3);
        // The matrix's translation is minus the centre seen from the camera: far = first.
        let centres: Vec<f32> = drawn.iter().map(|r| -r[3]).collect();
        assert_eq!(centres, [9.0, 4.0, 1.0]);
        let many = vec![at(1.0, 1.0); MAX_DRAWN + 4];
        assert_eq!(records(&many, DVec3::ZERO).len(), MAX_DRAWN);
        assert!(records(&many, DVec3::splat(f64::NAN)).is_empty());
    }

    #[test]
    fn the_record_maps_a_camera_relative_point_to_the_local_space() {
        let v = at(3.0, 2.0);
        let eye = DVec3::new(0.0, 0.0, 10.0);
        let r = records(&[v], eye)[0];
        // The volume's centre seen from the eye is at (3, 0, -10): local zero.
        let local = |x: [f32; 3]| {
            [0, 4, 8].map(|row| r[row] * x[0] + r[row + 1] * x[1] + r[row + 2] * x[2] + r[row + 3])
        };
        for c in local([3.0, 0.0, -10.0]) {
            assert!(c.abs() < 1e-5);
        }
        // One scale (2 units) further along x is one local unit.
        assert!((local([5.0, 0.0, -10.0])[0] - 1.0).abs() < 1e-5);
        assert_eq!(
            &r[16..20],
            &[0.1, 1.0, 0.0, 1.0],
            "density, sphere, no edge"
        );
    }

    #[test]
    fn the_noise_is_sent_in_cells_per_local_unit() {
        let mut v = at(0.0, 4.0);
        v.params.noise.amount = 0.5;
        v.params.noise.scale = 2.0;
        let r = records(&[v], DVec3::ZERO)[0];
        assert_eq!(r[20], 0.5);
        assert!((r[21] - 2.0).abs() < 1e-6, "size 4 over cells of 2");
        assert_eq!(r[19], v.params.noise.max_factor());
        assert_eq!(
            &r[24..28],
            &[
                v.params.noise.offset()[0] as f32,
                v.params.noise.offset()[1] as f32,
                v.params.noise.offset()[2] as f32,
                0.0
            ]
        );
    }
}
