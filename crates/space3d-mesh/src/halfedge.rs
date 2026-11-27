//! Half-edge mesh: storage, construction from polygons and topological queries.
//!
//! Elements live in index arenas (`u32` newtypes). Every face owns a closed loop of half-edges;
//! `twin` is `None` on boundary edges, so open meshes (a plane) are supported. A mesh built by
//! [`HalfEdgeMesh::from_polygons`] is always manifold: each edge has at most two faces, faces are
//! consistently oriented and the faces around each vertex form a single fan.
//!
//! The structure is deliberately *immutable after construction*: operators (extrude, bevel, ...)
//! read the mesh with [`HalfEdgeMesh::to_polygons`], edit the polygon soup and rebuild, which
//! re-validates the result (see ADR-0009).

use std::collections::HashMap;

use glam::DVec3;

use crate::error::MeshError;

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub(crate) u32);

        impl $name {
            /// Position of this element in its array.
            pub fn index(self) -> usize {
                self.0 as usize
            }

            /// Handle for the element at `index` (callers keep it in range: accessors panic
            /// on a handle that does not exist).
            pub fn from_index(index: usize) -> Self {
                Self(u32::try_from(index).expect("index fits in 32 bits"))
            }
        }
    };
}

id_type!(
    /// Handle of a vertex.
    VertexId
);
id_type!(
    /// Handle of a half-edge (one side of an edge, owned by one face).
    HalfEdgeId
);
id_type!(
    /// Handle of a face.
    FaceId
);

/// One directed side of an edge.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HalfEdge {
    pub origin: VertexId,
    pub next: HalfEdgeId,
    pub prev: HalfEdgeId,
    pub twin: Option<HalfEdgeId>,
    pub face: FaceId,
}

/// A manifold polygon mesh (faces of any size >= 3) in half-edge form. Positions are `f64`.
#[derive(Debug, Clone, PartialEq)]
pub struct HalfEdgeMesh {
    pub(crate) positions: Vec<DVec3>,
    /// One outgoing half-edge per vertex.
    pub(crate) vertex_halfedge: Vec<HalfEdgeId>,
    pub(crate) halfedges: Vec<HalfEdge>,
    /// First half-edge of each face loop.
    pub(crate) face_halfedge: Vec<HalfEdgeId>,
    /// Optional texture coordinate of each half-edge's corner (see `corner_uv.rs`).
    pub(crate) corner_uvs: Option<Vec<[f32; 2]>>,
    /// Optional shading normal of each half-edge's corner (see `corner_normal.rs`).
    pub(crate) corner_normals: Option<Vec<[f32; 3]>>,
}

fn id32(n: usize) -> Result<u32, MeshError> {
    u32::try_from(n).map_err(|_| MeshError::TooLarge)
}

impl HalfEdgeMesh {
    /// Builds a mesh from vertex positions and faces (vertex indices, counter-clockwise seen from
    /// the outside). Rejects anything non-manifold, see [`MeshError`].
    pub fn from_polygons<F: AsRef<[u32]>>(
        positions: &[DVec3],
        faces: &[F],
    ) -> Result<Self, MeshError> {
        let vertex_count = positions.len();
        id32(vertex_count)?;
        if let Some(i) = positions.iter().position(|p| !p.is_finite()) {
            return Err(MeshError::NonFinitePosition { vertex: i as u32 });
        }

        let mut halfedges: Vec<HalfEdge> = Vec::new();
        let mut face_halfedge = Vec::with_capacity(faces.len());
        let mut vertex_halfedge: Vec<Option<HalfEdgeId>> = vec![None; vertex_count];
        let mut edge_map: HashMap<(u32, u32), HalfEdgeId> = HashMap::new();

        for (fi, face) in faces.iter().enumerate() {
            let vs = face.as_ref();
            let len = vs.len();
            if len < 3 {
                return Err(MeshError::FaceTooSmall { face: fi, len });
            }
            for (k, &v) in vs.iter().enumerate() {
                if v as usize >= vertex_count {
                    return Err(MeshError::VertexOutOfRange {
                        face: fi,
                        vertex: v,
                        count: vertex_count,
                    });
                }
                if vs[..k].contains(&v) {
                    return Err(MeshError::RepeatedVertex {
                        face: fi,
                        vertex: v,
                    });
                }
            }
            let base = id32(halfedges.len())?;
            id32(halfedges.len() + len)?;
            let face_id = FaceId(id32(fi)?);
            face_halfedge.push(HalfEdgeId(base));
            for k in 0..len {
                let id = HalfEdgeId(base + k as u32);
                let (a, b) = (vs[k], vs[(k + 1) % len]);
                if edge_map.insert((a, b), id).is_some() {
                    return Err(MeshError::DuplicateEdge {
                        from: a,
                        to: b,
                        face: fi,
                    });
                }
                halfedges.push(HalfEdge {
                    origin: VertexId(a),
                    next: HalfEdgeId(base + ((k + 1) % len) as u32),
                    prev: HalfEdgeId(base + ((k + len - 1) % len) as u32),
                    twin: None,
                    face: face_id,
                });
                vertex_halfedge[a as usize].get_or_insert(id);
            }
        }

        for h in 0..halfedges.len() {
            let a = halfedges[h].origin.0;
            let b = halfedges[halfedges[h].next.index()].origin.0;
            halfedges[h].twin = edge_map.get(&(b, a)).copied();
        }

        let mut resolved = Vec::with_capacity(vertex_count);
        for (v, h) in vertex_halfedge.iter().enumerate() {
            resolved.push(h.ok_or(MeshError::UnusedVertex { vertex: v as u32 })?);
        }
        let mesh = Self {
            positions: positions.to_vec(),
            vertex_halfedge: resolved,
            halfedges,
            face_halfedge,
            corner_uvs: None,
            corner_normals: None,
        };

        let mut outgoing = vec![0usize; vertex_count];
        for h in &mesh.halfedges {
            outgoing[h.origin.index()] += 1;
        }
        for (v, &count) in outgoing.iter().enumerate() {
            if mesh.vertex_halfedges(VertexId(v as u32)).len() != count {
                return Err(MeshError::PinchedVertex { vertex: v as u32 });
            }
        }
        Ok(mesh)
    }

    /// Vertex positions and faces as vertex-index lists: the input of [`Self::from_polygons`].
    pub fn to_polygons(&self) -> (Vec<DVec3>, Vec<Vec<u32>>) {
        let faces = self
            .faces()
            .map(|f| self.face_vertices(f).into_iter().map(|v| v.0).collect())
            .collect();
        (self.positions.clone(), faces)
    }

    /// Number of vertices.
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    /// Number of faces.
    pub fn face_count(&self) -> usize {
        self.face_halfedge.len()
    }

    /// Number of half-edges (each interior edge has two, each boundary edge one).
    pub fn halfedge_count(&self) -> usize {
        self.halfedges.len()
    }

    /// Number of boundary edges (edges with a single face).
    pub fn boundary_edge_count(&self) -> usize {
        self.halfedges.iter().filter(|h| h.twin.is_none()).count()
    }

    /// Number of undirected edges.
    pub fn edge_count(&self) -> usize {
        let boundary = self.boundary_edge_count();
        boundary + (self.halfedges.len() - boundary) / 2
    }

    /// `true` when no edge is on the boundary (the mesh encloses a volume).
    pub fn is_closed(&self) -> bool {
        self.boundary_edge_count() == 0
    }

    /// All vertex handles in index order.
    pub fn vertices(&self) -> impl Iterator<Item = VertexId> + use<> {
        (0..self.positions.len() as u32).map(VertexId)
    }

    /// All face handles in index order.
    pub fn faces(&self) -> impl Iterator<Item = FaceId> + use<> {
        (0..self.face_halfedge.len() as u32).map(FaceId)
    }

    /// Position of a vertex.
    pub fn position(&self, v: VertexId) -> DVec3 {
        self.positions[v.index()]
    }

    /// All vertex positions, indexed by [`VertexId::index`].
    pub fn positions(&self) -> &[DVec3] {
        &self.positions
    }

    /// Start vertex of a half-edge.
    pub fn origin(&self, h: HalfEdgeId) -> VertexId {
        self.halfedges[h.index()].origin
    }

    /// End vertex of a half-edge.
    pub fn target(&self, h: HalfEdgeId) -> VertexId {
        self.origin(self.next(h))
    }

    /// Next half-edge in the same face (counter-clockwise).
    pub fn next(&self, h: HalfEdgeId) -> HalfEdgeId {
        self.halfedges[h.index()].next
    }

    /// Previous half-edge in the same face.
    pub fn prev(&self, h: HalfEdgeId) -> HalfEdgeId {
        self.halfedges[h.index()].prev
    }

    /// Opposite half-edge, `None` on a boundary edge.
    pub fn twin(&self, h: HalfEdgeId) -> Option<HalfEdgeId> {
        self.halfedges[h.index()].twin
    }

    /// Face owning a half-edge.
    pub fn face_of(&self, h: HalfEdgeId) -> FaceId {
        self.halfedges[h.index()].face
    }

    /// First half-edge of a face loop.
    pub fn face_halfedge(&self, f: FaceId) -> HalfEdgeId {
        self.face_halfedge[f.index()]
    }

    /// Half-edges of a face, in order.
    pub fn face_halfedges(&self, f: FaceId) -> Vec<HalfEdgeId> {
        let start = self.face_halfedge(f);
        let mut out = vec![start];
        let mut cur = self.next(start);
        while cur != start {
            out.push(cur);
            cur = self.next(cur);
        }
        out
    }

    /// Vertices of a face, in counter-clockwise order.
    pub fn face_vertices(&self, f: FaceId) -> Vec<VertexId> {
        self.face_halfedges(f)
            .into_iter()
            .map(|h| self.origin(h))
            .collect()
    }

    /// Next outgoing half-edge around the origin vertex (rotating across `prev(h)`'s edge).
    fn next_around(&self, h: HalfEdgeId) -> Option<HalfEdgeId> {
        self.twin(self.prev(h))
    }

    /// Previous outgoing half-edge around the origin vertex.
    fn prev_around(&self, h: HalfEdgeId) -> Option<HalfEdgeId> {
        self.twin(h).map(|t| self.next(t))
    }

    /// Outgoing half-edges of a vertex, one per incident face, in rotation order. For a boundary
    /// vertex the fan starts at the half-edge that has no neighbour before it.
    pub fn vertex_halfedges(&self, v: VertexId) -> Vec<HalfEdgeId> {
        let seed = self.vertex_halfedge[v.index()];
        let mut start = seed;
        while let Some(p) = self.prev_around(start) {
            if p == seed {
                break;
            }
            start = p;
        }
        let mut out = vec![start];
        let mut cur = start;
        while let Some(n) = self.next_around(cur) {
            if n == start {
                break;
            }
            out.push(n);
            cur = n;
        }
        out
    }

    /// Faces around a vertex, in rotation order.
    pub fn vertex_faces(&self, v: VertexId) -> Vec<FaceId> {
        self.vertex_halfedges(v)
            .into_iter()
            .map(|h| self.face_of(h))
            .collect()
    }

    /// Number of edges meeting at a vertex.
    pub fn valence(&self, v: VertexId) -> usize {
        let fan = self.vertex_halfedges(v);
        let open = self.prev_around(fan[0]).is_none();
        fan.len() + usize::from(open)
    }
}
