//! Texture coordinates of an OBJ file: `vt` lines and the second index of a face corner.

use crate::build::Uv;

/// The UV a `vt u [v [w]]` line gives (`v` defaults to 0, `w` is ignored). `None` when a number
/// is unreadable or not finite.
pub(crate) fn parse_vt(rest: &str) -> Option<Uv> {
    let mut numbers = rest.split_whitespace().map(str::parse::<f32>);
    let u = numbers.next()?.ok()?;
    let v = numbers.next().unwrap_or(Ok(0.0)).ok()?;
    (u.is_finite() && v.is_finite()).then_some([u, v])
}

/// The UV a face corner `v/vt/vn` points at: its `vt` index counted from 1, or from the end when
/// negative, among the `count` read so far. A corner without one, or with one that points
/// nowhere, has none.
pub(crate) fn corner_uv(corner: &str, table: &[Uv]) -> Option<Uv> {
    let index: i64 = corner.split('/').nth(1)?.parse().ok()?;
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
    fn vt_lines() {
        assert_eq!(parse_vt("0.25 0.5"), Some([0.25, 0.5]));
        assert_eq!(parse_vt("0.25 0.5 0.9"), Some([0.25, 0.5]));
        assert_eq!(parse_vt("0.25"), Some([0.25, 0.0]));
        assert_eq!(parse_vt(""), None);
        assert_eq!(parse_vt("a b"), None);
        assert_eq!(parse_vt("nan 1"), None);
        assert_eq!(parse_vt("1 inf"), None);
    }

    #[test]
    fn corner_references() {
        let table = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        assert_eq!(corner_uv("5/1/9", &table), Some([0.0, 0.0]));
        assert_eq!(corner_uv("5/3", &table), Some([1.0, 1.0]));
        assert_eq!(corner_uv("5/-1/2", &table), Some([1.0, 1.0]));
        assert_eq!(corner_uv("5/-3", &table), Some([0.0, 0.0]));
        assert_eq!(corner_uv("5/4", &table), None);
        assert_eq!(corner_uv("5/-4", &table), None);
        assert_eq!(corner_uv("5/0", &table), None);
        assert_eq!(corner_uv("5//2", &table), None);
        assert_eq!(corner_uv("5", &table), None);
    }
}
