//! The mirror planes of the selected object, drawn in the viewport (ADR-0139): a translucent quad
//! with an outline at the plane's real position, so that an axis, an offset, a free normal or a
//! linked object can be seen instead of guessed. Pure egui over the picture; the renderer is not
//! involved, and nothing here is stored.

use egui::{Painter, Pos2, Rect, Shape, Stroke};
use glam::DVec3;
use space3d_core::{MirrorParams, Modifier, ModifierKind};

use super::{ViewportContext, ViewportView};
use crate::scene_objects::world_with_preview;
use crate::theme;

/// The quad is this much larger than the half-diagonal of the mesh's box.
const MARGIN: f64 = 1.15;

/// The unit normal and offset of the plane of `mirror`, `None` for a degenerate normal.
fn plane_of(mirror: &MirrorParams) -> Option<(DVec3, f64)> {
    let normal = match mirror.normal {
        Some(n) => n.try_normalize()?,
        None => mirror.axis.unit(),
    };
    (normal.is_finite() && mirror.offset.is_finite()).then_some((normal, mirror.offset))
}

/// The corners of the quad that shows the plane `(normal, offset)` around the box `(lo, hi)`, in
/// the mesh's local space, in drawing order. It is centred on the point of the plane nearest to the
/// middle of the box and is big enough to cover the box seen from the side.
fn local_quad((normal, offset): (DVec3, f64), (lo, hi): (DVec3, DVec3)) -> [DVec3; 4] {
    let middle = (lo + hi) * 0.5;
    let centre = middle - normal * (normal.dot(middle) - offset);
    let half = ((hi - lo).length() * 0.5).max(1e-3) * MARGIN;
    let u = normal.any_orthonormal_vector() * half;
    let v = normal.cross(u);
    [
        centre - u - v,
        centre + u - v,
        centre + u + v,
        centre - u + v,
    ]
}

/// The quads, in the world, of the enabled mirrors of `stack` (planes already resolved), for a
/// node drawn with `world` around `bounds`.
fn world_quads(stack: &[Modifier], world: glam::DMat4, bounds: (DVec3, DVec3)) -> Vec<[DVec3; 4]> {
    stack
        .iter()
        .filter(|m| m.enabled)
        .filter_map(|m| match &m.kind {
            ModifierKind::Mirror(mirror) => plane_of(mirror),
            _ => None,
        })
        .map(|plane| local_quad(plane, bounds).map(|p| world.transform_point3(p)))
        .collect()
}

/// The quads of the selected node's mirrors as the viewport shows it now: the stack being edited
/// if a parameter is dragged, the planes of linked mirrors as a gizmo drag leaves them, the mesh
/// being dragged for the size.
pub(super) fn quads(ctx: &ViewportContext) -> Vec<[DVec3; 4]> {
    let Some(id) = ctx.selection else {
        return Vec::new();
    };
    let Some(node) = ctx.scene.node(id) else {
        return Vec::new();
    };
    let Some(bounds) = super::elements::shown_mesh(ctx, id).and_then(|m| m.bounds()) else {
        return Vec::new();
    };
    let Some(world) = world_with_preview(ctx.scene, id, ctx.preview) else {
        return Vec::new();
    };
    let stack: &[Modifier] = match ctx.modifier_preview {
        Some((previewed, live)) if *previewed == id => live,
        _ => &node.modifiers,
    };
    if !stack
        .iter()
        .any(|m| m.enabled && matches!(m.kind, ModifierKind::Mirror(_)))
    {
        return Vec::new();
    }
    let resolved = ctx.scene.resolved_modifiers_with(id, stack, &|n| {
        world_with_preview(ctx.scene, n, ctx.preview)
    });
    world_quads(&resolved, world, bounds)
}

/// Draws the mirror planes of the selected node.
pub(super) fn draw(painter: &Painter, view: &ViewportView, rect: Rect, ctx: &ViewportContext) {
    let painter = painter.with_clip_rect(rect);
    for quad in quads(ctx) {
        let points: Vec<Pos2> = quad.iter().filter_map(|&p| view.project(p, rect)).collect();
        // A corner behind the camera: the quad has no screen shape, skip it.
        if points.len() == 4 {
            painter.add(Shape::convex_polygon(
                points,
                theme::scene().accent.gamma_multiply(0.14),
                Stroke::new(1.2, theme::scene().accent.gamma_multiply(0.7)),
            ));
        }
    }
}
