//! What the model importers and exporters (glTF, OBJ) have in common: formats, errors, limits,
//! and the conversion from a polygon soup to a half-edge mesh.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use glam::DVec3;
use space3d_core::{HalfEdgeMesh, ImportedCamera, ImportedNode, Material, MeshError};
use space3d_mesh::repair_polygons;
use thiserror::Error;

use crate::model_problem::ModelProblem;

/// Largest model file read (a hostile or corrupt file cannot exhaust memory).
pub const MAX_MODEL_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// Most faces one imported file may hold, counted as triangles for glTF.
pub const MAX_IMPORTED_FACES: usize = 4_000_000;

/// A model file format, told apart by the file extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelFormat {
    /// Binary glTF 2.0 (`.glb`): one self-contained file.
    Glb,
    /// Text glTF 2.0 (`.gltf`): JSON, with the geometry embedded or in a sibling `.bin`.
    Gltf,
    /// Wavefront OBJ (`.obj`).
    Obj,
    /// STL (`.stl`): a triangle soup, binary or ASCII.
    Stl,
    /// Stanford PLY (`.ply`): vertices and polygons, ASCII or binary.
    Ply,
}

impl ModelFormat {
    /// Every supported format.
    pub const ALL: [ModelFormat; 5] = [Self::Glb, Self::Gltf, Self::Obj, Self::Stl, Self::Ply];

    /// File extension, lowercase, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Gltf => "gltf",
            Self::Obj => "obj",
            Self::Stl => "stl",
            Self::Ply => "ply",
        }
    }

    /// Whether a file of this format can hold a camera (only glTF does).
    pub fn holds_camera(self) -> bool {
        matches!(self, Self::Glb | Self::Gltf)
    }

    /// The format a path claims by its extension (case-insensitive).
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        Self::ALL.into_iter().find(|f| f.extension() == ext)
    }
}

/// Why a model could not be imported or exported.
#[derive(Debug, Error)]
pub enum ModelIoError {
    /// The file system refused the operation.
    #[error("{}: {source}", .path.display())]
    Io {
        /// File concerned.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The extension is not `.glb`, `.gltf`, `.obj`, `.stl` or `.ply`.
    #[error("{}: unsupported file type (use .glb, .gltf, .obj, .stl or .ply)", .0.display())]
    UnsupportedFormat(PathBuf),
    /// The file is bigger than [`MAX_MODEL_FILE_BYTES`].
    #[error("{}: file too large ({size} bytes)", .path.display())]
    FileTooLarge {
        /// File concerned.
        path: PathBuf,
        /// Its size.
        size: u64,
    },
    /// The content is not a usable model.
    #[error("{}: {problem}", .path.display())]
    Invalid {
        /// File concerned.
        path: PathBuf,
        /// What is wrong.
        problem: ModelProblem,
    },
    /// The file holds no geometry.
    #[error("no mesh to import")]
    NothingToImport,
    /// The scene holds no mesh to write.
    #[error("no mesh to export")]
    NothingToExport,
    /// The selected object (and what hangs under it) holds no mesh to write.
    #[error("no mesh to export in the selection")]
    NothingInSelection,
    /// The model is too big for this application.
    #[error("model too large: {0}")]
    TooLarge(ModelLimit),
    /// A mesh was refused by the mesh library (too many elements to index).
    #[error("model rejected: {0}")]
    Mesh(MeshError),
    /// A coordinate is NaN or infinite: it cannot be read or written reliably.
    #[error("{}", match .node {
        Some(node) => format!("`{node}` has a coordinate that is not finite"),
        None => "a vertex is not finite".to_string(),
    })]
    NotFinite {
        /// The node concerned when exporting; `None` for a vertex read from a file.
        node: Option<String>,
    },
    /// The unit asked for is not a number between a micrometre and a megametre.
    #[error("invalid file unit: {unit} (expected {} to {} metres)", crate::convention::UNIT_RANGE.0, crate::convention::UNIT_RANGE.1)]
    InvalidUnit {
        /// The value refused.
        unit: f64,
    },
    /// The document could not be serialised.
    #[error("cannot write the document: {0}")]
    Encode(String),
}

/// Which limit of the application a model went over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ModelLimit {
    /// More vertices than an index can address.
    #[error("too many vertices")]
    Vertices,
    /// More faces (or triangles) than [`MAX_IMPORTED_FACES`].
    #[error("too many faces")]
    Faces,
    /// More than 2 GiB of geometry to write.
    #[error("more than 2 GiB of geometry")]
    Geometry,
}

impl ModelIoError {
    pub(crate) fn invalid(path: &Path, problem: ModelProblem) -> Self {
        Self::Invalid {
            path: path.to_path_buf(),
            problem,
        }
    }

    pub(crate) fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Self + '_ {
        move |source| Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

/// What an import found, for the message shown to the user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportSummary {
    /// Nodes created.
    pub nodes: usize,
    /// Of those, nodes that carry a mesh.
    pub meshes: usize,
    /// Faces over all meshes.
    pub faces: usize,
    /// Meshes that were not manifold or were inconsistently wound and could be repaired: faces
    /// re-wound, vertices and edges split (see `space3d_mesh::repair_polygons`).
    pub repaired_meshes: usize,
    /// Meshes that could not be repaired: kept as unconnected polygons.
    pub split_meshes: usize,
    /// Nodes that reuse the mesh of an earlier node (glTF instances): they share its geometry
    /// instead of holding a copy. Already counted in `meshes` and `faces`.
    pub shared_meshes: usize,
    /// Faces left out because they are degenerate (fewer than 3 distinct corners).
    pub dropped_faces: usize,
    /// Lights read from the file (glTF `KHR_lights_punctual`) and added as light nodes.
    pub lights: usize,
    /// Of those, lights that were changed to fit: a spot became a point light, or a colour or an
    /// intensity was out of range.
    pub adjusted_lights: usize,
    /// The file's first perspective camera was used to place the view.
    pub view_camera: bool,
    /// Cameras of the file that were not used (the others, orthographic ones).
    pub ignored_cameras: usize,
    /// Materials read from the file and added to the scene's library.
    pub materials: usize,
    /// Materials a file asked for (OBJ `usemtl`) that no library it names defines: their faces
    /// got the default look.
    pub unresolved_materials: usize,
}

/// A model read from a file, ready for [`space3d_core::ImportNodes`].
#[derive(Debug, Clone)]
pub struct ImportedModel {
    /// Top-level nodes.
    pub roots: Vec<ImportedNode>,
    /// Materials the nodes refer to by position (see [`ImportedNode::material`]).
    pub materials: Vec<Material>,
    /// The camera the view should take (glTF only: the first perspective camera), already in the
    /// scene's units and axes.
    pub camera: Option<ImportedCamera>,
    /// What was found.
    pub summary: ImportSummary,
}

/// What an export wrote.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExportSummary {
    /// Meshes written (objects sharing one mesh count once for glTF).
    pub meshes: usize,
    /// Triangles (glTF) or faces (OBJ) written.
    pub faces: usize,
    /// Lights written (glTF only; an OBJ file holds none).
    pub lights: usize,
    /// The viewport's point of view was written as a camera (glTF only).
    pub camera: bool,
}

/// A mesh built from a face soup.
pub(crate) struct BuiltMesh {
    pub mesh: Option<HalfEdgeMesh>,
    /// The input was not manifold and was repaired: faces re-wound, vertices split.
    pub repaired: bool,
    /// The faces could not share vertices (non-manifold input beyond repair): each stands alone.
    pub split: bool,
    pub dropped: usize,
    /// For each face of `mesh`, the index of the polygon it was built from.
    pub kept: Vec<usize>,
}

/// Welds equal positions, drops degenerate faces and builds a half-edge mesh.
///
/// `polygons` index into `positions` (callers guarantee the indices are in range). Only the
/// vertices that faces use are kept. If the welded mesh is not manifold (an edge shared by three
/// faces, neighbouring faces wound oppositely, a pinched vertex...), it is repaired
/// ([`repair_polygons`]); if even that is refused, the faces are kept as unconnected polygons
/// instead of failing the whole import.
pub(crate) fn build_mesh(
    positions: &[DVec3],
    polygons: &[Vec<u32>],
) -> Result<BuiltMesh, ModelIoError> {
    let mut welded: Vec<DVec3> = Vec::new();
    let mut by_position: HashMap<[u64; 3], u32> = HashMap::new();
    let mut by_source: HashMap<u32, u32> = HashMap::new();
    let mut faces: Vec<Vec<u32>> = Vec::with_capacity(polygons.len());
    let mut kept: Vec<usize> = Vec::with_capacity(polygons.len());
    let mut dropped = 0;
    for (source_polygon, polygon) in polygons.iter().enumerate() {
        let mut face: Vec<u32> = Vec::with_capacity(polygon.len());
        for &source in polygon {
            let index = match by_source.get(&source) {
                Some(&i) => i,
                None => {
                    let p = positions[source as usize];
                    if !p.is_finite() {
                        return Err(ModelIoError::NotFinite { node: None });
                    }
                    // `+ 0.0` turns -0.0 into 0.0 so both weld.
                    let key = [
                        (p.x + 0.0).to_bits(),
                        (p.y + 0.0).to_bits(),
                        (p.z + 0.0).to_bits(),
                    ];
                    let next = welded.len() as u32;
                    let i = *by_position.entry(key).or_insert_with(|| {
                        welded.push(p);
                        next
                    });
                    by_source.insert(source, i);
                    i
                }
            };
            if face.last() != Some(&index) {
                face.push(index);
            }
        }
        if face.len() > 1 && face.first() == face.last() {
            face.pop();
        }
        let distinct = face.iter().collect::<HashSet<_>>().len();
        if face.len() < 3 || distinct != face.len() {
            dropped += 1;
        } else {
            faces.push(face);
            kept.push(source_polygon);
        }
    }
    if faces.is_empty() {
        return Ok(BuiltMesh {
            mesh: None,
            repaired: false,
            split: false,
            dropped,
            kept,
        });
    }
    let too_large = ModelIoError::Mesh;
    match HalfEdgeMesh::from_polygons(&welded, &faces) {
        Ok(mesh) => Ok(BuiltMesh {
            mesh: Some(mesh),
            repaired: false,
            split: false,
            dropped,
            kept,
        }),
        Err(MeshError::TooLarge) => Err(too_large(MeshError::TooLarge)),
        Err(_) => {
            if let Ok(repaired) = repair_polygons(&welded, &faces) {
                return Ok(BuiltMesh {
                    repaired: repaired.changed(),
                    mesh: Some(repaired.mesh),
                    split: false,
                    dropped,
                    kept,
                });
            }
            // Every face gets its own vertices: always valid, never connected.
            let mut soup = Vec::new();
            let separate: Vec<Vec<u32>> = faces
                .iter()
                .map(|face| {
                    face.iter()
                        .map(|&v| {
                            soup.push(welded[v as usize]);
                            (soup.len() - 1) as u32
                        })
                        .collect()
                })
                .collect();
            let mesh = HalfEdgeMesh::from_polygons(&soup, &separate).map_err(too_large)?;
            Ok(BuiltMesh {
                mesh: Some(mesh),
                repaired: false,
                split: true,
                dropped,
                kept,
            })
        }
    }
}

/// Reads a whole model file, refusing the ones that are too big.
pub(crate) fn read_limited(path: &Path) -> Result<Vec<u8>, ModelIoError> {
    let size = std::fs::metadata(path)
        .map_err(ModelIoError::io(path))?
        .len();
    if size > MAX_MODEL_FILE_BYTES {
        return Err(ModelIoError::FileTooLarge {
            path: path.to_path_buf(),
            size,
        });
    }
    std::fs::read(path).map_err(ModelIoError::io(path))
}

/// Writes `bytes` to `path` atomically (temporary file, flush, rename): a failure leaves an
/// existing file intact.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    let result = std::fs::File::create(&tmp)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}
