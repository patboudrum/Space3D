//! Edges and vertices in the viewport: picking the one nearest to a click on the face that was
//! hit, and drawing them over the picture (egui lines and dots; the renderer is not involved).

use egui::{Painter, Pos2, Rect, Stroke};
use space3d_core::{
    Axis, Element, FaceId, HalfEdgeId, HalfEdgeMesh, NodeId, VertexId, edge_key, find_halfedge,
    mirrored_elements,
};

use super::{SelectMode, ViewportContext, ViewportView};
use crate::scene_objects::world_with_preview;
use crate::theme;

/// A click selects the edge of the hit face nearest to it when it is this close (screen points).
const EDGE_PICK_RADIUS: f32 = 12.0;

/// Same for vertices.
const VERTEX_PICK_RADIUS: f32 = 16.0;

/// Meshes with more half-edges than this only draw their selection, not every edge and vertex.
const MAX_DRAWN: usize = 20_000;

/// The mesh the selected node is drawn with: the live drag preview, else its base mesh.
pub(super) fn shown_mesh<'a>(ctx: &'a ViewportContext, node: NodeId) -> Option<&'a HalfEdgeMesh> {
    match ctx.mesh_preview {
        Some((previewed, mesh)) if *previewed == node => Some(mesh),
        _ => ctx.scene.node(node)?.base_mesh(),
    }
}

/// Distance from `p` to the segment `a`-`b`.
fn distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    };
    (p - (a + ab * t)).length()
}

/// The edge or vertex (by `mode`) of `face` of mesh node `node` that is nearest to the click at
/// `pos`, if one is close enough.
pub(super) fn pick_element(
    ctx: &ViewportContext,
    view: &ViewportView,
    rect: Rect,
    pos: Pos2,
    (node, face): (NodeId, FaceId),
    mode: SelectMode,
) -> Option<Element> {
    let mesh = ctx.scene.node(node)?.base_mesh()?;
    let world = world_with_preview(ctx.scene, node, ctx.preview)?;
    let screen = |v: VertexId| view.project(world.transform_point3(mesh.position(v)), rect);
    let halfedges = mesh.face_halfedges(face);
    match mode {
        SelectMode::Edge => halfedges
            .into_iter()
            .filter_map(|h| {
                let (a, b) = (mesh.origin(h), mesh.target(h));
                let d = distance_to_segment(pos, screen(a)?, screen(b)?);
                (d <= EDGE_PICK_RADIUS).then(|| {
                    (
                        d,
                        Element::Edge(edge_key(a.index() as u32, b.index() as u32)),
                    )
                })
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, e)| e),
        SelectMode::Vertex => halfedges
            .into_iter()
            .filter_map(|h| {
                let v = mesh.origin(h);
                let d = (screen(v)? - pos).length();
                (d <= VERTEX_PICK_RADIUS).then_some((d, Element::Vertex(v.index() as u32)))
            })
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, e)| e),
        _ => None,
    }
}

/// Draws the edges or vertices of the selected mesh (those facing the camera, faintly) and the
/// selected ones (always, in the accent colour).
pub(super) fn draw(
    painter: &Painter,
    view: &ViewportView,
    rect: Rect,
    ctx: &ViewportContext,
    (mode, symmetry): (SelectMode, Option<Axis>),
) {
    if !matches!(mode, SelectMode::Edge | SelectMode::Vertex) {
        return;
    }
    let Some(node) = ctx.selection else { return };
    let (Some(mesh), Some(world)) = (
        shown_mesh(ctx, node),
        world_with_preview(ctx.scene, node, ctx.preview),
    ) else {
        return;
    };
    let painter = painter.with_clip_rect(rect);
    let screen = |v: VertexId| view.project(world.transform_point3(mesh.position(v)), rect);
    let selected = ctx.elements.of(ctx.selection);
    let faint = theme::scene().text.gamma_multiply(0.45);
    let lit = theme::scene().warning;

    if mesh.halfedge_count() <= MAX_DRAWN {
        let facing = facing_faces(mesh, &world, view);
        if mode == SelectMode::Edge {
            for i in 0..mesh.halfedge_count() {
                let h = HalfEdgeId::from_index(i);
                let twin = mesh.twin(h);
                if twin.is_some_and(|t| t.index() < i) {
                    continue; // drawn with its twin
                }
                let front = facing[mesh.face_of(h).index()]
                    || twin.is_some_and(|t| facing[mesh.face_of(t).index()]);
                if let (true, Some(a), Some(b)) =
                    (front, screen(mesh.origin(h)), screen(mesh.target(h)))
                {
                    painter.line_segment([a, b], Stroke::new(1.0, faint));
                }
            }
        } else {
            for v in mesh.vertices() {
                if mesh.vertex_faces(v).iter().any(|f| facing[f.index()])
                    && let Some(p) = screen(v)
                {
                    painter.circle_filled(p, 2.5, faint);
                }
            }
        }
    }
    let Some(selected) = selected else { return };
    // The mirror images of the selection (modeling symmetry), fainter than the selection itself.
    if mesh.halfedge_count() <= MAX_DRAWN
        && let Ok(both) = mirrored_elements(ctx.scene, node, selected, symmetry)
    {
        let image = lit.gamma_multiply(0.55);
        for &key in both.edges.iter().filter(|k| !selected.edges.contains(k)) {
            if let Some(h) = find_halfedge(mesh, key)
                && let (Some(a), Some(b)) = (screen(mesh.origin(h)), screen(mesh.target(h)))
            {
                painter.line_segment([a, b], Stroke::new(2.0, image));
            }
        }
        for &v in both
            .vertices
            .iter()
            .filter(|v| !selected.vertices.contains(v))
        {
            if (v as usize) < mesh.vertex_count()
                && let Some(p) = screen(VertexId::from_index(v as usize))
            {
                painter.circle_filled(p, 3.5, image);
            }
        }
    }
    for &key in &selected.edges {
        if let Some(h) = find_halfedge(mesh, key)
            && let (Some(a), Some(b)) = (screen(mesh.origin(h)), screen(mesh.target(h)))
        {
            painter.line_segment([a, b], Stroke::new(3.0, lit));
        }
    }
    for &v in &selected.vertices {
        if (v as usize) < mesh.vertex_count()
            && let Some(p) = screen(VertexId::from_index(v as usize))
        {
            painter.circle_filled(p, 5.0, lit);
        }
    }
}

/// For each face of `mesh`, whether it faces the camera (the eye is in front of its plane).
fn facing_faces(mesh: &HalfEdgeMesh, world: &glam::DMat4, view: &ViewportView) -> Vec<bool> {
    let eye = world.inverse().transform_point3(view.eye);
    mesh.faces()
        .map(|f| {
            let corner = mesh.position(mesh.origin(mesh.face_halfedge(f)));
            mesh.face_normal(f).dot(eye - corner) > 0.0
        })
        .collect()
}
