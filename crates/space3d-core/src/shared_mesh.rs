//! A mesh shared between the scene, the undo history and the renderer.

use std::ops::Deref;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use space3d_mesh::HalfEdgeMesh;

/// First identifier given to an edited mesh; lower values are the built-in primitives.
const FIRST_EDITED_ID: u64 = 1_000;

static NEXT_ID: AtomicU64 = AtomicU64::new(FIRST_EDITED_ID);

/// An immutable mesh with a process-unique identity (cheap to clone and to compare).
///
/// The identity is what the renderer keys its GPU buffers on: a new edit produces a new id, and
/// undoing restores the previous mesh *with its previous id*, so buffers are found again. Ids are
/// never saved in project files.
#[derive(Debug, Clone)]
pub struct SharedMesh {
    id: u64,
    mesh: Arc<HalfEdgeMesh>,
}

impl SharedMesh {
    /// Wraps a freshly built mesh under a new identity.
    pub fn new(mesh: HalfEdgeMesh) -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            mesh: Arc::new(mesh),
        }
    }

    /// Wraps a mesh that is already shared (several imported nodes using one glTF mesh) under a
    /// new identity: every holder of the same `Arc` should be given the same [`SharedMesh`].
    pub fn from_arc(mesh: Arc<HalfEdgeMesh>) -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            mesh,
        }
    }

    /// A built-in primitive: its id (`< 1000`) is fixed by its position in the primitive list.
    pub(crate) fn builtin(id: u64, mesh: HalfEdgeMesh) -> Self {
        debug_assert!(id < FIRST_EDITED_ID);
        Self {
            id,
            mesh: Arc::new(mesh),
        }
    }

    /// Identity of this mesh (see the type documentation).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The mesh itself.
    pub fn mesh(&self) -> &HalfEdgeMesh {
        &self.mesh
    }
}

impl Deref for SharedMesh {
    type Target = HalfEdgeMesh;

    fn deref(&self) -> &HalfEdgeMesh {
        &self.mesh
    }
}

impl PartialEq for SharedMesh {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for SharedMesh {}
