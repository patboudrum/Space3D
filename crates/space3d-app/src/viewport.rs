//! Glue between the UI viewport panel and the offscreen renderer: applies camera gestures,
//! resizes the target, renders, and exposes the image to egui as a native texture.

use std::collections::HashMap;

use egui_wgpu::RenderState;
use space3d_render::{
    Camera, DrawLight, DrawObject, EmissionMapParams, HullParams, MaterialParams, MeshKey,
    ViewportRenderer,
};
use space3d_ui::{
    AoParams, EmissionPattern, FogParams, LensParams, Material, MaterialId, PostParams, SceneCity,
    SceneField, SceneLight, SceneObject, ShadowParams, TextureId, ViewportFrame, ViewportView,
    WorldParams,
};

use crate::asteroids::FieldLayer;
use crate::city::CityLayer;

/// Owns the camera and the offscreen renderer of the (single, shared) 3D viewport.
pub struct ViewportBridge {
    state: RenderState,
    renderer: ViewportRenderer,
    camera: Camera,
    texture: Option<TextureId>,
    cities: CityLayer,
    fields: FieldLayer,
}

impl ViewportBridge {
    /// Creates the renderer on the same device as the UI.
    pub fn new(state: RenderState) -> Self {
        let renderer = ViewportRenderer::new(&state.device, &state.queue);
        Self {
            state,
            renderer,
            camera: Camera::default(),
            texture: None,
            cities: CityLayer::default(),
            fields: FieldLayer::default(),
        }
    }

    /// Whether an egui texture is bound yet (false before the first render).
    pub fn has_texture(&self) -> bool {
        self.texture.is_some()
    }

    /// Whether a city or an asteroid field is still being built (the view must be redrawn when
    /// it is ready).
    pub fn city_busy(&self) -> bool {
        self.cities.busy() || self.fields.busy()
    }

    /// The camera as the UI needs it for picking and gizmos.
    pub fn view(&self) -> ViewportView {
        let (right, up, forward) = self.camera.basis_f64();
        ViewportView {
            eye: self.camera.eye(),
            right,
            up,
            forward,
            tan_half_fov: (self.camera.fov_y * 0.5).tan(),
        }
    }

    /// Applies this frame's gestures, renders the scene objects with the material library and
    /// the world (sky and light), and returns the texture to display.
    pub fn update(
        &mut self,
        frame: &ViewportFrame,
        objects: &[SceneObject],
        cities: &[SceneCity],
        fields: &[SceneField],
        materials: &[(MaterialId, Material)],
        (world, lights, lens, fog, shadows, ao, post): (
            &WorldParams,
            &[SceneLight],
            &LensParams,
            &FogParams,
            &ShadowParams,
            &AoParams,
            &PostParams,
        ),
    ) -> Option<TextureId> {
        if frame.reset {
            self.camera.reset();
        }
        // The lens sets the field of view; picking and gizmos read it back through `view()`.
        self.camera.fov_y = lens.fov_y();
        let [ox, oy] = frame.orbit.map(f64::from);
        let [px, py] = frame.pan.map(f64::from);
        self.camera.orbit(ox, oy);
        self.camera.pan(px, py, f64::from(frame.size_px[1]));
        self.camera.zoom(f64::from(frame.zoom));

        if self.renderer.resize(frame.size_px) {
            self.bind_texture();
        }
        // Palette index of a material: 0 is the built-in default look, then the library in order.
        let indices: HashMap<MaterialId, u32> = materials
            .iter()
            .enumerate()
            .map(|(i, (id, _))| (*id, i as u32 + 1))
            .collect();
        let index_of =
            |id: Option<MaterialId>| id.and_then(|id| indices.get(&id).copied()).unwrap_or(0);
        let palette: Vec<MaterialParams> = materials
            .iter()
            .map(|(_, material)| material_params(material))
            .collect();
        self.renderer.set_materials(&palette);
        self.renderer.set_world(world);
        let lights: Vec<DrawLight> = lights
            .iter()
            .map(|l| DrawLight {
                light: l.light,
                world: l.world,
            })
            .collect();
        self.renderer.set_lights(&lights);
        self.renderer.set_lens(lens);
        self.renderer.set_fog(fog);
        self.renderer.set_shadows(shadows);
        self.renderer.set_ao(ao);
        self.renderer.set_post(post);
        let draw: Vec<DrawObject> = objects
            .iter()
            .map(|object| {
                // The mesh identity is the GPU key: an edit yields a new key, undo finds the old one.
                let key: MeshKey = object.mesh.id();
                if !self.renderer.has_mesh(key) {
                    self.renderer.upload_mesh(key, &object.mesh.flat_mesh());
                }
                let object_material = index_of(object.material);
                DrawObject {
                    mesh: key,
                    world: object.world,
                    selected: object.selected,
                    face: object.face,
                    material: object_material,
                    planet: object.planet,
                    star: object.star,
                    face_materials: object.face_materials.as_ref().map(|faces| {
                        faces
                            .iter()
                            .map(|&face| face.map_or(object_material, |id| index_of(Some(id))))
                            .collect()
                    }),
                }
            })
            .collect();
        let city_frame =
            self.cities
                .update(&mut self.renderer, cities, &index_of, frame.size_px[1]);
        if let Some(focus) = city_frame.focus {
            // A city is far larger than the default view: look at it from outside.
            self.camera.target = focus.center;
            self.camera.distance = focus.extent * 1.5;
        }
        let field_frame =
            self.fields
                .update(&mut self.renderer, fields, &index_of, frame.size_px[1]);
        if let Some(focus) = field_frame.focus {
            self.camera.target = focus.center;
            self.camera.distance = focus.extent * 1.5;
        }
        let mut batches = city_frame.batches;
        batches.extend(field_frame.batches);
        // Meshes nobody draws any more (replaced by an edit, deleted) free their GPU buffers;
        // an undo uploads them again.
        self.renderer.retain_meshes(|key| {
            draw.iter().any(|d| d.mesh == key)
                || city_frame.keep.contains(&key)
                || field_frame.keep.contains(&key)
        });
        self.renderer
            .render_instanced(&self.camera, &draw, &batches);
        self.texture
    }

    /// (Re)binds the renderer's current target to an egui texture id.
    fn bind_texture(&mut self) {
        let Some(view) = self.renderer.display_view() else {
            return;
        };
        let mut egui_renderer = self.state.renderer.write();
        match self.texture {
            Some(id) => egui_renderer.update_egui_texture_from_wgpu_texture(
                &self.state.device,
                view,
                wgpu::FilterMode::Linear,
                id,
            ),
            None => {
                self.texture = Some(egui_renderer.register_native_texture(
                    &self.state.device,
                    view,
                    wgpu::FilterMode::Linear,
                ));
            }
        }
    }
}

/// A scene material as the real-time renderer takes it.
fn material_params(material: &Material) -> MaterialParams {
    MaterialParams {
        base_color: material.base_color,
        metallic: material.metallic,
        roughness: material.roughness,
        emission: material.emission,
        emission_strength: material.emission_strength,
        specular: material.specular,
        clearcoat: material.clearcoat,
        clearcoat_roughness: material.clearcoat_roughness,
        hull: HullParams {
            plates: material.hull.plates,
            plate_size: material.hull.plate_size,
            line_width: material.hull.line_width,
            variation: material.hull.variation,
            wear: material.hull.wear,
            dirt: material.hull.dirt,
            seed: material.hull.seed,
        },
        emission_map: EmissionMapParams {
            pattern: match material.emission_map.pattern {
                EmissionPattern::Solid => 0,
                EmissionPattern::Bands => 1,
                EmissionPattern::Windows => 2,
            },
            cell_size: material.emission_map.cell_size,
            aspect: material.emission_map.aspect,
            fill: material.emission_map.fill,
            lit: material.emission_map.lit,
            variation: material.emission_map.variation,
            seed: material.emission_map.seed,
        },
        checker: material.checker,
        uv_scale: material.uv_scale,
    }
}
