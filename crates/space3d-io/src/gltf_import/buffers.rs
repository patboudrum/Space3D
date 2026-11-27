//! The binary data a glTF document points to: embedded chunks, `data:` URIs and sibling files.

use std::path::{Component, Path, PathBuf};

use gltf::buffer::Source;
use space3d_core::base64;

use crate::exchange::{ModelIoError, read_limited};
use crate::model_problem::ModelProblem;

/// The data of every buffer: the GLB chunk, a `data:` URI, or a file next to the document.
pub(super) fn load_buffers(path: &Path, parsed: &gltf::Gltf) -> Result<Vec<Vec<u8>>, ModelIoError> {
    let mut out = Vec::new();
    for buffer in parsed.document.buffers() {
        let data = match buffer.source() {
            Source::Bin => parsed
                .blob
                .clone()
                .ok_or_else(|| ModelIoError::invalid(path, ModelProblem::BinaryChunkMissing))?,
            Source::Uri(uri) => match uri.strip_prefix("data:") {
                Some(rest) => {
                    let (_, payload) = rest.split_once(";base64,").ok_or_else(|| {
                        ModelIoError::invalid(path, ModelProblem::DataUriNotBase64)
                    })?;
                    base64::decode(payload)
                        .ok_or_else(|| ModelIoError::invalid(path, ModelProblem::BadBase64))?
                }
                None => read_limited(&sibling(path, uri)?)?,
            },
        };
        if data.len() < buffer.length() {
            return Err(ModelIoError::invalid(
                path,
                ModelProblem::BufferTooShort {
                    index: buffer.index(),
                },
            ));
        }
        out.push(data);
    }
    Ok(out)
}

/// The file a relative URI names, next to the document. Anything that could leave that folder
/// (absolute paths, `..`, drive letters, URL schemes) is refused.
pub(crate) fn sibling(path: &Path, uri: &str) -> Result<PathBuf, ModelIoError> {
    let decoded = percent_decode(uri)
        .ok_or_else(|| ModelIoError::invalid(path, ModelProblem::BadBufferUri(uri.to_owned())))?;
    let relative = Path::new(&decoded);
    let plain = !decoded.contains(['\\', ':', '\0'])
        && relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if !plain || decoded.is_empty() {
        return Err(ModelIoError::invalid(
            path,
            ModelProblem::BufferUriNotRelative(uri.to_owned()),
        ));
    }
    Ok(path.with_file_name(relative))
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
