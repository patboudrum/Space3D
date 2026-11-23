//! The offscreen colour and depth textures the viewport renders into.

use wgpu::{
    BindGroup, Device, Extent3d, Texture, TextureAspect, TextureDescriptor, TextureDimension,
    TextureUsages, TextureView, TextureViewDescriptor,
};

use crate::pipelines::Pipelines;
use crate::viewport::{COLOR_FORMAT, DEPTH_FORMAT, DISPLAY_FORMAT};

pub(crate) struct Target {
    pub size: [u32; 2],
    pub color: Texture,
    pub color_view: TextureView,
    pub display_view: TextureView,
    pub depth_view: TextureView,
    /// The depth texture, for the depth pass of an export to read back.
    pub depth: Texture,
    /// The depth alone, for the passes that read it as a texture.
    pub depth_only: TextureView,
    /// The depth as a texture, for the lens flares (see `flare.rs`).
    pub depth_bind: BindGroup,
    /// Where the scene is drawn when depth of field is on (the blur then writes `color`).
    pub scene_view: TextureView,
    /// The scene colour and depth, for the depth-of-field blur.
    pub dof_bind: BindGroup,
}

impl Target {
    /// GPU memory of the colour, scene and depth textures.
    pub fn bytes(&self) -> u64 {
        let texel =
            |format: wgpu::TextureFormat| u64::from(format.block_copy_size(None).unwrap_or(4));
        let pixels = u64::from(self.size[0]) * u64::from(self.size[1]);
        pixels * (2 * texel(COLOR_FORMAT) + texel(DEPTH_FORMAT))
    }

    /// Textures of `size` pixels (already clamped to the device limits).
    pub fn new(device: &Device, pipelines: &Pipelines, size: [u32; 2]) -> Self {
        let extent = Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let color = device.create_texture(&TextureDescriptor {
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
        let depth = device.create_texture(&TextureDescriptor {
            label: Some("viewport_depth"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth_only = depth.create_view(&TextureViewDescriptor {
            aspect: TextureAspect::DepthOnly,
            ..Default::default()
        });
        let scene = device.create_texture(&TextureDescriptor {
            label: Some("viewport_scene"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let scene_view = scene.create_view(&TextureViewDescriptor::default());
        let dof_bind =
            crate::dof::bind_group(device, &pipelines.dof_layout, &scene_view, &depth_only);
        Self {
            size,
            scene_view,
            dof_bind,
            color,
            color_view,
            display_view,
            depth_view: depth.create_view(&TextureViewDescriptor::default()),
            depth_bind: crate::flare::depth_bind_group(
                device,
                &pipelines.depth_layout,
                &depth_only,
            ),
            depth_only,
            depth,
        }
    }
}
