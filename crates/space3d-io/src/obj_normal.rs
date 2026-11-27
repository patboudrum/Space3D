//! Normals of an OBJ file: `vn` lines and the third index of a face corner.

use std::fmt::Write as _;

use glam::{DMat3, DVec3};
use space3d_core::{FaceId, HalfEdgeMesh};
use space3d_mesh::FlatMesh;

use crate::build::Normal;

/// Writes the `vn` lines of one mesh: one per corner when it has its own smooth normals, one per
/// face otherwise. A normal is carried by `normal_matrix` (the inverse transpose of the world
/// matrix): a mirroring transform keeps it outward (the caller turns the winding back), a
/// collapsed one has no direction, so any will do. `first_vn` is the number of `vn` lines
/// already in the file.
///
/// Returns, for each face, the index of its first corner in `flat` and the 1-based number of its
/// first `vn` line (the corner's own, `+ k` for the k-th corner, when per corner), and the
/// number of lines written.
pub(crate) fn write_normals(
    body: &mut String,
    mesh: &HalfEdgeMesh,
    flat: &FlatMesh,
    normal_matrix: DMat3,
    first_vn: usize,
) -> (Vec<(FaceId, usize, usize)>, usize) {
    let per_corner = flat.custom_normals;
    let mut corner = 0usize;
    let mut written = 0usize;
    let mut faces = Vec::with_capacity(mesh.face_count());
    for face in mesh.faces() {
        let count = mesh.face_vertices(face).len();
        faces.push((face, corner, first_vn + written));
        for n in &flat.normals[corner..corner + if per_corner { count } else { 1 }] {
            let n = (normal_matrix * DVec3::new(n[0].into(), n[1].into(), n[2].into()))
                .normalize_or_zero();
            let n = if n.is_finite() && n != DVec3::ZERO {
                n
            } else {
                DVec3::Z
            };
            let _ = writeln!(body, "vn {} {} {}", n.x as f32, n.y as f32, n.z as f32);
            written += 1;
        }
        corner += count;
    }
    (faces, written)
}

/// The normal a `vn x y z` line gives. `None` when a number is missing, unreadable or not
/// finite; the length is not checked (the mesh normalises).
pub(crate) fn parse_vn(rest: &str) -> Option<Normal> {
    let mut numbers = rest.split_whitespace().map(str::parse::<f32>);
    let n = [
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
    ];
    n.iter().all(|c| c.is_finite()).then_some(n)
}

/// The normal a face corner `v/vt/vn` (or `v//vn`) points at: its `vn` index counted from 1, or
/// from the end when negative, among the ones read so far. A corner without one, or with one
/// that points nowhere, has none.
pub(crate) fn corner_normal(corner: &str, table: &[Normal]) -> Option<Normal> {
    let index: i64 = corner.split('/').nth(2)?.parse().ok()?;
    let resolved = match index {
        1.. => index - 1,
        0 => return None,
        _ => table.len() as i64 + index,
    };
    usize::try_from(resolved)
        .ok()
        .and_then(|i| table.get(i).copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vn_lines() {
        assert_eq!(parse_vn("0 1 0"), Some([0.0, 1.0, 0.0]));
        assert_eq!(parse_vn("0 0 -2.5 9"), Some([0.0, 0.0, -2.5]));
        assert_eq!(parse_vn("0 1"), None);
        assert_eq!(parse_vn("a b c"), None);
        assert_eq!(parse_vn("0 nan 1"), None);
    }

    #[test]
    fn corner_references() {
        let table = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(corner_normal("5/1/1", &table), Some([1.0, 0.0, 0.0]));
        assert_eq!(corner_normal("5//3", &table), Some([0.0, 0.0, 1.0]));
        assert_eq!(corner_normal("5/2/-1", &table), Some([0.0, 0.0, 1.0]));
        assert_eq!(corner_normal("5//-3", &table), Some([1.0, 0.0, 0.0]));
        assert_eq!(corner_normal("5//4", &table), None);
        assert_eq!(corner_normal("5//-4", &table), None);
        assert_eq!(corner_normal("5//0", &table), None);
        assert_eq!(corner_normal("5/1", &table), None);
        assert_eq!(corner_normal("5", &table), None);
    }
}
