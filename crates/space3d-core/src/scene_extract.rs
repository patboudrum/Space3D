//! A copy of the scene reduced to one object and what hangs under it (the "selection only"
//! export).

use glam::{DMat4, DVec3};

use super::{Node, NodeId, NodeKind, Scene, Transform};

/// How far a baked transform may be from the world matrix it stands for (relative to the
/// matrix's size) before it is considered to have lost a shear.
const BAKE_TOLERANCE: f64 = 1e-9;

impl Scene {
    /// A copy of the scene that holds only `root` and its descendants, with the same materials
    /// and the objects where they are in world space. `root` becomes the single root of the copy,
    /// carrying its world transform; if that transform cannot be written as translation, rotation
    /// and scale (a rotated parent scaled unevenly shears), its ancestors stay as empty groups so
    /// that nothing moves. `None` if `root` is not in the scene.
    pub fn extract_subtree(&self, root: NodeId) -> Option<Scene> {
        let world = self.world_matrix(root)?;
        let mut keep: Vec<NodeId> = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            keep.push(id);
            stack.extend(self.children(Some(id)).iter().rev());
        }
        let mut out = self.clone();
        out.nodes = keep
            .into_iter()
            .filter_map(|id| Some((id, self.nodes.get(&id)?.clone())))
            .collect();
        match bake(world) {
            Some(transform) => {
                let top = out.nodes.get_mut(&root)?;
                top.parent = None;
                top.transform = transform;
                out.roots = vec![root];
            }
            None => {
                let top_parent = self.nodes.get(&root)?.parent;
                // Ancestors from the top down, each reduced to a bare group.
                let mut chain = Vec::new();
                let mut current = top_parent;
                while let Some(id) = current {
                    let node = self.nodes.get(&id)?;
                    chain.push(node);
                    current = node.parent;
                }
                chain.reverse();
                for (i, original) in chain.iter().enumerate() {
                    let mut group = Node::new(original.id, original.name.clone(), NodeKind::Group);
                    group.transform = original.transform;
                    group.parent = (i > 0).then(|| chain[i - 1].id);
                    group.children = vec![chain.get(i + 1).map_or(root, |next| next.id)];
                    out.nodes.insert(group.id, group);
                }
                out.roots = vec![chain.first().map_or(root, |top| top.id)];
            }
        }
        Some(out)
    }
}

impl Scene {
    /// A copy of the scene whose top-level nodes have `change` applied to their local transform
    /// (what lies below follows through the hierarchy). Used to write a scene in another unit or
    /// orientation without touching it.
    pub fn with_root_transforms(&self, change: impl Fn(&Transform) -> Transform) -> Scene {
        let mut out = self.clone();
        for id in self.roots.clone() {
            if let Some(node) = out.nodes.get_mut(&id) {
                node.transform = change(&node.transform);
            }
        }
        out
    }
}

/// `world` as a transform, or `None` if it does not decompose exactly.
fn bake(world: DMat4) -> Option<Transform> {
    let (scale, rotation, translation) = world.to_scale_rotation_translation();
    let transform = Transform {
        translation,
        rotation: rotation.normalize(),
        scale,
    };
    let back = transform.matrix();
    let size = world
        .to_cols_array()
        .iter()
        .fold(1.0_f64, |m, v| m.max(v.abs()));
    let exact = world
        .to_cols_array()
        .iter()
        .zip(back.to_cols_array())
        .all(|(a, b)| (a - b).abs() <= BAKE_TOLERANCE * size);
    (exact && [translation, scale].iter().all(|v: &DVec3| v.is_finite())).then_some(transform)
}
