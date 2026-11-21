//! STL reading (binary and ASCII) and writing (binary).
//!
//! STL is a triangle soup: no sharing of vertices, no names, no materials. Corners that sit at the
//! same position are welded on import (see `build_mesh`). A binary file is one object; an ASCII
//! file gives one object per `solid`. Facet normals are ignored (they are recomputed from the
//! winding).

use std::path::Path;

use glam::DVec3;

use crate::exchange::{ExportSummary, ImportSummary, ImportedModel, ModelIoError};
use crate::model_problem::ModelProblem;
use crate::soup::{WorldSoup, check_counts, check_size, soup_model, soup_node};

const HEADER: usize = 80;
const FACET: usize = 50;

/// Reads an STL file. `fallback_name` names objects that have no `solid` name.
pub(crate) fn import_stl(
    path: &Path,
    bytes: &[u8],
    fallback_name: &str,
) -> Result<ImportedModel, ModelIoError> {
    let invalid = |problem| ModelIoError::invalid(path, problem);
    let count = bytes
        .get(HEADER..HEADER + 4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize);
    // A binary file says how many facets it holds, and the file is at least that long (some
    // writers add bytes at the end). Its header may start with "solid" all the same, so the size
    // is asked first; the four ASCII characters an ASCII file has there read as hundreds of
    // millions of facets, never as a size the file could have.
    let binary = match count {
        Some(n) if bytes.len() >= HEADER + 4 + FACET * n => true,
        _ if bytes.trim_ascii_start().starts_with(b"solid") => false,
        _ => return Err(invalid(ModelProblem::StlTruncated)),
    };
    let mut summary = ImportSummary::default();
    let roots = if binary {
        let n = count.unwrap_or(0);
        check_counts(3 * n, n)?;
        let float = |at: usize| {
            f64::from(f32::from_le_bytes([
                bytes[at],
                bytes[at + 1],
                bytes[at + 2],
                bytes[at + 3],
            ]))
        };
        let mut positions = Vec::with_capacity(3 * n);
        for facet in 0..n {
            let at = HEADER + 4 + FACET * facet + 12;
            for corner in 0..3 {
                let p = at + 12 * corner;
                positions.push(DVec3::new(float(p), float(p + 4), float(p + 8)));
            }
        }
        let polygons: Vec<Vec<u32>> = (0..n as u32)
            .map(|f| vec![3 * f, 3 * f + 1, 3 * f + 2])
            .collect();
        soup_node(fallback_name, &positions, &polygons, &mut summary)?
            .into_iter()
            .collect()
    } else {
        import_ascii(path, bytes, fallback_name, &mut summary)?
    };
    soup_model(roots, summary)
}

/// One `solid` being read.
struct Solid {
    name: String,
    positions: Vec<DVec3>,
}

fn import_ascii(
    path: &Path,
    bytes: &[u8],
    fallback_name: &str,
    summary: &mut ImportSummary,
) -> Result<Vec<space3d_core::ImportedNode>, ModelIoError> {
    let text = String::from_utf8_lossy(bytes);
    let mut solids: Vec<Solid> = Vec::new();
    let mut total = 0usize;
    for (number, line) in text.lines().enumerate() {
        let line_no = number + 1;
        let line = line.trim();
        let (keyword, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match keyword {
            "solid" => solids.push(Solid {
                name: rest.trim().to_owned(),
                positions: Vec::new(),
            }),
            "vertex" => {
                let mut it = rest.split_whitespace().map(str::parse::<f64>);
                let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z))) = (it.next(), it.next(), it.next())
                else {
                    return Err(ModelIoError::invalid(
                        path,
                        ModelProblem::StlVertex { line: line_no },
                    ));
                };
                total += 1;
                check_counts(total, total / 3)?;
                match solids.last_mut() {
                    Some(solid) => solid.positions.push(DVec3::new(x, y, z)),
                    None => solids.push(Solid {
                        name: String::new(),
                        positions: vec![DVec3::new(x, y, z)],
                    }),
                }
            }
            _ => {}
        }
    }
    let mut roots = Vec::new();
    for Solid { name, positions } in &solids {
        if positions.len() % 3 != 0 {
            return Err(ModelIoError::invalid(
                path,
                ModelProblem::StlVertexCount {
                    count: positions.len(),
                },
            ));
        }
        let polygons: Vec<Vec<u32>> = (0..positions.len() as u32 / 3)
            .map(|f| vec![3 * f, 3 * f + 1, 3 * f + 2])
            .collect();
        let name = if name.is_empty() { fallback_name } else { name };
        roots.extend(soup_node(name, positions, &polygons, summary)?);
    }
    Ok(roots)
}

/// Writes every mesh of the scene as one binary STL (triangles, world space).
pub(crate) fn export_stl(
    scene: &space3d_core::Scene,
) -> Result<(Vec<u8>, ExportSummary), ModelIoError> {
    let soup = WorldSoup::of(scene)?;
    let triangles: Vec<[u32; 3]> = soup.triangles().collect();
    check_size((HEADER + 4 + FACET * triangles.len()) as u64)?;
    let mut out = Vec::with_capacity(HEADER + 4 + FACET * triangles.len());
    let mut header = [b' '; HEADER];
    header[..7].copy_from_slice(b"Space3D");
    out.extend_from_slice(&header);
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for [a, b, c] in &triangles {
        let [a, b, c] = [a, b, c].map(|&i| soup.positions[i as usize]);
        let (ab, ac) = (sub(b, a), sub(c, a));
        let normal = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
        let normal = if length > 0.0 && length.is_finite() {
            normal.map(|v| v / length)
        } else {
            [0.0; 3]
        };
        for value in normal.into_iter().chain(a).chain(b).chain(c) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&[0, 0]);
    }
    let summary = soup.summary(triangles.len());
    Ok((out, summary))
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
