//! What the 3D viewport has to draw: the mesh nodes of the scene with their world matrices,
//! including a live (not yet committed) gizmo preview.

use std::sync::Arc;

use glam::DMat4;
use space3d_core::{
    Evaluated, LightKind, LightParams, MAX_LIGHT_SIZE, MAX_LOCAL_INTENSITY, MaterialId, Modifier,
    Node, NodeId, PlanetParams, Recipe, Scene, SharedMesh, StarParams, Surface, Transform,
    VolumeParams,
};

pub(crate) use live::LiveStacks;

/// A transform being dragged: shown immediately, committed to the history on release.
pub(crate) type Preview = Option<(NodeId, Transform)>;

/// A mesh shown instead of a node's real one while a face is dragged.
pub(crate) type MeshPreview = Option<(NodeId, SharedMesh)>;

/// A modifier stack shown instead of a node's recorded one while a parameter is dragged.
pub(crate) type ModifierPreview = Option<(NodeId, Vec<Modifier>)>;

/// One mesh node ready to be drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneObject {
    /// The scene node.
    pub node: NodeId,
    /// Its mesh (the id identifies the geometry: it changes when the mesh is edited).
    pub mesh: SharedMesh,
    /// Local-to-world matrix.
    pub world: DMat4,
    /// Whether the node is selected.
    pub selected: bool,
    /// Faces of `mesh` to highlight (only set on the selected node): the ones showing the selected
    /// base faces.
    pub faces: Arc<[u32]>,
    /// Faces of `mesh` showing the mirror images of the selected base faces (modeling symmetry),
    /// highlighted in another tint (only set on the selected node).
    pub mirror_faces: Arc<[u32]>,
    /// Material of the whole object.
    pub material: Option<MaterialId>,
    /// Material override of each face of `mesh`, for objects that paint faces differently.
    pub face_materials: Option<Arc<[Option<MaterialId>]>>,
    /// Draw a procedural planet instead of the mesh (the world matrix scales it to its radius).
    pub planet: Option<PlanetParams>,
    /// Draw a star (glowing sphere and lens flare) instead of the mesh.
    pub star: Option<StarParams>,
}

/// One light node, as the viewport draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLight {
    /// The scene node.
    pub node: NodeId,
    /// Its settings.
    pub light: LightParams,
    /// Local-to-world matrix (with the live gizmo preview).
    pub world: DMat4,
}

/// One volume of haze, as the viewport draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneVolume {
    /// The scene node.
    pub node: NodeId,
    /// Its medium (with the live settings edit applied).
    pub volume: VolumeParams,
    /// Local-to-world matrix (with the live gizmo preview).
    pub world: DMat4,
}

/// Every volume node of the scene, in hierarchy order, with the live gizmo and settings
/// previews applied.
pub(crate) fn collect_volumes(
    scene: &Scene,
    preview: Preview,
    volume_preview: Option<(NodeId, VolumeParams)>,
) -> Vec<SceneVolume> {
    scene
        .volumes()
        .into_iter()
        .filter_map(|(node, stored)| {
            let volume = match volume_preview {
                Some((id, live)) if id == node => live,
                _ => stored,
            };
            Some(SceneVolume {
                node,
                volume,
                world: world_with_preview(scene, node, preview)?,
            })
        })
        .collect()
}

/// Strength of a star's light: a point light of `STAR_LIGHT_GAIN * intensity * radius^2`, i.e.
/// about 1 at ten radii for an intensity of 2 (the light of a star falls off with the square of the
/// distance in units of its radius).
const STAR_LIGHT_GAIN: f32 = 50.0;

/// Every light of the scene, with the live gizmo and settings previews applied: the light nodes in
/// hierarchy order, then the stars, which light the scene like a glowing ball of their radius
/// (clamped to what a light can be).
pub(crate) fn collect_lights(
    scene: &Scene,
    preview: Preview,
    light_preview: Option<(NodeId, LightParams)>,
    star_preview: Option<(NodeId, StarParams)>,
) -> Vec<SceneLight> {
    let mut lights: Vec<SceneLight> = scene
        .lights()
        .into_iter()
        .filter_map(|(node, stored)| {
            let light = match light_preview {
                Some((id, live)) if id == node => live,
                _ => stored,
            };
            Some(SceneLight {
                node,
                light,
                world: world_with_preview(scene, node, preview)?,
            })
        })
        .collect();
    for (node, _) in scene.walk() {
        let Some(stored) = scene.node(node).and_then(|n| n.star) else {
            continue;
        };
        let star = match star_preview {
            Some((id, live)) if id == node => live,
            _ => stored,
        };
        let Some(world) = world_with_preview(scene, node, preview) else {
            continue;
        };
        let radius = world.x_axis.truncate().length() as f32;
        let mut light = LightParams::new(LightKind::Point);
        light.color = star.color();
        light.size = radius.clamp(0.0, MAX_LIGHT_SIZE);
        light.intensity =
            (STAR_LIGHT_GAIN * star.intensity * radius * radius).clamp(0.0, MAX_LOCAL_INTENSITY);
        lights.push(SceneLight { node, light, world });
    }
    lights
}

/// A city node: the viewport draws its buildings by instancing (its ground is a normal
/// [`SceneObject`]). The buildings are rebuilt from `recipe` only when it changes.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneCity {
    /// The scene node.
    pub node: NodeId,
    /// What to build: generator `city`, seed and parameters.
    pub recipe: Recipe,
    /// Local-to-world matrix of the city (with the live gizmo preview).
    pub world: DMat4,
    /// Material of the building hulls (the node's own).
    pub material: Option<MaterialId>,
    /// Material of every other surface of the buildings (windows, beacons...).
    pub surfaces: Vec<(Surface, MaterialId)>,
}

/// Every city node of the scene, in hierarchy order.
pub(crate) fn collect_cities(scene: &Scene, preview: Preview) -> Vec<SceneCity> {
    scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| {
            let node = scene.node(id)?;
            let recipe = node
                .generator
                .as_ref()
                .filter(|r| r.generator == space3d_core::CITY_ID)?;
            Some(SceneCity {
                node: id,
                recipe: recipe.clone(),
                world: world_with_preview(scene, id, preview)?,
                material: node.material,
                surfaces: node.surface_materials.clone(),
            })
        })
        .collect()
}

/// An asteroid field node: the viewport draws its rocks by instancing (the node's own mesh is
/// only a marker, a normal [`SceneObject`]). The rocks are rebuilt from `recipe` only when it
/// changes.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneField {
    /// The scene node.
    pub node: NodeId,
    /// What to build: generator `asteroids`, seed and parameters.
    pub recipe: Recipe,
    /// Local-to-world matrix of the field (with the live gizmo preview).
    pub world: DMat4,
    /// Material of the rocks (the node's own).
    pub material: Option<MaterialId>,
}

/// Every asteroid field node of the scene, in hierarchy order.
pub(crate) fn collect_fields(scene: &Scene, preview: Preview) -> Vec<SceneField> {
    scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| {
            let node = scene.node(id)?;
            let recipe = node
                .generator
                .as_ref()
                .filter(|r| r.generator == space3d_core::ASTEROIDS_ID)?;
            Some(SceneField {
                node: id,
                recipe: recipe.clone(),
                world: world_with_preview(scene, id, preview)?,
                material: node.material,
            })
        })
        .collect()
}

/// The per-face overrides of `node`, one entry per face of the *drawn* mesh (a modifier's copies
/// share the override of their source face); `None` when no face is overridden.
fn display_face_materials(
    node: &Node,
    evaluated: Option<&Evaluated>,
    face_count: usize,
) -> Option<Arc<[Option<MaterialId>]>> {
    if node.face_materials.is_empty() {
        return None;
    }
    Some(
        (0..face_count as u32)
            .map(|face| {
                let base = evaluated.map_or(Some(face), |e| e.base_face(face))?;
                node.face_materials.get(&base).copied()
            })
            .collect(),
    )
}

/// World matrix of `id`, using the previewed transform for the node being dragged.
pub(crate) fn world_with_preview(scene: &Scene, id: NodeId, preview: Preview) -> Option<DMat4> {
    let node = scene.node(id)?;
    let local = match preview {
        Some((previewed, transform)) if previewed == id => transform,
        _ => node.transform,
    };
    let local = local.matrix();
    match node.parent {
        Some(parent) => Some(world_with_preview(scene, parent, preview)? * local),
        None => Some(local),
    }
}

/// Every mesh node of the scene, in hierarchy order (booleans of the previews computed at once).
#[cfg(test)]
pub(crate) fn collect(
    scene: &Scene,
    selection: Option<NodeId>,
    faces: (&[u32], &[u32]),
    preview: Preview,
    previews: (&MeshPreview, &ModifierPreview),
) -> Vec<SceneObject> {
    collect_live(
        scene,
        selection,
        faces,
        preview,
        previews,
        &LiveStacks::default(),
    )
}

/// [`collect`], with the booleans of the stacks being edited computed by the worker `live` feeds.
pub(crate) fn collect_live(
    scene: &Scene,
    selection: Option<NodeId>,
    (faces, mirrored): (&[u32], &[u32]),
    preview: Preview,
    (mesh_preview, modifier_preview): (&MeshPreview, &ModifierPreview),
    live: &LiveStacks,
) -> Vec<SceneObject> {
    scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| {
            let node = scene.node(id)?;
            let selected = selection == Some(id);
            // The base faces the editor selected, as the faces of the drawn mesh that show them.
            // A dragged face shows its moved base mesh; a dragged modifier parameter shows the
            // node's base mesh with the stack being edited. Either way the stack is re-run.
            let chosen: &[Modifier] = match modifier_preview {
                Some((previewed, live)) if *previewed == id => live,
                _ => &node.modifiers,
            };
            // While a gizmo drags a transform, a mirror that follows an object (or sits on the
            // dragged one) shows the plane as the drag leaves it, not the recorded one.
            let followed = preview
                .map(|_| {
                    scene.resolved_modifiers_with(id, chosen, &|n| {
                        world_with_preview(scene, n, preview)
                    })
                })
                .filter(|resolved| resolved.as_slice() != chosen);
            let stack: &[Modifier] = followed.as_deref().unwrap_or(chosen);
            let live_base = match (mesh_preview, modifier_preview) {
                (Some((previewed, base)), _) if *previewed == id => Some(base),
                (_, Some((previewed, _))) if *previewed == id => node.base_shared_mesh(),
                _ if followed.is_some() => node.base_shared_mesh(),
                _ => None,
            };
            let (mesh, shown, face_materials) = match live_base {
                Some(base) => match live.evaluate(scene, id, base, stack) {
                    Some(evaluated) => {
                        let shown = |list: &[u32]| -> Arc<[u32]> {
                            list.iter()
                                .filter_map(|&f| evaluated.display_face(f))
                                .collect()
                        };
                        let count = evaluated.mesh.face_count();
                        let painted = display_face_materials(node, Some(&evaluated), count);
                        let shown = (shown(faces), shown(mirrored));
                        (evaluated.mesh, shown, painted)
                    }
                    None => {
                        let painted = display_face_materials(node, None, base.face_count());
                        let shown = (
                            faces.iter().copied().collect(),
                            mirrored.iter().copied().collect(),
                        );
                        (base.clone(), shown, painted)
                    }
                },
                _ => {
                    let mesh = node.shared_mesh()?.clone();
                    let painted =
                        display_face_materials(node, node.evaluated.as_ref(), mesh.face_count());
                    let shown = |list: &[u32]| -> Arc<[u32]> {
                        list.iter().filter_map(|&f| node.display_face(f)).collect()
                    };
                    (mesh, (shown(faces), shown(mirrored)), painted)
                }
            };
            let (shown, shown_mirror) = shown;
            Some(SceneObject {
                node: id,
                mesh,
                material: node.material,
                face_materials,
                world: world_with_preview(scene, id, preview)?,
                selected,
                faces: if selected { shown } else { Arc::from([]) },
                mirror_faces: if selected {
                    shown_mirror
                } else {
                    Arc::from([])
                },
                planet: node.planet,
                star: node.star,
            })
        })
        .collect()
}

mod live;

#[cfg(test)]
mod boolean_tests;
#[cfg(test)]
mod link_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;
    use space3d_core::{AddNode, History, NodeKind, PrimitiveKind};

    fn add(scene: &mut Scene, kind: NodeKind, x: f64, parent: Option<NodeId>) -> NodeId {
        let id = scene.allocate_id();
        History::default()
            .execute(
                scene,
                AddNode::new(id, "n", kind)
                    .under(parent)
                    .with_transform(Transform::from_translation(DVec3::new(x, 0.0, 0.0))),
            )
            .unwrap();
        id
    }

    #[test]
    fn only_mesh_nodes_are_listed_and_the_preview_moves_descendants() {
        let cube = NodeKind::Mesh(PrimitiveKind::Cube);
        let mut scene = Scene::new();
        let group = add(&mut scene, NodeKind::Group, 10.0, None);
        let child = add(&mut scene, cube, 1.0, Some(group));
        let objects = collect(&scene, Some(child), (&[3], &[]), None, (&None, &None));
        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0].node, child);
        assert!(objects[0].selected && *objects[0].faces == [3]);
        assert_eq!(objects[0].world.w_axis.x, 11.0);

        let moved = Transform::from_translation(DVec3::new(20.0, 0.0, 0.0));
        let objects = collect(
            &scene,
            None,
            (&[3], &[]),
            Some((group, moved)),
            (&None, &None),
        );
        assert_eq!(
            objects[0].world.w_axis.x, 21.0,
            "child follows the previewed parent"
        );
        assert_eq!(
            *objects[0].faces,
            [] as [u32; 0],
            "face highlight only on the selected node"
        );
        assert_eq!(
            scene.node(group).unwrap().transform.translation.x,
            10.0,
            "scene untouched"
        );
    }
}
