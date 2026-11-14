//! Cities in the viewport (P3.7b): the model of a city node is built off the UI thread, uploaded
//! once and drawn by instancing with level of detail (ADR-0022, ADR-0023).
//!
//! A city is rebuilt only when its recipe changes. Moving the node only recomputes the instance
//! matrices (a few milliseconds for 10^5 buildings). While a new model is being built the previous
//! one stays on screen, so editing a parameter never blinks.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use glam::{DMat4, DQuat, DVec3, Quat};
use space3d_gen::{CityModel, CityParams, GenError, Placement, Recipe, Surface, city_model};
use space3d_render::{Instance, InstanceBatch, LodLevel, MeshKey, ViewportRenderer};
use space3d_ui::{MaterialId, NodeId, SceneCity};

use crate::viewport::object_id;

/// City meshes live in their own key space, far above the ids of scene meshes (see
/// `SharedMesh::id`).
const FIRST_KEY: MeshKey = 1 << 62;

/// Pixel thresholds as fractions of the viewport height: full detail when a building spans this
/// share of the view, then the plain silhouette, then the bounding box (at least a pixel and a half).
const FULL_DETAIL: f32 = 0.08;
const PLAIN: f32 = 0.012;
const BOX_MIN_PIXELS: f32 = 1.5;

/// What the viewport draws for the cities of a frame.
#[derive(Default)]
pub struct CityFrame {
    /// One batch per building prototype of every ready city.
    pub batches: Vec<InstanceBatch>,
    /// GPU meshes in use (the viewport frees every other mesh).
    pub keep: Vec<MeshKey>,
    /// A city seen for the first time: where the camera should look.
    pub focus: Option<Focus>,
}

/// A region the camera should frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Focus {
    /// Centre of the city in world space.
    pub center: DVec3,
    /// Side of the city, in world units.
    pub extent: f64,
}

type Built = Result<CityModel, GenError>;

/// A city whose meshes are on the GPU.
struct Ready {
    /// GPU keys of the full and plain meshes of every prototype.
    keys: Vec<(MeshKey, MeshKey)>,
    /// Surface of each face of the full mesh of every prototype.
    faces: Vec<Vec<Surface>>,
    placements: Vec<Placement>,
    /// World matrix the instances were computed for, and the instances of each prototype.
    world: DMat4,
    instances: Vec<Arc<[Instance]>>,
}

#[derive(Default)]
struct Entry {
    requested: Option<Recipe>,
    pending: Option<Receiver<Built>>,
    ready: Option<Ready>,
}

/// The cities of the scene, as the viewport keeps them.
#[derive(Default)]
pub struct CityLayer {
    entries: HashMap<NodeId, Entry>,
    next_key: MeshKey,
}

impl CityLayer {
    /// Whether a model is still being built (the viewport must be redrawn when it lands).
    pub fn busy(&self) -> bool {
        self.entries.values().any(|e| e.pending.is_some())
    }

    /// Brings the layer in line with `cities` and returns what to draw. `index_of` gives the
    /// palette index of a material; `view_height` is the viewport height in pixels.
    pub fn update(
        &mut self,
        renderer: &mut ViewportRenderer,
        cities: &[SceneCity],
        index_of: &dyn Fn(Option<MaterialId>) -> u32,
        view_height: u32,
    ) -> CityFrame {
        let present: HashSet<NodeId> = cities.iter().map(|c| c.node).collect();
        self.entries.retain(|node, _| present.contains(node));
        let mut out = CityFrame::default();
        for city in cities {
            let fresh = !self.entries.contains_key(&city.node);
            let entry = self.entries.entry(city.node).or_default();
            if fresh {
                out.focus = focus_of(city);
            }
            if entry.requested.as_ref() != Some(&city.recipe) {
                entry.requested = Some(city.recipe.clone());
                // Replacing the receiver abandons the build in progress.
                entry.pending = spawn(city.recipe.clone());
            }
            if self.next_key < FIRST_KEY {
                self.next_key = FIRST_KEY;
            }
            entry.poll(renderer, &mut self.next_key);
            if let Some(ready) = &mut entry.ready {
                ready
                    .keys
                    .iter()
                    .for_each(|&(a, b)| out.keep.extend([a, b]));
                ready.refresh(city.world);
                out.batches
                    .extend(ready.batches(city, index_of, view_height as f32));
            }
        }
        out
    }
}

impl Entry {
    /// Takes the finished model, if any, uploads it and makes it the one on screen.
    fn poll(&mut self, renderer: &mut ViewportRenderer, next_key: &mut MeshKey) {
        let Some(receiver) = &self.pending else {
            return;
        };
        let built = match receiver.try_recv() {
            Ok(built) => built,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                tracing::error!("the city builder stopped without a result");
                self.pending = None;
                return;
            }
        };
        self.pending = None;
        match built {
            Ok(model) => {
                tracing::debug!(
                    "city ready: {} buildings, {} prototypes",
                    model.placements.len(),
                    model.variants.len()
                );
                self.ready = Some(Ready::upload(renderer, next_key, model));
            }
            // The editor validates recipes before storing them, so this is a bug, not a user
            // error; the previous model (if any) stays on screen.
            Err(err) => tracing::error!("cannot build the city: {err}"),
        }
    }
}

impl Ready {
    fn upload(renderer: &mut ViewportRenderer, next_key: &mut MeshKey, model: CityModel) -> Self {
        let mut key = || {
            *next_key += 1;
            *next_key
        };
        let mut keys = Vec::new();
        let mut faces = Vec::new();
        for variant in &model.variants {
            let (full, plain) = (key(), key());
            renderer.upload_mesh(full, &variant.full.mesh.flat_mesh());
            renderer.upload_mesh(plain, &variant.bare.mesh.flat_mesh());
            keys.push((full, plain));
            faces.push(variant.full.surfaces.clone());
        }
        Self {
            keys,
            faces,
            placements: model.placements,
            world: DMat4::NAN,
            instances: Vec::new(),
        }
    }

    /// Recomputes the instances if the city moved (or never had any).
    fn refresh(&mut self, world: DMat4) {
        if self.world != world || self.instances.is_empty() {
            self.instances = instances(&self.placements, self.keys.len(), world);
            self.world = world;
        }
    }

    fn batches(
        &self,
        city: &SceneCity,
        index_of: &dyn Fn(Option<MaterialId>) -> u32,
        view_height: f32,
    ) -> Vec<InstanceBatch> {
        let hull = index_of(city.material);
        let of_surface = |surface: Surface| {
            city.surfaces
                .iter()
                .find(|(s, _)| *s == surface)
                .map_or(hull, |&(_, m)| index_of(Some(m)))
        };
        let full =
            |faces: &[Surface]| -> Arc<[u32]> { faces.iter().map(|&s| of_surface(s)).collect() };
        self.keys
            .iter()
            .zip(&self.faces)
            .zip(&self.instances)
            .map(
                |((&(full_key, plain_key), faces), instances)| InstanceBatch {
                    levels: vec![
                        LodLevel {
                            mesh: full_key,
                            material: hull,
                            face_materials: Some(full(faces)),
                            min_pixels: view_height * FULL_DETAIL,
                        },
                        LodLevel {
                            mesh: plain_key,
                            material: hull,
                            face_materials: None,
                            min_pixels: view_height * PLAIN,
                        },
                    ],
                    box_pixels: BOX_MIN_PIXELS,
                    instances: Arc::clone(instances),
                    id: object_id(city.node),
                },
            )
            .collect()
    }
}

/// Runs [`city_model`] on its own thread. `None` if the thread cannot start (reported).
fn spawn(recipe: Recipe) -> Option<Receiver<Built>> {
    let (sender, receiver) = mpsc::channel();
    let started = std::thread::Builder::new()
        .name("city-model".into())
        .spawn(move || {
            // The receiver may be gone (the recipe changed again): nobody to tell, fine.
            let _ = sender.send(city_model(&recipe));
        });
    match started {
        Ok(_) => Some(receiver),
        Err(err) => {
            tracing::error!("cannot start the city builder: {err}");
            None
        }
    }
}

/// The instances of every prototype for a city placed by `world`.
fn instances(placements: &[Placement], variants: usize, world: DMat4) -> Vec<Arc<[Instance]>> {
    let (scale, rotation, translation) = world.to_scale_rotation_translation();
    let mut by_variant: Vec<Vec<Instance>> = vec![Vec::new(); variants];
    for p in placements {
        let local = DVec3::new(p.position[0], 0.0, p.position[1]);
        let turn = rotation * DQuat::from_rotation_y(p.yaw);
        by_variant[p.variant as usize].push(Instance {
            position: translation + rotation * (scale * local),
            rotation: Quat::from_xyzw(turn.x as f32, turn.y as f32, turn.z as f32, turn.w as f32),
            scale: (DVec3::from(p.scale) * scale).as_vec3(),
        });
    }
    by_variant.into_iter().map(Arc::from).collect()
}

/// The camera target for a city seen for the first time.
fn focus_of(city: &SceneCity) -> Option<Focus> {
    let recipe = city.recipe.validated().ok()?;
    let extent = CityParams::from_params(&recipe.params).extent();
    let (scale, _, translation) = city.world.to_scale_rotation_translation();
    (extent.is_finite() && translation.is_finite()).then_some(Focus {
        center: translation,
        extent: extent * scale.max_element().max(1e-9),
    })
}

#[cfg(test)]
mod tests;
