//! Shadow maps of the scene lamps, for the surfaces of the viewport (`lamp_surface.wgsl`) and the
//! volumes of haze (`volumes.wgsl`): of the first `MAX_LAMP_SHADOWS` lamps,
//! each point or area lamp gets a cube of six perspective maps, drawn with the objects that can
//! reach them (on screen or not); a sun gets orthographic cascades instead (`sun_shadow.rs`).
//!
//! A face looks along one axis of the world. Its matrix keeps the depth constant in clip space and
//! puts the distance along the axis in `w`, so the stored value is `near / distance` (reversed Z,
//! like every map of the renderer) and the lookups in those shaders repeat the same few products
//! without any matrix. Face `f` looks along axis `f / 2`, towards `+` for even `f`; its two other
//! axes are the next two in the cycle `x -> y -> z`.

use glam::{DVec3, Mat4};
use space3d_spacekit::{LightKind, ShadowParams};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, CommandEncoder, Device, Extent3d, Queue,
    RenderPipeline, Texture, TextureAspect, TextureDescriptor, TextureDimension, TextureUsages,
    TextureView, TextureViewDescriptor, TextureViewDimension,
};

use crate::camera::Camera;
use crate::lights::DrawLight;
use crate::shadow::{Bounds, Cascade, CascadeSet};
use crate::shadow_pass::{self, Draws};
use crate::sun_shadow::{self, SUN_FLOATS};
use crate::viewport::DEPTH_FORMAT;

/// Lamps that get maps: the first ones of the scene's list.
pub(crate) const MAX_LAMP_SHADOWS: usize = 2;
/// Maps per lamp: the faces of a cube.
pub(crate) const FACES: usize = 6;
/// A face covers slightly more than 90 degrees (`1 / FACE_SCALE` of its half side), so that the
/// soft filter never reads past the edge of a map. Also in `volumes.wgsl` and `lamp_surface.wgsl`.
pub(crate) const FACE_SCALE: f64 = 0.97;
/// Floats of the lamps' part of the globals block: one `vec4` per shadowed lamp, then the block of
/// each sun slot.
pub(crate) const LAMP_FLOATS: usize = (4 + SUN_FLOATS) * MAX_LAMP_SHADOWS;
/// Bytes of the lamps' part of the globals block.
pub(crate) const LAMP_BYTES: u64 = LAMP_FLOATS as u64 * 4;

/// A lamp that casts: its slot in the scene's list, where it is (relative to the eye), how far
/// its maps matter and the nearest distance they see. A sun has no place: it holds the direction
/// towards it and, once the frame is planned (`LampShadow::fit`), its cascades.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LampShadow {
    pub slot: usize,
    pub centre: DVec3,
    pub reach: f64,
    pub near: f64,
    pub sun: Option<DVec3>,
    pub set: Option<CascadeSet>,
}

/// The lamps that get maps: the first `MAX_LAMP_SHADOWS` of the scene. The cube of a point or area
/// lamp reaches as far as the lamp is from the eye plus the reach of the viewport's shadows.
pub(crate) fn select(
    camera: &Camera,
    lights: &[DrawLight],
    params: &ShadowParams,
) -> Vec<LampShadow> {
    let eye = camera.eye();
    let far = params.reach(camera.distance);
    lights
        .iter()
        .take(MAX_LAMP_SHADOWS)
        .enumerate()
        .map(|(slot, l)| {
            let sun = (l.light.kind == LightKind::Sun)
                .then(|| sun_shadow::to_sun(l.world.z_axis.truncate()));
            let centre = if sun.is_some() {
                DVec3::ZERO
            } else {
                l.world.w_axis.truncate() - eye
            };
            LampShadow {
                slot,
                centre,
                reach: centre.length() + far,
                near: camera.near(),
                sun,
                set: None,
            }
        })
        .collect()
}

/// Side in texels of the lamps' maps: none when no lamp casts (the binding still needs a texture).
pub(crate) fn side(params: &ShadowParams, lamps: &[LampShadow]) -> u32 {
    if lamps.is_empty() {
        1
    } else {
        (params.resolution / 2).clamp(256, 1024)
    }
}

impl LampShadow {
    /// What its maps reach, in the shape the cascades' culling takes: one sphere for the six
    /// faces of a cube, a box per cascade for a sun (none until it is fitted).
    pub fn reaches(&self) -> Vec<Cascade> {
        if self.sun.is_some() {
            return self.set.iter().flat_map(|s| s.cascades.clone()).collect();
        }
        vec![Cascade {
            view_proj: Mat4::IDENTITY,
            texel: 0.0,
            range: 0.0,
            bounds: Bounds::ball(self.centre, self.reach),
        }]
    }

    /// Camera-relative position -> clip space of face `face`.
    pub fn face_matrix(&self, face: usize) -> Mat4 {
        let axis = face / 2;
        let (b, c) = [(1, 2), (2, 0), (0, 1)][axis];
        let sign = if face.is_multiple_of(2) { 1.0 } else { -1.0 };
        let l = self.centre.to_array();
        let row = |k: usize, scale: f64| {
            let mut r = [0.0f32; 4];
            r[k] = scale as f32;
            r[3] = (-scale * l[k]) as f32;
            r
        };
        let rows = [
            row(b, FACE_SCALE),
            row(c, FACE_SCALE),
            [0.0, 0.0, 0.0, self.near as f32],
            row(axis, sign),
        ];
        Mat4::from_cols_array_2d(&rows).transpose()
    }

    /// The face a camera-relative direction `v` from the lamp falls in.
    #[cfg(test)]
    pub fn face_of(v: DVec3) -> usize {
        let a = v.abs();
        if a.x >= a.y && a.x >= a.z {
            usize::from(v.x < 0.0)
        } else if a.y >= a.z {
            2 + usize::from(v.y < 0.0)
        } else {
            4 + usize::from(v.z < 0.0)
        }
    }
}

/// The lamps' part of the globals block (see `viewport_common.wgsl`): per shadowed lamp slot, the
/// nearest distance (a sun: its number of cascades), the side of a map, its first layer and 1 (a
/// sun: 2), zeros for a slot with no maps; then the block of each sun slot (`sun_shadow::floats`).
pub(crate) fn floats(lamps: &[LampShadow], size: u32) -> Vec<f32> {
    let mut f = vec![0.0f32; LAMP_FLOATS];
    for lamp in lamps {
        let at = lamp.slot * 4;
        let (near, kind) = match &lamp.set {
            Some(set) if lamp.sun.is_some() => (set.cascades.len() as f32, 2.0),
            _ => (lamp.near as f32, 1.0),
        };
        f[at..at + 4].copy_from_slice(&[near, size as f32, (lamp.slot * FACES) as f32, kind]);
        let suns = 4 * MAX_LAMP_SHADOWS + lamp.slot * SUN_FLOATS;
        f[suns..suns + SUN_FLOATS].copy_from_slice(&sun_shadow::floats(lamp.set.as_ref()));
    }
    f
}

/// The lamps' maps: one array of `MAX_LAMP_SHADOWS * FACES` layers, and what draws into them.
pub(crate) struct LampMaps {
    /// Side of a map in texels.
    pub size: u32,
    _texture: Texture,
    layers: Vec<TextureView>,
    /// The whole array, as the lit pipelines read it.
    pub array: TextureView,
    matrix_binds: Vec<BindGroup>,
    matrices: Vec<Buffer>,
}

impl LampMaps {
    /// Maps of `size` x `size` texels.
    pub fn new(device: &Device, matrix: &BindGroupLayout, size: u32) -> Self {
        let count = (MAX_LAMP_SHADOWS * FACES) as u32;
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("lamp_shadow_maps"),
            size: Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: count,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let layers = (0..count)
            .map(|i| {
                texture.create_view(&TextureViewDescriptor {
                    dimension: Some(TextureViewDimension::D2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let array = texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            aspect: TextureAspect::DepthOnly,
            ..Default::default()
        });
        let matrices: Vec<Buffer> = (0..count)
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("lamp_shadow_matrix"),
                    size: 64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        let matrix_binds = matrices
            .iter()
            .map(|buffer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("lamp_shadow_matrix_bind"),
                    layout: matrix,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                })
            })
            .collect();
        Self {
            size,
            _texture: texture,
            layers,
            array,
            matrix_binds,
            matrices,
        }
    }
}

/// Renders into `maps_of` the six faces of every point or area lamp of the plan and the cascades
/// of every sun. `draws.plan.lamp_objects` follows `LampShadow::reaches`: one entry per cube, one
/// per cascade.
pub(crate) fn encode(
    encoder: &mut CommandEncoder,
    queue: &Queue,
    pipelines: (&RenderPipeline, &RenderPipeline),
    maps_of: &LampMaps,
    draws: &Draws,
) {
    let first = draws.plan.set.cascades.len();
    let mut reach = 0;
    for lamp in &draws.plan.lamps {
        // Every map: its layer, its matrix and what reaches it (an index into the lamps' reaches).
        let maps: Vec<(usize, Mat4, usize)> = match &lamp.set {
            Some(set) if lamp.sun.is_some() => set
                .cascades
                .iter()
                .enumerate()
                .map(|(i, c)| (lamp.slot * FACES + i, c.view_proj, reach + i))
                .collect(),
            _ => (0..FACES)
                .map(|f| (lamp.slot * FACES + f, lamp.face_matrix(f), reach))
                .collect(),
        };
        reach += lamp.reaches().len();
        for (layer, matrix, at) in maps {
            queue.write_buffer(
                &maps_of.matrices[layer],
                0,
                &crate::mesh::f32_bytes(&matrix.to_cols_array()),
            );
            shadow_pass::draw_map(
                encoder,
                pipelines,
                (&maps_of.matrix_binds[layer], &maps_of.layers[layer]),
                (
                    &draws.plan.lamp_objects[at],
                    &draws.plan.instances.cascades[first + at],
                ),
                draws,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp(centre: DVec3) -> LampShadow {
        LampShadow {
            slot: 1,
            centre,
            reach: 100.0,
            near: 0.1,
            sun: None,
            set: None,
        }
    }

    /// Clip-space `(x, y, depth)` of `p` in face `face` (perspective divide done).
    fn project(l: &LampShadow, face: usize, p: DVec3) -> (f32, f32, f32) {
        let c = l.face_matrix(face) * p.as_vec3().extend(1.0);
        (c.x / c.w, c.y / c.w, c.z / c.w)
    }

    #[test]
    fn a_point_straight_ahead_lands_in_the_middle_with_depth_near_over_distance() {
        let l = lamp(DVec3::new(1.0, 2.0, -3.0));
        for (face, dir) in [
            (0, DVec3::X),
            (1, DVec3::NEG_X),
            (2, DVec3::Y),
            (3, DVec3::NEG_Y),
            (4, DVec3::Z),
            (5, DVec3::NEG_Z),
        ] {
            assert_eq!(LampShadow::face_of(dir), face);
            let (x, y, z) = project(&l, face, l.centre + dir * 5.0);
            assert!(x.abs() < 1e-5 && y.abs() < 1e-5, "face {face}: {x} {y}");
            assert!((z - 0.1 / 5.0).abs() < 1e-6, "face {face}: depth {z}");
        }
    }

    #[test]
    fn a_point_on_the_diagonal_sits_at_the_scaled_edge_of_both_neighbouring_faces() {
        let l = lamp(DVec3::ZERO);
        let (x, y, _) = project(&l, 0, DVec3::new(2.0, 2.0, 0.0));
        assert!(
            (x - FACE_SCALE as f32).abs() < 1e-5 && y.abs() < 1e-5,
            "{x} {y}"
        );
        let (x, y, _) = project(&l, 2, DVec3::new(0.0, 2.0, 2.0));
        assert!(
            (x - FACE_SCALE as f32).abs() < 1e-5 && y.abs() < 1e-5,
            "{x} {y}"
        );
    }

    #[test]
    fn every_direction_lands_inside_its_own_face() {
        let l = lamp(DVec3::new(0.5, -1.0, 2.0));
        for i in 0..200 {
            let t = f64::from(i);
            let v = DVec3::new((t * 1.7).sin(), (t * 0.9).cos(), (t * 2.3).sin()).normalize();
            let (x, y, z) = project(&l, LampShadow::face_of(v), l.centre + v * 3.0);
            assert!(
                x.abs() <= 1.0 && y.abs() <= 1.0 && z > 0.0,
                "{v}: {x} {y} {z}"
            );
        }
    }

    #[test]
    fn the_block_names_the_slot_the_maps_and_the_layers() {
        let f = floats(&[lamp(DVec3::ZERO)], 512);
        assert_eq!(f.len(), LAMP_FLOATS);
        assert_eq!(&f[..4], &[0.0; 4]);
        assert_eq!(&f[4..8], &[0.1, 512.0, 6.0, 1.0]);
        assert!(f[8..].iter().all(|&v| v == 0.0), "no sun, no sun block");
    }

    #[test]
    fn a_sun_is_selected_like_a_lamp_and_the_lamps_past_the_second_get_nothing() {
        use space3d_spacekit::LightParams;
        let at = |kind| DrawLight {
            light: LightParams::new(kind),
            world: glam::DMat4::from_translation(DVec3::new(0.0, 5.0, 0.0)),
        };
        let lights = [
            at(LightKind::Sun),
            at(LightKind::Area),
            at(LightKind::Point),
        ];
        let picked = select(&Camera::default(), &lights, &ShadowParams::default());
        assert_eq!(picked.iter().map(|l| l.slot).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(
            picked.iter().map(|l| l.sun.is_some()).collect::<Vec<_>>(),
            [true, false]
        );
        assert_eq!(side(&ShadowParams::default(), &[]), 1);
        assert_eq!(side(&ShadowParams::default(), &picked), 1024);
    }
}
