//! The primitive shapes a scene node can be made of.
//!
//! A node stores only *which* primitive it is; the mesh is rebuilt from fixed default parameters
//! (shared and cached), so saved projects stay tiny and meshes stay deterministic. Editable
//! parameters arrive with the operators of the next phases.

use std::sync::OnceLock;

use space3d_mesh::{HalfEdgeMesh, primitives};

/// Built-in primitive shapes, all centred on their local origin and Y-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum PrimitiveKind {
    /// 4 x 4 grid in the XZ plane.
    Plane,
    /// Cube of edge 2.
    Cube,
    /// Cylinder of radius 1 and height 2.
    Cylinder,
    /// Cone of radius 1 and height 2.
    Cone,
    /// Sphere of radius 1.
    Sphere,
    /// Torus of radii 1 and 0.35.
    Torus,
}

impl PrimitiveKind {
    /// Every primitive, in the order menus list them.
    pub const ALL: [PrimitiveKind; 6] = [
        PrimitiveKind::Plane,
        PrimitiveKind::Cube,
        PrimitiveKind::Cylinder,
        PrimitiveKind::Cone,
        PrimitiveKind::Sphere,
        PrimitiveKind::Torus,
    ];

    /// Stable lowercase identifier (project files, i18n keys).
    pub fn id(self) -> &'static str {
        match self {
            Self::Plane => "plane",
            Self::Cube => "cube",
            Self::Cylinder => "cylinder",
            Self::Cone => "cone",
            Self::Sphere => "sphere",
            Self::Torus => "torus",
        }
    }

    /// Reverse of [`PrimitiveKind::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    fn build(self) -> HalfEdgeMesh {
        let mesh = match self {
            Self::Plane => primitives::plane(4.0, 4.0, 4, 4),
            Self::Cube => primitives::cube(2.0),
            Self::Cylinder => primitives::cylinder(1.0, 2.0, 32),
            Self::Cone => primitives::cone(1.0, 2.0, 32),
            Self::Sphere => primitives::uv_sphere(1.0, 32, 16),
            Self::Torus => primitives::torus(1.0, 0.35, 32, 16),
        };
        mesh.expect("default primitive parameters are valid")
    }

    /// The shared mesh of this primitive (built once).
    pub fn mesh(self) -> &'static HalfEdgeMesh {
        static MESHES: [OnceLock<HalfEdgeMesh>; PrimitiveKind::ALL.len()] =
            [const { OnceLock::new() }; PrimitiveKind::ALL.len()];
        let slot = Self::ALL.iter().position(|&k| k == self).unwrap_or(0);
        MESHES[slot].get_or_init(|| self.build())
    }

    /// Height of the lowest point in local space: a new object is lifted by `-min_y` to rest on
    /// the ground plane.
    pub fn min_y(self) -> f64 {
        self.mesh().bounds().map_or(0.0, |(lo, _)| lo.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_are_unique() {
        for kind in PrimitiveKind::ALL {
            assert_eq!(PrimitiveKind::from_id(kind.id()), Some(kind));
        }
        assert_eq!(PrimitiveKind::from_id("teapot"), None);
        let mut ids: Vec<_> = PrimitiveKind::ALL.iter().map(|k| k.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), PrimitiveKind::ALL.len());
    }

    #[test]
    fn every_primitive_builds_a_valid_mesh() {
        for kind in PrimitiveKind::ALL {
            kind.mesh().validate().unwrap();
            assert!(kind.mesh().face_count() > 0, "{kind:?}");
        }
        assert!((PrimitiveKind::Cube.min_y() + 1.0).abs() < 1e-12);
        assert_eq!(PrimitiveKind::Plane.min_y(), 0.0);
    }
}
