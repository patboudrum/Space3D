//! PLY reading (ASCII, binary little and big endian) and writing (binary little endian).
//!
//! Only positions and faces are used; colours, normals, UVs and any other property or element are
//! read past. A file is one object. Faces are polygons (any count of corners).

use std::path::Path;

use glam::DVec3;

use crate::exchange::{ExportSummary, ImportSummary, ImportedModel, ModelIoError};
use crate::model_problem::ModelProblem;
use crate::soup::{WorldSoup, check_counts, check_size, soup_model, soup_node};

/// Longest header read (a file without `end_header` in that much is not a PLY).
const MAX_HEADER: usize = 64 * 1024;

#[derive(Clone, Copy, PartialEq)]
enum Encoding {
    Ascii,
    Little,
    Big,
}

#[derive(Clone, Copy)]
enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Scalar {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "char" | "int8" => Self::I8,
            "uchar" | "uint8" => Self::U8,
            "short" | "int16" => Self::I16,
            "ushort" | "uint16" => Self::U16,
            "int" | "int32" => Self::I32,
            "uint" | "uint32" => Self::U32,
            "float" | "float32" => Self::F32,
            "double" | "float64" => Self::F64,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }
}

struct Property {
    name: String,
    /// `Some(count type)` for a list property; `kind` is then the type of the items.
    list: Option<Scalar>,
    kind: Scalar,
}

struct Element {
    name: String,
    count: usize,
    properties: Vec<Property>,
}

/// Where the values come from: whitespace-separated words, or raw bytes.
struct Values<'a> {
    encoding: Encoding,
    words: std::str::SplitAsciiWhitespace<'a>,
    bytes: &'a [u8],
}

impl Values<'_> {
    fn next(&mut self, kind: Scalar) -> Result<f64, ModelProblem> {
        if self.encoding == Encoding::Ascii {
            let word = self.words.next().ok_or(ModelProblem::PlyTruncated)?;
            return word.parse().map_err(|_| ModelProblem::PlyBadValue);
        }
        let size = kind.size();
        let (head, rest) = self
            .bytes
            .split_at_checked(size)
            .ok_or(ModelProblem::PlyTruncated)?;
        self.bytes = rest;
        let mut raw = [0u8; 8];
        raw[..size].copy_from_slice(head);
        if self.encoding == Encoding::Big {
            raw[..size].reverse();
        }
        Ok(match kind {
            Scalar::I8 => f64::from(raw[0] as i8),
            Scalar::U8 => f64::from(raw[0]),
            Scalar::I16 => f64::from(i16::from_le_bytes([raw[0], raw[1]])),
            Scalar::U16 => f64::from(u16::from_le_bytes([raw[0], raw[1]])),
            Scalar::I32 => f64::from(i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])),
            Scalar::U32 => f64::from(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])),
            Scalar::F32 => f64::from(f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])),
            Scalar::F64 => f64::from_le_bytes(raw),
        })
    }
}

/// Reads the header: encoding, elements, and where the data starts.
fn read_header(bytes: &[u8]) -> Result<(Encoding, Vec<Element>, usize), ModelProblem> {
    let window = &bytes[..bytes.len().min(MAX_HEADER)];
    let marker = b"end_header";
    let at = window
        .windows(marker.len())
        .position(|w| w == marker)
        .ok_or(ModelProblem::PlyHeader)?;
    // The data starts after the line break that ends `end_header` (`\n` or `\r\n`).
    let mut start = at + marker.len();
    if bytes.get(start) == Some(&b'\r') {
        start += 1;
    }
    if bytes.get(start) == Some(&b'\n') {
        start += 1;
    }
    let text = std::str::from_utf8(&window[..at]).map_err(|_| ModelProblem::PlyHeader)?;
    let mut lines = text.lines().map(str::trim);
    if lines.next() != Some("ply") {
        return Err(ModelProblem::PlyHeader);
    }
    let mut encoding = None;
    let mut elements: Vec<Element> = Vec::new();
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["format", name, _version] => {
                encoding = Some(match *name {
                    "ascii" => Encoding::Ascii,
                    "binary_little_endian" => Encoding::Little,
                    "binary_big_endian" => Encoding::Big,
                    _ => return Err(ModelProblem::PlyFormat((*name).to_owned())),
                });
            }
            ["element", name, count] => elements.push(Element {
                name: (*name).to_owned(),
                count: count.parse().map_err(|_| ModelProblem::PlyHeader)?,
                properties: Vec::new(),
            }),
            ["property", "list", count, item, name] => {
                let property = Property {
                    name: (*name).to_owned(),
                    list: Some(Scalar::parse(count).ok_or(ModelProblem::PlyHeader)?),
                    kind: Scalar::parse(item).ok_or(ModelProblem::PlyHeader)?,
                };
                elements
                    .last_mut()
                    .ok_or(ModelProblem::PlyHeader)?
                    .properties
                    .push(property);
            }
            ["property", kind, name] => {
                let property = Property {
                    name: (*name).to_owned(),
                    list: None,
                    kind: Scalar::parse(kind).ok_or(ModelProblem::PlyHeader)?,
                };
                elements
                    .last_mut()
                    .ok_or(ModelProblem::PlyHeader)?
                    .properties
                    .push(property);
            }
            // `comment`, `obj_info`, blank lines: nothing to keep.
            _ => {}
        }
    }
    Ok((encoding.ok_or(ModelProblem::PlyHeader)?, elements, start))
}

/// Reads a PLY file into one object named `fallback_name`.
pub(crate) fn import_ply(
    path: &Path,
    bytes: &[u8],
    fallback_name: &str,
) -> Result<ImportedModel, ModelIoError> {
    let problem = |p| ModelIoError::invalid(path, p);
    let (encoding, elements, start) = read_header(bytes).map_err(problem)?;
    let body = &bytes[start..];
    let text = match encoding {
        Encoding::Ascii => String::from_utf8_lossy(body),
        _ => std::borrow::Cow::Borrowed(""),
    };
    let mut values = Values {
        encoding,
        words: text.split_ascii_whitespace(),
        bytes: body,
    };
    let mut positions: Vec<DVec3> = Vec::new();
    let mut polygons: Vec<Vec<u32>> = Vec::new();
    let mut seen_vertices = false;
    for element in &elements {
        // Vertices come first in every real file; faces index them.
        match element.name.as_str() {
            "vertex" => {
                seen_vertices = true;
                check_counts(element.count, 0)?;
                read_vertices(element, &mut values, &mut positions).map_err(problem)?;
            }
            "face" => {
                if !seen_vertices {
                    return Err(problem(ModelProblem::PlyFaceBeforeVertex));
                }
                read_faces(element, &mut values, positions.len(), &mut polygons)?
                    .map_err(problem)?;
            }
            _ => skip(element, &mut values).map_err(problem)?,
        }
    }
    let mut summary = ImportSummary::default();
    let roots = soup_node(fallback_name, &positions, &polygons, &mut summary)?
        .into_iter()
        .collect();
    soup_model(roots, summary)
}

/// Reads one element's properties for every instance, giving each value to `each`.
fn walk(
    element: &Element,
    values: &mut Values,
    mut each: impl FnMut(usize, &Property, &[f64]) -> Result<(), ModelProblem>,
) -> Result<(), ModelProblem> {
    // Nothing to read: a huge count would only spin.
    if element.properties.is_empty() {
        return Ok(());
    }
    let mut items: Vec<f64> = Vec::new();
    for _ in 0..element.count {
        for (index, property) in element.properties.iter().enumerate() {
            items.clear();
            match property.list {
                None => items.push(values.next(property.kind)?),
                Some(count_kind) => {
                    let count = values.next(count_kind)?;
                    if !(0.0..=f64::from(u32::MAX)).contains(&count) || count.fract() != 0.0 {
                        return Err(ModelProblem::PlyBadValue);
                    }
                    for _ in 0..count as u64 {
                        items.push(values.next(property.kind)?);
                    }
                }
            }
            each(index, property, &items)?;
        }
    }
    Ok(())
}

fn skip(element: &Element, values: &mut Values) -> Result<(), ModelProblem> {
    walk(element, values, |_, _, _| Ok(()))
}

fn read_vertices(
    element: &Element,
    values: &mut Values,
    positions: &mut Vec<DVec3>,
) -> Result<(), ModelProblem> {
    let axis = |name: &str| {
        element
            .properties
            .iter()
            .position(|p| p.name == name && p.list.is_none())
    };
    let (Some(x), Some(y), Some(z)) = (axis("x"), axis("y"), axis("z")) else {
        return Err(ModelProblem::PlyNoPosition);
    };
    positions.reserve(element.count.min(1 << 20));
    let mut current = [0.0f64; 3];
    walk(element, values, |index, _, items| {
        for (slot, wanted) in [x, y, z].into_iter().enumerate() {
            if index == wanted {
                current[slot] = items[0];
            }
        }
        // The last property closes the vertex.
        if index + 1 == element.properties.len() {
            positions.push(DVec3::from_array(current));
        }
        Ok(())
    })
}

/// Reads the faces; an index past the vertices is [`ModelProblem::PlyIndexOutOfRange`]. The outer
/// error is a limit (too many faces), the inner one a problem of the file.
fn read_faces(
    element: &Element,
    values: &mut Values,
    vertices: usize,
    polygons: &mut Vec<Vec<u32>>,
) -> Result<Result<(), ModelProblem>, ModelIoError> {
    check_counts(0, element.count)?;
    let wanted = element.properties.iter().position(|p| {
        p.list.is_some() && matches!(p.name.as_str(), "vertex_indices" | "vertex_index")
    });
    let Some(wanted) = wanted else {
        return Ok(Err(ModelProblem::PlyNoFaces));
    };
    polygons.reserve(element.count.min(1 << 20));
    Ok(walk(element, values, |index, _, items| {
        if index == wanted {
            let mut polygon = Vec::with_capacity(items.len());
            for &item in items {
                if item < 0.0 || item >= vertices as f64 || item.fract() != 0.0 {
                    return Err(ModelProblem::PlyIndexOutOfRange);
                }
                polygon.push(item as u32);
            }
            polygons.push(polygon);
        }
        Ok(())
    }))
}

/// Writes every mesh of the scene as one binary little-endian PLY (positions and faces).
pub(crate) fn export_ply(
    scene: &space3d_core::Scene,
) -> Result<(Vec<u8>, ExportSummary), ModelIoError> {
    let soup = WorldSoup::of(scene)?;
    // The count of a face is one byte: a longer face is cut into a fan of triangles.
    let mut faces: Vec<&[u32]> = Vec::new();
    let mut cut: Vec<[u32; 3]> = Vec::new();
    for polygon in &soup.polygons {
        if polygon.len() > usize::from(u8::MAX) {
            cut.extend(polygon[1..].windows(2).map(|w| [polygon[0], w[0], w[1]]));
        } else {
            faces.push(polygon);
        }
    }
    let corners: usize = faces.iter().map(|f| f.len()).sum::<usize>() + 3 * cut.len();
    let face_count = faces.len() + cut.len();
    check_size((12 * soup.positions.len() + corners * 4 + face_count) as u64)?;
    let header = format!(
        "ply\nformat binary_little_endian 1.0\ncomment Space3D\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nelement face {}\nproperty list uchar int vertex_indices\nend_header\n",
        soup.positions.len(),
        face_count
    );
    let mut out =
        Vec::with_capacity(header.len() + 12 * soup.positions.len() + corners * 4 + face_count);
    out.extend_from_slice(header.as_bytes());
    for p in &soup.positions {
        for value in p {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut face = |indices: &[u32]| {
        out.push(indices.len() as u8);
        for &i in indices {
            out.extend_from_slice(&(i as i32).to_le_bytes());
        }
    };
    for indices in faces {
        face(indices);
    }
    for triangle in &cut {
        face(triangle);
    }
    let summary = soup.summary(soup.polygons.len());
    Ok((out, summary))
}
