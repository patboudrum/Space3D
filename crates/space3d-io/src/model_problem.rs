//! What is wrong inside a model file that could be opened but not understood.
//!
//! Every reason our own readers can give is a variant, so the interface can word it in the
//! selected language (`space3d-ui::strings::file_errors`). The `Display` texts are English, for
//! the log. Only what the glTF parser itself says ([`ModelProblem::GltfParser`]) stays a string.

use thiserror::Error;

/// Why the content of a model file was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModelProblem {
    /// An OBJ `v` line without three numbers.
    #[error("line {line}: a vertex needs three numbers")]
    ObjVertex {
        /// 1-based line number.
        line: usize,
    },
    /// An OBJ `f` line with an index that is not an integer.
    #[error("line {line}: bad face index")]
    ObjFaceIndex {
        /// 1-based line number.
        line: usize,
    },
    /// An OBJ face index of 0 (indices start at 1).
    #[error("line {line}: face index 0 does not exist")]
    ObjFaceIndexZero {
        /// 1-based line number.
        line: usize,
    },
    /// An OBJ face that uses a vertex declared further down (or never).
    #[error("line {line}: face refers to a vertex that is not defined yet")]
    ObjFaceUndefinedVertex {
        /// 1-based line number.
        line: usize,
    },
    /// An OBJ face with fewer than three vertices.
    #[error("line {line}: a face needs at least three vertices")]
    ObjFaceTooShort {
        /// 1-based line number.
        line: usize,
    },
    /// The glTF parser refused the document; this is its own wording.
    #[error("{0}")]
    GltfParser(String),
    /// The glTF reader failed (panicked) on this file.
    #[error("the glTF reader failed on this file")]
    GltfReaderFailed,
    /// Nodes nested deeper than the reader accepts.
    #[error("node hierarchy too deep")]
    NodesTooDeep,
    /// A node transform holds NaN or infinity.
    #[error("a node transform is not finite")]
    TransformNotFinite,
    /// A primitive index points past its vertices.
    #[error("an index is out of range")]
    IndexOutOfRange,
    /// A `.glb` whose buffer lives in a binary chunk that is not there.
    #[error("the binary chunk is missing")]
    BinaryChunkMissing,
    /// A `data:` URI that is not base64.
    #[error("only base64 data URIs are supported")]
    DataUriNotBase64,
    /// A `data:` URI whose base64 is malformed.
    #[error("bad base64 in a data URI")]
    BadBase64,
    /// A buffer URI with a broken percent escape.
    #[error("bad buffer URI `{0}`")]
    BadBufferUri(String),
    /// A buffer URI that is not a plain path next to the document.
    #[error("buffer URI `{0}` must be a plain relative path")]
    BufferUriNotRelative(String),
    /// A buffer holding fewer bytes than the document declares.
    #[error("buffer {index} is shorter than declared")]
    BufferTooShort {
        /// Index of the buffer in the document.
        index: usize,
    },
}
