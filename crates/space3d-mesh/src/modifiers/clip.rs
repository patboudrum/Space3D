//! Clipping of a polygon soup by a plane: the first step of a mirror that "clips".
//!
//! Everything on the dropped side of the plane is cut away, so that the mirrored copy replaces it
//! instead of overlapping it. Polygons that straddle the plane are trimmed at it. No cap is added:
//! the cut vertices lie on the plane, where the mirror welds them to their reflection and so
//! closes the solid by itself.

use std::collections::HashMap;

use glam::DVec3;

/// Which side of the mirror plane survives the clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipSide {
    /// Nothing is cut: the mesh is mirrored as it is.
    #[default]
    Off,
    /// The side the plane normal (or axis) points to is kept.
    Positive,
    /// The opposite side is kept.
    Negative,
}

impl ClipSide {
    /// Every choice, in menu order.
    pub const ALL: [ClipSide; 3] = [ClipSide::Off, ClipSide::Positive, ClipSide::Negative];

    /// Stable lowercase name (project files).
    pub fn id(self) -> &'static str {
        match self {
            ClipSide::Off => "off",
            ClipSide::Positive => "positive",
            ClipSide::Negative => "negative",
        }
    }

    /// Reverse of [`ClipSide::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    /// `+1` / `-1`: the sign of the signed distance on the kept side (`0` when nothing is cut).
    fn sign(self) -> f64 {
        match self {
            ClipSide::Off => 0.0,
            ClipSide::Positive => 1.0,
            ClipSide::Negative => -1.0,
        }
    }
}

/// Where a vertex lies relative to the kept half-space.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Kept,
    OnPlane,
    Dropped,
}

/// The polygons of a mesh once clipped.
pub(super) struct Clipped {
    /// Vertex positions (only the ones some polygon uses).
    pub positions: Vec<DVec3>,
    /// The polygons, as indices into `positions`.
    pub faces: Vec<Vec<u32>>,
    /// For each polygon, the index of the input polygon it was cut from.
    pub origin: Vec<u32>,
}

/// Cuts `faces` by the plane `distance(p) = 0`, keeping `side`. `tolerance` is how far from the
/// plane a vertex still counts as lying on it (such vertices are kept untouched, never split).
///
/// A polygon with a kept vertex is trimmed; one lying wholly in the plane is kept; the others
/// (dropped, or touching the plane only along its dropped side) disappear. The cut vertex of an
/// edge is computed from the edge in a canonical direction, so the two polygons that share the edge
/// agree on it bit for bit and stay joined.
pub(super) fn clip(
    positions: &[DVec3],
    faces: &[Vec<u32>],
    distance: impl Fn(&DVec3) -> f64,
    side: ClipSide,
    tolerance: f64,
) -> Clipped {
    let sign = side.sign();
    let signed: Vec<f64> = positions.iter().map(|p| sign * distance(p)).collect();
    let place = |v: u32| {
        let s = signed[v as usize];
        if s > tolerance {
            Place::Kept
        } else if s >= -tolerance {
            Place::OnPlane
        } else {
            Place::Dropped
        }
    };

    let mut out = Vec::new();
    let mut cuts: HashMap<(u32, u32), u32> = HashMap::new();
    let mut all = positions.to_vec();
    let mut polygons: Vec<Vec<u32>> = Vec::new();
    let mut origin = Vec::new();
    for (index, face) in faces.iter().enumerate() {
        let places: Vec<Place> = face.iter().map(|&v| place(v)).collect();
        let any_kept = places.contains(&Place::Kept);
        if !any_kept && places.contains(&Place::Dropped) {
            continue;
        }
        out.clear();
        for (i, &a) in face.iter().enumerate() {
            let j = (i + 1) % face.len();
            let b = face[j];
            if places[i] != Place::Dropped {
                out.push(a);
            }
            let crosses = matches!(
                (places[i], places[j]),
                (Place::Kept, Place::Dropped) | (Place::Dropped, Place::Kept)
            );
            if crosses {
                let key = (a.min(b), a.max(b));
                let cut = *cuts.entry(key).or_insert_with(|| {
                    let (lo, hi) = (key.0 as usize, key.1 as usize);
                    let t = signed[lo] / (signed[lo] - signed[hi]);
                    all.push(positions[lo].lerp(positions[hi], t));
                    (all.len() - 1) as u32
                });
                out.push(cut);
            }
        }
        out.dedup();
        if out.len() > 1 && out.first() == out.last() {
            out.pop();
        }
        if out.len() >= 3 {
            polygons.push(out.clone());
            origin.push(index as u32);
        }
    }
    compact(&all, polygons, origin)
}

/// Drops the vertices no polygon uses, keeping the order of the rest.
fn compact(all: &[DVec3], polygons: Vec<Vec<u32>>, origin: Vec<u32>) -> Clipped {
    let mut renumber = vec![u32::MAX; all.len()];
    let mut positions = Vec::new();
    let faces = polygons
        .into_iter()
        .map(|face| {
            face.into_iter()
                .map(|v| {
                    let slot = &mut renumber[v as usize];
                    if *slot == u32::MAX {
                        *slot = positions.len() as u32;
                        positions.push(all[v as usize]);
                    }
                    *slot
                })
                .collect()
        })
        .collect();
    Clipped {
        positions,
        faces,
        origin,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn along_x(p: &DVec3) -> f64 {
        p.x
    }

    #[test]
    fn a_quad_across_the_plane_is_trimmed_at_it() {
        let positions = [
            DVec3::new(-1.0, 0.0, 0.0),
            DVec3::new(3.0, 0.0, 0.0),
            DVec3::new(3.0, 1.0, 0.0),
            DVec3::new(-1.0, 1.0, 0.0),
        ];
        let c = clip(
            &positions,
            &[vec![0, 1, 2, 3]],
            along_x,
            ClipSide::Positive,
            1e-9,
        );
        assert_eq!(c.faces.len(), 1);
        assert_eq!(c.faces[0].len(), 4);
        assert!(c.positions.iter().all(|p| p.x >= 0.0));
        let on_plane = c.positions.iter().filter(|p| p.x == 0.0).count();
        assert_eq!(on_plane, 2, "two cut vertices");
        let negative = clip(
            &positions,
            &[vec![0, 1, 2, 3]],
            along_x,
            ClipSide::Negative,
            1e-9,
        );
        assert!(negative.positions.iter().all(|p| p.x <= 0.0));
    }

    #[test]
    fn a_shared_edge_is_cut_once() {
        // Two triangles sharing the edge 1-2, which crosses x = 0.
        let positions = [
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(1.0, 1.0, 0.0),
            DVec3::new(-1.0, 1.0, 0.0),
            DVec3::new(-1.0, 2.0, 0.0),
        ];
        let faces = [vec![0, 1, 2], vec![2, 1, 3]];
        let c = clip(&positions, &faces, along_x, ClipSide::Positive, 1e-9);
        // The edge 1-2 is cut once, at (0, 1, 0), and both polygons use that vertex.
        let shared = c
            .positions
            .iter()
            .position(|p| *p == DVec3::new(0.0, 1.0, 0.0))
            .expect("the cut of the shared edge") as u32;
        assert_eq!(
            c.positions
                .iter()
                .filter(|p| p.x == 0.0 && p.y == 1.0)
                .count(),
            1
        );
        assert_eq!(c.origin, vec![0, 1]);
        assert!(c.faces.iter().all(|f| f.contains(&shared)));
    }

    #[test]
    fn dropped_polygons_vanish_and_plane_polygons_stay() {
        let positions = [
            DVec3::new(-2.0, 0.0, 0.0),
            DVec3::new(-2.0, 1.0, 0.0),
            DVec3::new(-2.0, 0.0, 1.0),
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(0.0, 0.0, 1.0),
        ];
        let faces = [vec![0, 1, 2], vec![3, 4, 5]];
        let c = clip(&positions, &faces, along_x, ClipSide::Positive, 1e-9);
        assert_eq!(c.origin, vec![1], "the polygon in the plane stays");
        assert_eq!(c.positions.len(), 3, "unused vertices are dropped");
    }

    #[test]
    fn touching_the_plane_from_the_dropped_side_leaves_nothing() {
        // Two vertices on the plane, one dropped: a sliver of nothing, not a 2-gon.
        let positions = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(-1.0, 0.0, 0.0),
        ];
        let c = clip(
            &positions,
            &[vec![0, 1, 2]],
            along_x,
            ClipSide::Positive,
            1e-9,
        );
        assert!(c.faces.is_empty());
    }

    #[test]
    fn a_polygon_with_only_plane_vertices_and_dropped_ones_leaves_nothing() {
        // Three vertices on the plane and one beyond it: the three would make a polygon in the
        // plane that the input never had.
        let positions = [
            DVec3::new(0.0, 0.0, 0.0),
            DVec3::new(0.0, 1.0, 0.0),
            DVec3::new(0.0, 1.0, 1.0),
            DVec3::new(-1.0, 0.0, 1.0),
        ];
        let c = clip(
            &positions,
            &[vec![0, 1, 2, 3]],
            along_x,
            ClipSide::Positive,
            1e-9,
        );
        assert!(c.faces.is_empty());
    }

    #[test]
    fn a_vertex_within_the_tolerance_is_on_the_plane_and_never_split() {
        let positions = [
            DVec3::new(-1e-12, 0.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0),
            DVec3::new(1.0, 1.0, 0.0),
        ];
        let c = clip(
            &positions,
            &[vec![0, 1, 2]],
            along_x,
            ClipSide::Positive,
            1e-9,
        );
        assert_eq!(c.faces, vec![vec![0, 1, 2]], "kept as it is");
        assert_eq!(c.positions, positions.to_vec());
    }

    #[test]
    fn ids_round_trip() {
        for side in ClipSide::ALL {
            assert_eq!(ClipSide::from_id(side.id()), Some(side));
        }
        assert_eq!(ClipSide::from_id("both"), None);
    }
}
