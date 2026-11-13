//! Surface kinds: what a generator says about the look of each face it builds.
//!
//! A generator only *labels* faces ([`Surface`]); the editor maps labels to materials. That keeps
//! this crate free of any scene or material code while letting "Add ship" come out with glowing
//! windows and coloured navigation lights.

use space3d_mesh::HalfEdgeMesh;

/// The role of a face in a generated model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Surface {
    /// The main skin (the object's own material).
    Hull,
    /// Raised panels, rings, masts: a darker, rougher accent on the skin.
    Trim,
    /// Lit windows and ports (warm emission).
    Window,
    /// Navigation light on the port (left) side: red.
    Port,
    /// Navigation light on the starboard (right) side: green.
    Starboard,
    /// Engine exhaust glow (blue-white emission).
    Glow,
    /// Beacon (white emission), e.g. an antenna tip.
    Beacon,
}

impl Surface {
    /// Every kind, in a stable order.
    pub const ALL: [Surface; 7] = [
        Surface::Hull,
        Surface::Trim,
        Surface::Window,
        Surface::Port,
        Surface::Starboard,
        Surface::Glow,
        Surface::Beacon,
    ];

    /// The kind whose [`Surface::id`] is `id`.
    pub fn from_id(id: &str) -> Option<Surface> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Stable lowercase id (`snake_case`), the stem of the UI names of the matching materials.
    pub fn id(self) -> &'static str {
        match self {
            Surface::Hull => "hull",
            Surface::Trim => "trim",
            Surface::Window => "window",
            Surface::Port => "port",
            Surface::Starboard => "starboard",
            Surface::Glow => "glow",
            Surface::Beacon => "beacon",
        }
    }
}

/// A generated mesh and the [`Surface`] of each of its faces (same order as the mesh's faces).
#[derive(Debug, Clone)]
pub struct Generated {
    /// The geometry.
    pub mesh: HalfEdgeMesh,
    /// `surfaces[f]` is the role of face `f`.
    pub surfaces: Vec<Surface>,
}

impl From<HalfEdgeMesh> for Generated {
    /// A mesh that is all [`Surface::Hull`].
    fn from(mesh: HalfEdgeMesh) -> Self {
        let surfaces = vec![Surface::Hull; mesh.face_count()];
        Self { mesh, surfaces }
    }
}
