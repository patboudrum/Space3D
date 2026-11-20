//! Live links of mirror planes (ADR-0132): a mirror whose plane follows another object. The same
//! pass also keeps booleans up to date with their tool (ADR-0143).
//!
//! A linked mirror stores its last known plane (`normal`, `offset`) like any other, so a file or
//! an evaluation never needs the link to be resolvable. [`Scene::resolve_links`] brings those
//! values up to date with the scene and re-evaluates the nodes whose plane moved; the history calls
//! it after every edit, undo and redo, and loading a project does too. The stored plane is thus a
//! cache of the link, not an edit: it is rewritten without an undo step of its own (undoing the
//! edit that moved the followed object moves it back as well).

use glam::{DMat4, DVec3};
use space3d_mesh::{MirrorParams, Modifier, ModifierKind, PlaneLink};

use crate::scene::{NodeId, Scene};

impl Scene {
    /// The object `link` follows, if it exists in the scene.
    pub fn linked_object(&self, link: PlaneLink) -> Option<NodeId> {
        let object = NodeId::from_raw(link.object);
        self.node(object).map(|_| object)
    }

    /// The plane `link` describes for the mirrored node `node`, in its local space: `(unit
    /// normal, offset)`. `None` when the followed object does not exist (any more), is the node
    /// itself, or the transforms give no plane (see [`Scene::plane_in_local_space`]).
    pub fn linked_plane(&self, node: NodeId, link: PlaneLink) -> Option<(DVec3, f64)> {
        let object = self.linked_object(link).filter(|&o| o != node)?;
        self.plane_in_local_space(node, object, link.axis)
    }

    /// `stack` with the plane of every linked mirror replaced by the plane of its object as the
    /// scene is now. A link that cannot be resolved keeps the plane stored in the modifier.
    pub fn resolved_modifiers(&self, node: NodeId, stack: &[Modifier]) -> Vec<Modifier> {
        self.resolved_modifiers_with(node, stack, &|id| self.world_matrix(id))
    }

    /// [`Scene::resolved_modifiers`] with the world matrices given by `world` instead of the
    /// scene's own: what the viewport uses while a gizmo drags a transform that is not recorded
    /// yet (ADR-0137).
    pub fn resolved_modifiers_with(
        &self,
        node: NodeId,
        stack: &[Modifier],
        world: &dyn Fn(NodeId) -> Option<DMat4>,
    ) -> Vec<Modifier> {
        stack
            .iter()
            .map(|m| match m.kind {
                ModifierKind::Mirror(MirrorParams {
                    link: Some(link), ..
                }) => {
                    let mut resolved = *m;
                    let plane = self
                        .linked_object(link)
                        .filter(|&o| o != node)
                        .and_then(|o| Self::plane_between(world(node)?, world(o)?, link.axis));
                    if let (ModifierKind::Mirror(p), Some((normal, offset))) =
                        (&mut resolved.kind, plane)
                    {
                        p.normal = Some(normal);
                        p.offset = offset;
                    }
                    resolved
                }
                _ => *m,
            })
            .collect()
    }

    /// Brings the stored plane of every linked mirror up to date and re-evaluates the nodes whose
    /// plane changed. Nothing is touched (the cached meshes keep their identity) when no linked
    /// object moved.
    pub fn resolve_links(&mut self) {
        let stale: Vec<(NodeId, Vec<Modifier>)> = self
            .walk()
            .into_iter()
            .filter_map(|(id, _)| {
                let node = self.node(id)?;
                let linked = node.modifiers.iter().any(|m| {
                    matches!(
                        m.kind,
                        ModifierKind::Mirror(MirrorParams { link: Some(_), .. })
                    )
                });
                if !linked {
                    return None;
                }
                let resolved = self.resolved_modifiers(id, &node.modifiers);
                (resolved != node.modifiers).then_some((id, resolved))
            })
            .collect();
        for (id, resolved) in stale {
            if let Ok(node) = self.node_mut(id) {
                node.modifiers = resolved;
            }
            self.reevaluate(id);
        }
        self.resolve_booleans();
    }
}
