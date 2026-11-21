//! Materials as the viewport shader sees them: a palette in one storage buffer plus a table of
//! per-face palette indices for the objects that paint faces differently.
//!
//! The palette is rebuilt every frame (it is tiny), so editing a material never re-uploads a
//! mesh: meshes carry no material data, only their face ids.

use wgpu::{
    BindGroup, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, Buffer,
    BufferBindingType, BufferDescriptor, BufferUsages, Device, Queue, ShaderStages,
};

use crate::base_maps::BaseMaps;
use crate::mesh::{f32_bytes, u32_bytes};
use space3d_mesh::ImageData;

/// Size in bytes of one palette entry in the shader (`base`, `emission`, `params`, `coat`, `hull0`, `hull1`, `emap0`, `emap1`: 8 x `vec4`).
pub const MATERIAL_SIZE: usize = 128;

/// Procedural hull layers as the shader takes them (see `space3d_core::Hull`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullParams {
    /// Strength of the panel lines (0 = none).
    pub plates: f32,
    /// Plate edge, in local units.
    pub plate_size: f32,
    /// Panel line width as a fraction of the plate size.
    pub line_width: f32,
    /// Per-plate tone and gloss variation.
    pub variation: f32,
    /// Paint chipped down to bare metal.
    pub wear: f32,
    /// Grime in the panel lines.
    pub dirt: f32,
    /// Pattern seed.
    pub seed: u32,
}

impl HullParams {
    /// No procedural layer: the shader leaves the material alone.
    pub const OFF: HullParams = HullParams {
        plates: 0.0,
        plate_size: 2.0,
        line_width: 0.03,
        variation: 0.0,
        wear: 0.0,
        dirt: 0.0,
        seed: 0,
    };
}

/// How the emission is laid out on the surface (see `space3d_core::EmissionMap`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmissionMapParams {
    /// 0 = the whole surface glows, 1 = light strips, 2 = window grid.
    pub pattern: u32,
    /// Height of a window row / band period, in local units.
    pub cell_size: f32,
    /// Width / height of a window cell.
    pub aspect: f32,
    /// Window (band) size as a fraction of its cell.
    pub fill: f32,
    /// Fraction of windows (rows) that are lit.
    pub lit: f32,
    /// Brightness variation between lit windows.
    pub variation: f32,
    /// Pattern seed.
    pub seed: u32,
}

impl EmissionMapParams {
    /// Uniform glow: the shader leaves the emission alone.
    pub const SOLID: EmissionMapParams = EmissionMapParams {
        pattern: 0,
        cell_size: 0.5,
        aspect: 1.5,
        fill: 0.6,
        lit: 0.7,
        variation: 0.3,
        seed: 0,
    };
}

/// A material for the real-time viewport (a subset of the scene's materials: no names).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialParams {
    /// Linear base colour.
    pub base_color: [f32; 3],
    /// 0 = dielectric, 1 = metal.
    pub metallic: f32,
    /// 0 = mirror-like, 1 = rough.
    pub roughness: f32,
    /// Linear emitted colour.
    pub emission: [f32; 3],
    /// Multiplier of `emission`.
    pub emission_strength: f32,
    /// Dielectric reflectance at normal incidence is `0.08 * specular` (0.5 = 4 %).
    pub specular: f32,
    /// Strength of the glossy clear coat (0 = none).
    pub clearcoat: f32,
    /// Roughness of the clear coat.
    pub clearcoat_roughness: f32,
    /// Procedural hull layers.
    pub hull: HullParams,
    /// Lit areas of the emission.
    pub emission_map: EmissionMapParams,
    /// Layer of the images given to `set_images` that the base colour is multiplied by, on the
    /// object's UVs (`None` = plain colour; a layer past the end reads as none).
    pub base_map: Option<u32>,
    /// Multiply the colour by a checkerboard of the object's triplanar UVs.
    pub checker: bool,
    /// Checker cells per UV unit.
    pub uv_scale: f32,
}

impl MaterialParams {
    /// The look of an object without material (index 0 of the palette).
    pub const DEFAULT: MaterialParams = MaterialParams {
        base_color: [0.34, 0.40, 0.53],
        metallic: 0.0,
        roughness: 0.6,
        emission: [0.0; 3],
        emission_strength: 1.0,
        specular: 0.5,
        clearcoat: 0.0,
        clearcoat_roughness: 0.1,
        hull: HullParams::OFF,
        emission_map: EmissionMapParams::SOLID,
        base_map: None,
        checker: false,
        uv_scale: 1.0,
    };

    fn bytes(&self) -> Vec<u8> {
        let [r, g, b] = self.base_color;
        let [er, eg, eb] = self.emission;
        f32_bytes(&[
            r,
            g,
            b,
            self.metallic,
            er,
            eg,
            eb,
            self.emission_strength,
            self.roughness,
            self.uv_scale,
            if self.checker { 1.0 } else { 0.0 },
            self.specular,
            self.clearcoat,
            self.clearcoat_roughness,
            self.base_map.map_or(0.0, |layer| layer as f32 + 1.0),
            0.0,
            self.hull.plates,
            self.hull.plate_size,
            self.hull.line_width,
            self.hull.variation,
            self.hull.wear,
            self.hull.dirt,
            self.hull.seed as f32,
            0.0,
            self.emission_map.pattern as f32,
            self.emission_map.cell_size,
            self.emission_map.aspect,
            self.emission_map.fill,
            self.emission_map.lit,
            self.emission_map.variation,
            self.emission_map.seed as f32,
            0.0,
        ])
    }
}

impl Default for MaterialParams {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Bind group layout of the material buffers (group 2 of the mesh pipelines).
pub(crate) fn layout(device: &Device) -> BindGroupLayout {
    let storage = |binding| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("viewport_materials_layout"),
        entries: &[
            storage(0),
            storage(1),
            BindGroupLayoutEntry {
                binding: 2,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            BindGroupLayoutEntry {
                binding: 3,
                visibility: ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// The two storage buffers, the base maps and their bind group; the buffers grow on demand.
pub(crate) struct MaterialBuffers {
    palette: Buffer,
    table: Buffer,
    maps: BaseMaps,
    bind_group: BindGroup,
}

fn make_buffer(device: &Device, label: &str, bytes: usize) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: bytes.next_power_of_two().max(MATERIAL_SIZE) as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn make_bind_group(
    device: &Device,
    layout: &BindGroupLayout,
    (palette, table): (&Buffer, &Buffer),
    maps: &BaseMaps,
) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("viewport_materials_bind"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: palette.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: table.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(maps.view()),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(maps.sampler()),
            },
        ],
    })
}

impl MaterialBuffers {
    pub(crate) fn new(device: &Device, queue: &Queue, layout: &BindGroupLayout) -> Self {
        let palette = make_buffer(device, "viewport_palette", MATERIAL_SIZE);
        let table = make_buffer(device, "viewport_face_materials", MATERIAL_SIZE);
        let maps = BaseMaps::empty(device, queue);
        let bind_group = make_bind_group(device, layout, (&palette, &table), &maps);
        Self {
            palette,
            table,
            maps,
            bind_group,
        }
    }

    /// The bind group to set on group 2.
    pub(crate) fn bind_group(&self) -> &BindGroup {
        &self.bind_group
    }

    /// Uploads this frame's palette (entry 0 is the default material, then `materials`) and the
    /// face-index table.
    pub(crate) fn update(
        &mut self,
        (device, queue): (&Device, &Queue),
        layout: &BindGroupLayout,
        (materials, images): (&[MaterialParams], &[ImageData]),
        table: &[u32],
    ) {
        let mut palette = MaterialParams::DEFAULT.bytes();
        for material in materials {
            palette.extend(material.bytes());
        }
        let table = u32_bytes(table);
        let mut grown = false;
        if !self.maps.is_for(images) {
            self.maps = if images.is_empty() {
                BaseMaps::empty(device, queue)
            } else {
                BaseMaps::build(device, queue, images)
            };
            grown = true;
        }
        if palette.len() as u64 > self.palette.size() {
            self.palette = make_buffer(device, "viewport_palette", palette.len());
            grown = true;
        }
        if table.len() as u64 > self.table.size() {
            self.table = make_buffer(device, "viewport_face_materials", table.len());
            grown = true;
        }
        if grown {
            self.bind_group =
                make_bind_group(device, layout, (&self.palette, &self.table), &self.maps);
        }
        queue.write_buffer(&self.palette, 0, &palette);
        if !table.is_empty() {
            queue.write_buffer(&self.table, 0, &table);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_has_the_declared_size_and_layout() {
        let bytes = MaterialParams {
            base_color: [0.1, 0.2, 0.3],
            metallic: 0.4,
            roughness: 0.5,
            emission: [0.6, 0.7, 0.8],
            emission_strength: 9.0,
            specular: 0.25,
            clearcoat: 0.75,
            clearcoat_roughness: 0.125,
            hull: HullParams {
                plates: 0.1,
                plate_size: 0.2,
                line_width: 0.3,
                variation: 0.4,
                wear: 0.5,
                dirt: 0.6,
                seed: 7,
            },
            emission_map: EmissionMapParams {
                pattern: 2,
                cell_size: 0.7,
                aspect: 0.8,
                fill: 0.9,
                lit: 0.6,
                variation: 0.5,
                seed: 11,
            },
            base_map: Some(4),
            checker: true,
            uv_scale: 2.0,
        }
        .bytes();
        assert_eq!(bytes.len(), MATERIAL_SIZE);
        let f = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([f(0), f(1), f(2), f(3)], [0.1, 0.2, 0.3, 0.4]);
        assert_eq!([f(4), f(5), f(6), f(7)], [0.6, 0.7, 0.8, 9.0]);
        assert_eq!([f(8), f(9), f(10), f(11)], [0.5, 2.0, 1.0, 0.25]);
        assert_eq!([f(12), f(13), f(14)], [0.75, 0.125, 5.0]);
        assert_eq!([f(16), f(17), f(18), f(19)], [0.1, 0.2, 0.3, 0.4]);
        assert_eq!([f(20), f(21), f(22)], [0.5, 0.6, 7.0]);
        assert_eq!([f(24), f(25), f(26), f(27)], [2.0, 0.7, 0.8, 0.9]);
        assert_eq!([f(28), f(29), f(30)], [0.6, 0.5, 11.0]);
    }
}
