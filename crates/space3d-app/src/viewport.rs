//! Glue between the UI viewport panel and the offscreen renderer: applies camera gestures,
//! resizes the target, renders, and exposes the image to egui as a native texture.

use std::collections::HashMap;

use egui_wgpu::RenderState;
use space3d_render::{
    Camera, DrawLight, DrawObject, DrawVolume, EmissionMapParams, HullParams, ImageData,
    MaterialParams, MeshKey, ViewportRenderer,
};
use space3d_render::{FrameStats, InstanceStats};
use space3d_ui::{
    AoParams, EmissionPattern, FogParams, ImageId, LensParams, Material, MaterialId, PerfReport,
    PostParams, SceneCity, SceneField, SceneImage, SceneLight, SceneObject, SceneVolume,
    ShadowParams, TextureId, ViewportFrame, ViewportView, WorldParams,
};

use crate::asteroids::FieldLayer;
use crate::city::CityLayer;
use crate::image_export::{Event, ImageExporter};
use crate::pose_hold::PoseHold;

/// What the ID pass writes for a scene node: its number plus one (0 is "nothing").
pub fn object_id(node: space3d_ui::NodeId) -> u32 {
    space3d_ui::object_id(node)
}

/// Owns the camera and the offscreen renderer of the (single, shared) 3D viewport.
pub struct ViewportBridge {
    state: RenderState,
    renderer: ViewportRenderer,
    camera: Camera,
    texture: Option<TextureId>,
    cities: CityLayer,
    fields: FieldLayer,
    exporter: ImageExporter,
    /// What the export did since the application last asked.
    export_event: Option<Event>,
    /// What the last frame cost and drew, for the performance overlay.
    perf: PerfReport,
    /// A point of view the UI asked for (a template's camera) while a city or field was still
    /// being built: when that one lands, the camera goes back to it instead of standing off the
    /// new object. Dropped by any camera gesture, or once nothing is being built.
    held_pose: PoseHold,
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
            exporter: ImageExporter::default(),
            export_event: None,
            perf: PerfReport::default(),
            held_pose: PoseHold::default(),
        }
    }

    /// The cost of the last frame, for the performance overlay.
    pub fn perf(&self) -> PerfReport {
        self.perf.clone()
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

    /// Looks at a freshly built city or field from outside (they are far larger than the default
    /// view), unless a template's point of view is waiting for them.
    fn focus_on(&mut self, centre: glam::DVec3, extent: f64) {
        if let Some(pose) = self.held_pose.pose() {
            self.camera.look_from(pose.eye, pose.forward, pose.look_at);
        } else {
            self.camera.target = centre;
            self.camera.distance = extent * 1.5;
        }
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
        (materials, images): Library<'_>,
        (world, lights, volumes, lens, fog, shadows, ao, post): (
            &WorldParams,
            &[SceneLight],
            &[SceneVolume],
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
        if let Some(pose) = frame.view_pose {
            self.camera.look_from(pose.eye, pose.forward, pose.look_at);
            self.held_pose.set(pose);
        } else if let Some(bounds) = frame.frame_bounds {
            let [width, height] = frame.size_px.map(f64::from);
            self.camera.frame_bounds(bounds, width / height.max(1.0));
            self.held_pose.drop_pose();
        }
        let [ox, oy] = frame.orbit.map(f64::from);
        let [px, py] = frame.pan.map(f64::from);
        if frame.orbit != [0.0; 2] || frame.pan != [0.0; 2] || frame.zoom != 0.0 {
            self.held_pose.drop_pose();
        }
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
        // Layer of an image in the texture array: its place in the library.
        let layers: HashMap<ImageId, u32> = images
            .iter()
            .enumerate()
            .map(|(i, (id, _))| (*id, i as u32))
            .collect();
        let palette: Vec<MaterialParams> = materials
            .iter()
            .map(|(_, material)| {
                let mut params = material_params(material);
                params.base_map = material.base_map.and_then(|id| layers.get(&id).copied());
                params
            })
            .collect();
        let pictures: Vec<ImageData> = images
            .iter()
            .map(|(_, image)| ImageData {
                size: [image.width(), image.height()],
                rgba: image.rgba().clone(),
            })
            .collect();
        self.renderer.set_images(&pictures);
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
        let volumes: Vec<DrawVolume> = volumes
            .iter()
            .map(|v| DrawVolume {
                params: v.volume,
                world: v.world,
            })
            .collect();
        self.renderer.set_volumes(&volumes);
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
                    faces: object.faces.clone(),
                    mirror_faces: object.mirror_faces.clone(),
                    material: object_material,
                    planet: object.planet,
                    star: object.star,
                    id: object_id(object.node),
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
            self.focus_on(focus.center, focus.extent);
        }
        let field_frame =
            self.fields
                .update(&mut self.renderer, fields, &index_of, frame.size_px[1]);
        if let Some(focus) = field_frame.focus {
            self.focus_on(focus.center, focus.extent);
        }
        self.held_pose.end_frame(self.city_busy());
        let mut batches = city_frame.batches;
        batches.extend(field_frame.batches);
        // An export that was asked for starts with the scene of this very frame.
        if let Some(request) = self.exporter.take_pending() {
            let scene = (self.camera, draw.clone(), batches.clone());
            self.export_event = self.exporter.start(&mut self.renderer, request, scene);
        }
        // Meshes nobody draws any more (replaced by an edit, deleted) free their GPU buffers;
        // an undo uploads them again. Not while tiles are drawn: they still need theirs.
        if !self.exporter.running() {
            self.renderer.retain_meshes(|key| {
                draw.iter().any(|d| d.mesh == key)
                    || city_frame.keep.contains(&key)
                    || field_frame.keep.contains(&key)
            });
        }
        let instances = self
            .renderer
            .render_instanced(&self.camera, &draw, &batches);
        self.perf = perf_report(self.renderer.frame_stats(), &instances);
        if let Some(event) = self.exporter.step(&mut self.renderer) {
            self.export_event = Some(event);
        }
        self.texture
    }

    /// Asks for the image export `request` (it starts on the next frame of the view).
    pub fn request_export(&mut self, request: space3d_ui::ImageRequest) {
        self.exporter.request(request);
    }

    /// Stops the image export, if one is running or waiting.
    pub fn cancel_export(&mut self) {
        self.exporter.cancel();
        self.export_event = None;
    }

    /// `true` while an image export is waiting or running (keep drawing frames).
    pub fn exporting(&self) -> bool {
        self.exporter.busy()
    }

    /// What the image export did since the last call.
    pub fn take_export_event(&mut self) -> Option<Event> {
        self.export_event.take()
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

/// The material and image libraries of the scene, by id.
pub type Library<'a> = (&'a [(MaterialId, Material)], &'a [(ImageId, SceneImage)]);

/// A scene material as the real-time renderer takes it.
/// The renderer's numbers for the overlay.
fn perf_report(frame: &FrameStats, instances: &InstanceStats) -> PerfReport {
    PerfReport {
        cpu_ms: frame.total_ms,
        prepare_ms: frame.prepare_ms,
        draw_calls: frame.draw_calls,
        triangles: frame.triangles,
        objects_drawn: frame.objects_drawn,
        objects_culled: frame.objects_culled,
        objects_reduced: frame.objects_reduced,
        instances_total: instances.total,
        instances_drawn: instances.drawn(),
        instances_culled: instances.culled,
        instances_small: instances.too_small,
        mesh_bytes: frame.mesh_bytes,
        buffer_bytes: frame.buffer_bytes,
        target_bytes: frame.target_bytes,
        gpu_ms: frame
            .gpu
            .map(|gpu| [gpu.shadows_ms, gpu.scene_ms, gpu.post_ms]),
    }
}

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
        base_map: None, // the caller maps the image to its layer
        checker: material.checker,
        uv_scale: material.uv_scale,
    }
}
