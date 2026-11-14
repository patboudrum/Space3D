//! Asteroid fields in the viewport (P4.5): the rocks of a field node are built off the UI thread,
//! uploaded once and drawn by instancing with level of detail (ADR-0029, same scheme as
//! [`crate::city`]).
//!
//! A field is rebuilt only when its recipe changes. Moving the node only recomputes the instance
//! matrices. While a new model is being built the previous one stays on screen.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use glam::{DMat4, DQuat, DVec3, Quat};
use space3d_gen::{AsteroidModel, GenError, Recipe, RockPlacement, asteroid_model, field_params};
use space3d_render::{Instance, InstanceBatch, LodLevel, MeshKey, ViewportRenderer};
use space3d_ui::{MaterialId, NodeId, SceneField};

use crate::viewport::object_id;

use crate::city::Focus;

/// Rock meshes live in their own key space, between the scene meshes and the cities'.
const FIRST_KEY: MeshKey = 1 << 61;

/// Pixel thresholds as fractions of the viewport height: the 1 280-triangle rock when it spans
/// this share of the view, then 320 and 80 triangles, then the bounding box (at least a pixel).
const LEVEL_FRACTIONS: [f32; 3] = [0.04, 0.012, 0.004];
const BOX_MIN_PIXELS: f32 = 1.0;

/// What the viewport draws for the fields of a frame.
#[derive(Default)]
pub struct FieldFrame {
    /// One batch per rock model of every ready field.
    pub batches: Vec<InstanceBatch>,
    /// GPU meshes in use (the viewport frees every other mesh).
    pub keep: Vec<MeshKey>,
    /// A field seen for the first time: where the camera should look.
    pub focus: Option<Focus>,
}

type Built = Result<AsteroidModel, GenError>;

/// A field whose meshes are on the GPU.
struct Ready {
    /// GPU keys of the levels of detail of every rock model.
    keys: Vec<Vec<MeshKey>>,
    placements: Vec<RockPlacement>,
    /// World matrix the instances were computed for, and the instances of each model.
    world: DMat4,
    instances: Vec<Arc<[Instance]>>,
}

#[derive(Default)]
struct Entry {
    requested: Option<Recipe>,
    pending: Option<Receiver<Built>>,
    ready: Option<Ready>,
}

/// The asteroid fields of the scene, as the viewport keeps them.
#[derive(Default)]
pub struct FieldLayer {
    entries: HashMap<NodeId, Entry>,
    next_key: MeshKey,
}

impl FieldLayer {
    /// Whether a model is still being built (the viewport must be redrawn when it lands).
    pub fn busy(&self) -> bool {
        self.entries.values().any(|e| e.pending.is_some())
    }

    /// Brings the layer in line with `fields` and returns what to draw. `index_of` gives the
    /// palette index of a material; `view_height` is the viewport height in pixels.
    pub fn update(
        &mut self,
        renderer: &mut ViewportRenderer,
        fields: &[SceneField],
        index_of: &dyn Fn(Option<MaterialId>) -> u32,
        view_height: u32,
    ) -> FieldFrame {
        let present: HashSet<NodeId> = fields.iter().map(|f| f.node).collect();
        self.entries.retain(|node, _| present.contains(node));
        let mut out = FieldFrame::default();
        for field in fields {
            let fresh = !self.entries.contains_key(&field.node);
            let entry = self.entries.entry(field.node).or_default();
            if fresh {
                out.focus = focus_of(field);
            }
            if entry.requested.as_ref() != Some(&field.recipe) {
                entry.requested = Some(field.recipe.clone());
                // Replacing the receiver abandons the build in progress.
                entry.pending = spawn(field.recipe.clone());
            }
            if self.next_key < FIRST_KEY {
                self.next_key = FIRST_KEY;
            }
            entry.poll(renderer, &mut self.next_key);
            if let Some(ready) = &mut entry.ready {
                ready.keys.iter().for_each(|k| out.keep.extend(k));
                ready.refresh(field.world);
                let material = index_of(field.material);
                out.batches.extend(ready.batches(
                    material,
                    object_id(field.node),
                    view_height as f32,
                ));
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
                tracing::error!("the asteroid builder stopped without a result");
                self.pending = None;
                return;
            }
        };
        self.pending = None;
        match built {
            Ok(model) => {
                tracing::debug!(
                    "asteroid field ready: {} rocks, {} models",
                    model.placements.len(),
                    model.variants.len()
                );
                self.ready = Some(Ready::upload(renderer, next_key, model));
            }
            // The editor validates recipes before storing them, so this is a bug, not a user
            // error; the previous model (if any) stays on screen.
            Err(err) => tracing::error!("cannot build the asteroid field: {err}"),
        }
    }
}

impl Ready {
    fn upload(
        renderer: &mut ViewportRenderer,
        next_key: &mut MeshKey,
        model: AsteroidModel,
    ) -> Self {
        let keys = model
            .variants
            .iter()
            .map(|variant| {
                variant
                    .levels
                    .iter()
                    .map(|mesh| {
                        *next_key += 1;
                        renderer.upload_mesh(*next_key, &mesh.flat_mesh());
                        *next_key
                    })
                    .collect()
            })
            .collect();
        Self {
            keys,
            placements: model.placements,
            world: DMat4::NAN,
            instances: Vec::new(),
        }
    }

    /// Recomputes the instances if the field moved (or never had any).
    fn refresh(&mut self, world: DMat4) {
        if self.world != world || self.instances.is_empty() {
            self.instances = instances(&self.placements, self.keys.len(), world);
            self.world = world;
        }
    }

    fn batches(&self, material: u32, id: u32, view_height: f32) -> Vec<InstanceBatch> {
        self.keys
            .iter()
            .zip(&self.instances)
            .map(|(keys, instances)| InstanceBatch {
                levels: keys
                    .iter()
                    .zip(LEVEL_FRACTIONS)
                    .map(|(&mesh, fraction)| LodLevel {
                        mesh,
                        material,
                        face_materials: None,
                        min_pixels: view_height * fraction,
                    })
                    .collect(),
                box_pixels: BOX_MIN_PIXELS,
                instances: Arc::clone(instances),
                id,
            })
            .collect()
    }
}

/// Runs [`asteroid_model`] on its own thread. `None` if the thread cannot start (reported).
fn spawn(recipe: Recipe) -> Option<Receiver<Built>> {
    let (sender, receiver) = mpsc::channel();
    let started = std::thread::Builder::new()
        .name("asteroid-model".into())
        .spawn(move || {
            // The receiver may be gone (the recipe changed again): nobody to tell, fine.
            let _ = sender.send(asteroid_model(&recipe));
        });
    match started {
        Ok(_) => Some(receiver),
        Err(err) => {
            tracing::error!("cannot start the asteroid builder: {err}");
            None
        }
    }
}

/// The instances of every rock model for a field placed by `world`.
fn instances(placements: &[RockPlacement], models: usize, world: DMat4) -> Vec<Arc<[Instance]>> {
    let (scale, rotation, translation) = world.to_scale_rotation_translation();
    let mut by_model: Vec<Vec<Instance>> = vec![Vec::new(); models];
    for p in placements {
        let [x, y, z, w] = p.rotation;
        let own = DQuat::from_xyzw(f64::from(x), f64::from(y), f64::from(z), f64::from(w));
        let turn = rotation * own;
        by_model[p.variant as usize].push(Instance {
            position: translation + rotation * (scale * DVec3::from(p.position)),
            rotation: Quat::from_xyzw(turn.x as f32, turn.y as f32, turn.z as f32, turn.w as f32),
            scale: glam::Vec3::from(p.scale) * scale.as_vec3(),
        });
    }
    by_model.into_iter().map(Arc::from).collect()
}

/// The camera target for a field seen for the first time.
fn focus_of(field: &SceneField) -> Option<Focus> {
    let recipe = field.recipe.validated().ok()?;
    let extent = field_params(&recipe.params).extent();
    let (scale, _, translation) = field.world.to_scale_rotation_translation();
    (extent.is_finite() && translation.is_finite()).then_some(Focus {
        center: translation,
        extent: extent * scale.max_element().max(1e-9),
    })
}

#[cfg(test)]
mod tests;
