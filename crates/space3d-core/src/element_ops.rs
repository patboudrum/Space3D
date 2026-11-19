//! Edge and vertex selection of a mesh node, and the operators that work on it.
//!
//! An edge is named by the indices of its two vertices (smaller first), so the name does not
//! depend on which of its half-edges is looked at and survives edits that keep the topology (a
//! gizmo move). Operators that change the topology invalidate the selection; the editor clears it.

use std::collections::BTreeSet;

use glam::{DMat4, DVec3};
use space3d_mesh::{
    BevelShape, HalfEdgeId, HalfEdgeMesh, VertexId, bevel_edges_shaped, bevel_vertices,
};

use crate::scene::{NodeId, Scene, SceneError};
use crate::shared_mesh::SharedMesh;

/// An edge as the two indices of its vertices, smaller first (see [`edge_key`]).
pub type EdgeKey = (u32, u32);

/// The [`EdgeKey`] of the edge between vertices `a` and `b`, in whichever order.
pub fn edge_key(a: u32, b: u32) -> EdgeKey {
    (a.min(b), a.max(b))
}

/// One selectable edge or vertex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Element {
    /// An edge.
    Edge(EdgeKey),
    /// A vertex.
    Vertex(u32),
}

/// The selected edges or vertices of one mesh node. Only one kind is kept at a time (the editor
/// has one mode per kind), so selecting the other kind drops the first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ElementSelection {
    /// The node the indices belong to.
    pub node: Option<NodeId>,
    /// Selected edges, in selection order.
    pub edges: Vec<EdgeKey>,
    /// Selected vertices, in selection order.
    pub vertices: Vec<u32>,
}

impl ElementSelection {
    /// Nothing selected.
    pub fn is_empty(&self) -> bool {
        self.edges.is_empty() && self.vertices.is_empty()
    }

    /// Number of selected elements.
    pub fn len(&self) -> usize {
        self.edges.len() + self.vertices.len()
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The selection when it belongs to `node` and is not empty.
    pub fn of(&self, node: Option<NodeId>) -> Option<&Self> {
        (node.is_some() && self.node == node && !self.is_empty()).then_some(self)
    }

    /// Selects only `element` of `node`.
    pub fn set(&mut self, node: NodeId, element: Element) {
        self.clear();
        self.toggle(node, element);
    }

    /// Adds `element` to the selection, or removes it if it is already there. On another node,
    /// or of the other kind, it starts a new selection.
    pub fn toggle(&mut self, node: NodeId, element: Element) {
        let other_kind = match element {
            Element::Edge(_) => !self.vertices.is_empty(),
            Element::Vertex(_) => !self.edges.is_empty(),
        };
        if self.node != Some(node) || other_kind {
            self.clear();
        }
        self.node = Some(node);
        match element {
            Element::Edge(e) => toggle_in(&mut self.edges, e),
            Element::Vertex(v) => toggle_in(&mut self.vertices, v),
        }
        if self.is_empty() {
            self.node = None;
        }
    }

    /// Drops the elements that do not exist in `mesh` (after an undo, a generator change...).
    pub fn retain_existing(&mut self, mesh: &HalfEdgeMesh) {
        self.vertices
            .retain(|&v| (v as usize) < mesh.vertex_count());
        self.edges.retain(|&e| find_halfedge(mesh, e).is_some());
        if self.is_empty() {
            self.node = None;
        }
    }
}

fn toggle_in<T: PartialEq>(list: &mut Vec<T>, item: T) {
    match list.iter().position(|x| *x == item) {
        Some(at) => {
            list.remove(at);
        }
        None => list.push(item),
    }
}

/// A half-edge of the edge named `key`, if the mesh has that edge.
pub fn find_halfedge(mesh: &HalfEdgeMesh, key: EdgeKey) -> Option<HalfEdgeId> {
    let (a, b) = key;
    if a == b || a.max(b) as usize >= mesh.vertex_count() {
        return None;
    }
    let from = |from: u32, to: u32| {
        mesh.vertex_halfedges(VertexId::from_index(from as usize))
            .into_iter()
            .find(|&h| mesh.target(h).index() == to as usize)
    };
    from(a, b).or_else(|| from(b, a))
}

/// The [`EdgeKey`] of half-edge `h`.
pub fn halfedge_key(mesh: &HalfEdgeMesh, h: HalfEdgeId) -> EdgeKey {
    edge_key(mesh.origin(h).index() as u32, mesh.target(h).index() as u32)
}

/// The base mesh of `node` and the vertices the selection moves (each once, in index order: the
/// selected vertices and the ends of the selected edges), checked.
pub(crate) fn moved_vertices<'a>(
    scene: &'a Scene,
    node: NodeId,
    sel: &ElementSelection,
) -> Result<(&'a HalfEdgeMesh, Vec<VertexId>), SceneError> {
    let mesh = base_mesh(scene, node)?;
    if sel.is_empty() {
        return Err(SceneError::MeshEdit("nothing is selected".into()));
    }
    let mut set = BTreeSet::new();
    for &v in &sel.vertices {
        if v as usize >= mesh.vertex_count() {
            return Err(SceneError::MeshEdit(
                "a selected vertex does not exist".into(),
            ));
        }
        set.insert(v);
    }
    for &key in &sel.edges {
        if find_halfedge(mesh, key).is_none() {
            return Err(SceneError::MeshEdit(
                "a selected edge does not exist".into(),
            ));
        }
        set.insert(key.0);
        set.insert(key.1);
    }
    let ids = set
        .into_iter()
        .map(|v| VertexId::from_index(v as usize))
        .collect();
    Ok((mesh, ids))
}

fn base_mesh(scene: &Scene, node: NodeId) -> Result<&HalfEdgeMesh, SceneError> {
    scene
        .node(node)
        .ok_or(SceneError::NotFound(node))?
        .base_mesh()
        .ok_or(SceneError::NotAMesh(node))
}

/// The mesh of `node` with the selected vertices (and the ends of the selected edges) moved by
/// `delta`, a transform in the node's local space. The scene is not modified.
pub fn transform_elements(
    scene: &Scene,
    node: NodeId,
    sel: &ElementSelection,
    delta: DMat4,
) -> Result<SharedMesh, SceneError> {
    let (mesh, vertices) = moved_vertices(scene, node, sel)?;
    let moved = mesh
        .with_moved_vertices(&vertices, |p| delta.transform_point3(p))
        .map_err(|e| SceneError::MeshEdit(e.to_string()))?;
    Ok(SharedMesh::new(moved))
}

/// Average of the vertices the selection moves (each counted once): the pivot of the gizmo.
/// `None` when the node has no base mesh, nothing is selected or an element does not exist.
pub fn elements_centroid(scene: &Scene, node: NodeId, sel: &ElementSelection) -> Option<DVec3> {
    let (mesh, vertices) = moved_vertices(scene, node, sel).ok()?;
    Some(vertices.iter().map(|&v| mesh.position(v)).sum::<DVec3>() / vertices.len() as f64)
}

/// The mesh of `node` with the selected edges bevelled by `width` (measured inside the
/// neighbouring faces), cut in `shape.segments` strips along `shape.profile`. The scene is not
/// modified. Boundary edges themselves and some corner configurations are refused by the
/// operator; edges that merely reach a boundary vertex are fine.
pub fn bevel_selected_edges(
    scene: &Scene,
    node: NodeId,
    edges: &[EdgeKey],
    width: f64,
    shape: BevelShape,
) -> Result<SharedMesh, SceneError> {
    let mesh = base_mesh(scene, node)?;
    if edges.is_empty() {
        return Err(SceneError::MeshEdit("no edge is selected".into()));
    }
    let halfedges = edges
        .iter()
        .map(|&e| find_halfedge(mesh, e))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| SceneError::MeshEdit("a selected edge does not exist".into()))?;
    let result = bevel_edges_shaped(mesh, &halfedges, width, shape)
        .map_err(|e| SceneError::MeshEdit(e.to_string()))?;
    Ok(SharedMesh::new(result.mesh))
}

/// The mesh of `node` with the selected vertices bevelled: each is replaced by a face whose
/// corners lie `width` away along the edges, cut in `shape.segments` segments along
/// `shape.profile`. The scene is not modified.
pub fn bevel_selected_vertices(
    scene: &Scene,
    node: NodeId,
    vertices: &[u32],
    width: f64,
    shape: BevelShape,
) -> Result<SharedMesh, SceneError> {
    let mesh = base_mesh(scene, node)?;
    if vertices.is_empty() {
        return Err(SceneError::MeshEdit("no vertex is selected".into()));
    }
    if vertices.iter().any(|&v| v as usize >= mesh.vertex_count()) {
        return Err(SceneError::MeshEdit(
            "a selected vertex does not exist".into(),
        ));
    }
    let ids: Vec<VertexId> = vertices
        .iter()
        .map(|&v| VertexId::from_index(v as usize))
        .collect();
    let result = bevel_vertices(mesh, &ids, width, shape)
        .map_err(|e| SceneError::MeshEdit(e.to_string()))?;
    Ok(SharedMesh::new(result.mesh))
}
