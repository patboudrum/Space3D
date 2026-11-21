//! Texts of what is wrong inside a model file ([`ModelProblem`]).
//!
//! The `match` is exhaustive: a new reason cannot ship without a sentence. Only what the glTF
//! parser says about the document is quoted as it wrote it.

use space3d_i18n::{t, t_args};
use space3d_io::ModelProblem;

fn line(key: &str, line: usize) -> String {
    t_args(key, &[("line", &line.to_string())])
}

fn quoting(key: &str, text: &str) -> String {
    t_args(key, &[("text", text)])
}

/// The reason a model file was refused, in the selected language.
pub(super) fn model_problem(problem: &ModelProblem) -> String {
    match problem {
        ModelProblem::ObjVertex { line: n } => line("error-model-obj-vertex", *n),
        ModelProblem::ObjFaceIndex { line: n } => line("error-model-obj-face-index", *n),
        ModelProblem::ObjFaceIndexZero { line: n } => line("error-model-obj-face-zero", *n),
        ModelProblem::ObjFaceUndefinedVertex { line: n } => {
            line("error-model-obj-face-undefined", *n)
        }
        ModelProblem::ObjFaceTooShort { line: n } => line("error-model-obj-face-short", *n),
        ModelProblem::GltfParser(detail) => quoting("error-model-gltf-parser", detail),
        ModelProblem::GltfReaderFailed => t("error-model-gltf-failed"),
        ModelProblem::NodesTooDeep => t("error-model-nodes-deep"),
        ModelProblem::TransformNotFinite => t("error-model-transform-not-finite"),
        ModelProblem::IndexOutOfRange => t("error-model-index-range"),
        ModelProblem::BinaryChunkMissing => t("error-model-bin-missing"),
        ModelProblem::DataUriNotBase64 => t("error-model-data-uri"),
        ModelProblem::BadBase64 => t("error-model-base64"),
        ModelProblem::BadBufferUri(uri) => quoting("error-model-buffer-uri", uri),
        ModelProblem::BufferUriNotRelative(uri) => quoting("error-model-buffer-path", uri),
        ModelProblem::StlTruncated => t("error-model-stl-truncated"),
        ModelProblem::StlVertex { line: n } => line("error-model-stl-vertex", *n),
        ModelProblem::StlVertexCount { count } => {
            t_args("error-model-stl-count", &[("count", &count.to_string())])
        }
        ModelProblem::PlyHeader => t("error-model-ply-header"),
        ModelProblem::PlyFormat(name) => quoting("error-model-ply-format", name),
        ModelProblem::PlyTruncated => t("error-model-ply-truncated"),
        ModelProblem::PlyBadValue => t("error-model-ply-value"),
        ModelProblem::PlyNoPosition => t("error-model-ply-position"),
        ModelProblem::PlyNoFaces => t("error-model-ply-faces"),
        ModelProblem::PlyFaceBeforeVertex => t("error-model-ply-order"),
        ModelProblem::PlyIndexOutOfRange => t("error-model-ply-index"),
        ModelProblem::BufferTooShort { index } => {
            t_args("error-model-buffer-short", &[("index", &index.to_string())])
        }
    }
}
