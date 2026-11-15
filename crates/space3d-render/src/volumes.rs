//! Local volumes of haze in the viewport: a full-screen pass per volume (`shaders/volumes.wgsl`),
//! blended over the finished scene after the fog, far to near. The medium is lit by the key light
//! and the ambient light of the world; with the viewport's shadows on, the key light is cut by
//! the shadow maps (objects) and by the haze itself; the scene lamps (sun, point, area) light it
//! too, and the haze cuts the first two of them when the shadows are on. The path tracer does the
//! real thing.
//! Each draw is clipped (scissor) to the screen rectangle that bounds its volume, so a small
//! volume costs its own pixels, not the whole screen's; one that is wholly behind the camera, or
//! off the screen, is not drawn.
//! With no volume nothing is drawn, so the image is unchanged.

use glam::{DMat4, DVec2, DVec3};
use space3d_spacekit::{VolumeParams, VolumeShape, glow_anisotropy};
use wgpu::{
    BindGroup, BindGroupLayout, BlendState, Buffer, BufferBindingType, BufferUsages,
    ColorTargetState, ColorWrites, Device, FragmentState, MultisampleState, PipelineLayout,
    PrimitiveState, Queue, RenderPipeline, RenderPipelineDescriptor, ShaderStages, VertexState,
};

use crate::camera::Camera;
use crate::viewport::COLOR_FORMAT;
use crate::window::Window;

/// Most volumes drawn (the first ones given; more are ignored), like the path tracer's.
pub const MAX_DRAWN: usize = 8;

/// `vec4` of one volume record: three rows of the camera-relative-to-local matrix, albedo and
/// phase asymmetry, density / shape / soft edge / largest noise factor, noise amount / cells per
/// local unit / octaves, noise offset.
const RECORD_VEC4: usize = 7;
const RECORD_FLOATS: usize = RECORD_VEC4 * 4;
const RECORD_BYTES: u64 = (RECORD_FLOATS * 4) as u64;

/// Pixels added on every side of a volume's screen rectangle: covers the rounding of the `f32`
/// shader and the sub-pixel shift of the TAA.
const RECT_MARGIN: f64 = 2.0;

/// A scissor rectangle `[x, y, width, height]`, in pixels of the render target.
pub(crate) type Rect = [u32; 4];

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

    /// The pixels the volume can touch: the rectangle that bounds its box (the unit sphere sits
    /// inside the unit cube) as seen by `camera`, with a margin. The whole target when the box
    /// reaches the camera's plane (its projection is then unbounded), `None` when the box is
    /// wholly behind the camera or off the target.
    fn screen_rect(
        &self,
        camera: &Camera,
        size: [u32; 2],
        window: Option<&Window>,
    ) -> Option<Rect> {
        let whole = [0, 0, size[0], size[1]];
        let (right, up, forward) = camera.basis_f64();
        let eye = camera.eye();
        let aspect = window.map_or(f64::from(size[0]) / f64::from(size[1].max(1)), |w| {
            f64::from(w.aspect())
        });
        let tan_half = (camera.fov_y * 0.5).tan();
        // `ndc_full = ndc_target * scale + shift`.
        let [sx, sy, bx, by] = window
            .map_or([1.0, 1.0, 0.0, 0.0], |w| w.scale_offset(size))
            .map(f64::from);
        let mut lo = DVec2::splat(f64::INFINITY);
        let mut hi = DVec2::splat(f64::NEG_INFINITY);
        let mut behind = 0;
        for corner in 0..8u32 {
            let sign = |bit: u32| if corner >> bit & 1 == 1 { 1.0 } else { -1.0 };
            let local = DVec3::new(sign(0), sign(1), sign(2));
            let p = self.world.transform_point3(local) - eye;
            let depth = p.dot(forward);
            if depth <= 0.0 {
                behind += 1;
                continue;
            }
            let ndc_x = (p.dot(right) / (depth * tan_half * aspect) - bx) / sx;
            let ndc_y = (p.dot(up) / (depth * tan_half) - by) / sy;
            let at = DVec2::new(
                (ndc_x + 1.0) * 0.5 * f64::from(size[0]),
                (1.0 - ndc_y) * 0.5 * f64::from(size[1]),
            );
            lo = lo.min(at);
            hi = hi.max(at);
        }
        if behind == 8 {
            return None;
        }
        if behind > 0 || !lo.is_finite() || !hi.is_finite() {
            return Some(whole);
        }
        let clamp = |v: f64, max: u32| v.clamp(0.0, f64::from(max));
        let x0 = clamp((lo.x - RECT_MARGIN).floor(), size[0]) as u32;
        let y0 = clamp((lo.y - RECT_MARGIN).floor(), size[1]) as u32;
        let x1 = clamp((hi.x + RECT_MARGIN).ceil(), size[0]) as u32;
        let y1 = clamp((hi.y + RECT_MARGIN).ceil(), size[1]) as u32;
        (x1 > x0 && y1 > y0).then_some([x0, y0, x1 - x0, y1 - y0])
    }
}

/// The volumes to draw, far to near (so that blending them one over the other is right), for a
/// camera at `eye`. Invalid volumes are dropped and only the first [`MAX_DRAWN`] count.
fn kept(volumes: &[DrawVolume], eye: DVec3) -> Vec<&DrawVolume> {
    if !eye.is_finite() {
        return Vec::new();
    }
    let mut kept: Vec<(f64, &DrawVolume)> = volumes
        .iter()
        .filter(|v| v.is_valid())
        .take(MAX_DRAWN)
        .map(|v| {
            (
                v.world.transform_point3(DVec3::ZERO).distance_squared(eye),
                v,
            )
        })
        .collect();
    kept.sort_by(|a, b| b.0.total_cmp(&a.0));
    kept.into_iter().map(|(_, v)| v).collect()
}

/// What the pass draws: one record and one scissor rectangle per volume, far to near.
#[derive(Debug, Default)]
pub(crate) struct Prepared {
    /// The records to upload.
    pub records: Vec<[f32; RECORD_FLOATS]>,
    /// The rectangle each draw is clipped to.
    pub rects: Vec<Rect>,
}

/// The records and rectangles of the volumes to draw for `camera`, in a target of `size` pixels
/// that shows `window` of the whole image (`None` = all of it). A volume that cannot show is left
/// out.
pub(crate) fn prepare(
    volumes: &[DrawVolume],
    camera: &Camera,
    size: [u32; 2],
    window: Option<&Window>,
) -> Prepared {
    let eye = camera.eye();
    let mut out = Prepared::default();
    for volume in kept(volumes, eye) {
        if let Some(rect) = volume.screen_rect(camera, size, window) {
            out.records.push(volume.record(eye));
            out.rects.push(rect);
        }
    }
    out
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
    use glam::{DQuat, Vec4};

    fn records(volumes: &[DrawVolume], eye: DVec3) -> Vec<[f32; RECORD_FLOATS]> {
        kept(volumes, eye).iter().map(|v| v.record(eye)).collect()
    }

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

    const SIZE: [u32; 2] = [400, 200];

    fn cam() -> Camera {
        Camera {
            target: DVec3::new(1.0, 2.0, -3.0),
            distance: 12.0,
            yaw: 0.4,
            pitch: 0.3,
            ..Camera::default()
        }
    }

    /// Where `world` lands in the target, through the camera's own projection matrix (not the
    /// formula of `screen_rect`).
    fn project(camera: &Camera, window: Option<&Window>, world: DVec3) -> Option<DVec2> {
        let aspect = window.map_or(SIZE[0] as f32 / SIZE[1] as f32, Window::aspect);
        let tile = window.map_or(glam::Mat4::IDENTITY, |w| w.matrix(SIZE));
        let rel = camera.to_camera_relative(world);
        let clip: Vec4 = tile * camera.view_proj(aspect) * rel.extend(1.0);
        (clip.w > 0.0).then(|| {
            DVec2::new(
                f64::from(clip.x / clip.w + 1.0) * 0.5 * f64::from(SIZE[0]),
                f64::from(1.0 - clip.y / clip.w) * 0.5 * f64::from(SIZE[1]),
            )
        })
    }

    fn placed(centre: DVec3, scale: DVec3, turn: f64) -> DrawVolume {
        DrawVolume {
            params: VolumeParams::default(),
            world: DMat4::from_scale_rotation_translation(
                scale,
                DQuat::from_euler(glam::EulerRot::XYZ, turn, turn * 0.7, 0.2),
                centre,
            ),
        }
    }

    fn rect_of(v: &DrawVolume, window: Option<&Window>) -> Option<Rect> {
        v.screen_rect(&cam(), SIZE, window)
    }

    #[test]
    fn the_rect_bounds_every_point_of_the_box_and_hugs_it() {
        let camera = cam();
        let window = Window {
            full: [1200, 600],
            origin: [400, 200],
            jitter: [0.0; 2],
            sample: 0,
        };
        for window in [None, Some(&window)] {
            // Looks at the target: a volume around it is on screen in both cases.
            for (scale, turn) in [(DVec3::splat(1.0), 0.0), (DVec3::new(0.5, 2.0, 1.0), 0.9)] {
                let v = placed(camera.target, scale, turn);
                let Some([x, y, w, h]) = rect_of(&v, window) else {
                    panic!("on screen");
                };
                let mut lo = DVec2::splat(f64::INFINITY);
                let mut hi = DVec2::splat(f64::NEG_INFINITY);
                for corner in 0..8u32 {
                    let bit = |b: u32| if corner >> b & 1 == 1 { 1.0 } else { -1.0 };
                    let world = v.world.transform_point3(DVec3::new(bit(0), bit(1), bit(2)));
                    let at = project(&camera, window, world).expect("in front");
                    lo = lo.min(at);
                    hi = hi.max(at);
                }
                let (x0, y0) = (f64::from(x), f64::from(y));
                let (x1, y1) = (x0 + f64::from(w), y0 + f64::from(h));
                let clipped = |v: f64, max: u32| v.clamp(0.0, f64::from(max));
                // Contains the hull (within a hair), and is no more than margin + rounding wider.
                assert!(x0 <= clipped(lo.x, SIZE[0]) + 1e-3 && x1 >= clipped(hi.x, SIZE[0]) - 1e-3);
                assert!(y0 <= clipped(lo.y, SIZE[1]) + 1e-3 && y1 >= clipped(hi.y, SIZE[1]) - 1e-3);
                let slack = RECT_MARGIN + 1.5;
                assert!(
                    clipped(lo.x, SIZE[0]) - x0 <= slack && x1 - clipped(hi.x, SIZE[0]) <= slack
                );
                assert!(
                    clipped(lo.y, SIZE[1]) - y0 <= slack && y1 - clipped(hi.y, SIZE[1]) <= slack
                );
            }
        }
    }

    #[test]
    fn a_small_volume_gets_a_small_rect() {
        let v = placed(cam().target, DVec3::splat(0.5), 0.3);
        let [_, _, w, h] = rect_of(&v, None).expect("on screen");
        assert!(w < SIZE[0] / 4 && h < SIZE[1] / 2, "{w}x{h}");
    }

    #[test]
    fn a_volume_behind_or_off_screen_is_not_drawn_and_one_around_the_eye_fills_the_target() {
        let camera = cam();
        let (_, _, forward) = camera.basis_f64();
        let behind = placed(camera.eye() - forward * 6.0, DVec3::splat(1.0), 0.0);
        assert_eq!(rect_of(&behind, None), None);
        let (right, _, _) = camera.basis_f64();
        let aside = placed(camera.target + right * 400.0, DVec3::splat(1.0), 0.0);
        assert_eq!(rect_of(&aside, None), None);
        let around = placed(camera.eye(), DVec3::splat(3.0), 0.0);
        assert_eq!(rect_of(&around, None), Some([0, 0, SIZE[0], SIZE[1]]));
        // Straddling the camera's plane: the projection is unbounded, so the target is the bound.
        let across = placed(camera.eye() + forward * 2.0, DVec3::splat(3.0), 0.0);
        assert_eq!(rect_of(&across, None), Some([0, 0, SIZE[0], SIZE[1]]));
    }

    #[test]
    fn prepare_drops_what_cannot_show_and_keeps_records_and_rects_paired() {
        let camera = cam();
        let (_, _, forward) = camera.basis_f64();
        let near = placed(camera.target, DVec3::splat(1.0), 0.0);
        let far = placed(camera.target + forward * 5.0, DVec3::splat(1.0), 0.0);
        let behind = placed(camera.eye() - forward * 6.0, DVec3::splat(1.0), 0.0);
        let drawn = prepare(&[near, behind, far], &camera, SIZE, None);
        assert_eq!(drawn.records.len(), 2);
        assert_eq!(drawn.rects.len(), 2);
        // Far first; the nearer one is bigger on screen.
        assert!(drawn.rects[1][2] > drawn.rects[0][2]);
    }
}
