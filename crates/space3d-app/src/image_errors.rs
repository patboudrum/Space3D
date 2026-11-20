//! The typed failures of a picture written by the application: the renderer's tiled export and
//! the PNG encoder, turned into what the interface translates.

use std::path::Path;

use space3d_io::ImageIoError;
use space3d_render::{ExportError, MAX_SAMPLES, MAX_SIDE};
use space3d_ui::{ImageFailure, TileFailure};

/// The renderer's export error, with the limits it names.
pub fn tile_failure(error: ExportError) -> ImageFailure {
    match error {
        ExportError::Size(width, height) => TileFailure::Size {
            width,
            height,
            max: MAX_SIDE,
        },
        ExportError::Samples(got) => TileFailure::Samples {
            got,
            max: MAX_SAMPLES,
        },
        ExportError::Limits(limit) => TileFailure::Limits(limit),
        ExportError::Readback => TileFailure::Readback,
        ExportError::Io(source) => TileFailure::Write(source),
    }
    .into()
}

/// What the PNG encoder said about `path`: the disk's refusal or the codec's own message.
pub fn png_failure(path: &Path, error: png::EncodingError) -> ImageFailure {
    match error {
        png::EncodingError::IoError(source) => ImageIoError::Io {
            path: path.to_path_buf(),
            source,
        },
        other => ImageIoError::Codec {
            format: "PNG",
            path: path.to_path_buf(),
            message: other.to_string(),
        },
    }
    .into()
}

/// The file system's refusal to create `path` (a file or a folder).
pub fn create_failure(path: &Path, source: std::io::Error) -> ImageFailure {
    ImageIoError::Io {
        path: path.to_path_buf(),
        source,
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};
    use std::path::PathBuf;

    #[test]
    fn every_renderer_error_keeps_its_data_and_its_limit() {
        let tile = |error| match tile_failure(error) {
            ImageFailure::Tiles(tile) => tile,
            other => panic!("{other:?}"),
        };
        assert!(matches!(
            tile(ExportError::Size(0, 9)),
            TileFailure::Size { width: 0, height: 9, max } if max == MAX_SIDE
        ));
        assert!(matches!(
            tile(ExportError::Samples(99)),
            TileFailure::Samples { got: 99, max } if max == MAX_SAMPLES
        ));
        assert!(matches!(
            tile(ExportError::Limits(512)),
            TileFailure::Limits(512)
        ));
        assert!(matches!(tile(ExportError::Readback), TileFailure::Readback));
        let kind = |e| match tile(ExportError::Io(Error::new(e, "x"))) {
            TileFailure::Write(source) => source.kind(),
            other => panic!("{other:?}"),
        };
        assert_eq!(kind(ErrorKind::StorageFull), ErrorKind::StorageFull);
    }

    #[test]
    fn a_png_failure_names_the_file_and_keeps_the_disk_kind() {
        let path = PathBuf::from("/data/ciel.png");
        let io = png_failure(
            &path,
            png::EncodingError::IoError(Error::new(ErrorKind::PermissionDenied, "no")),
        );
        let ImageFailure::Picture(ImageIoError::Io { path: at, source }) = io else {
            panic!("{io:?}")
        };
        assert_eq!(
            (at, source.kind()),
            (path.clone(), ErrorKind::PermissionDenied)
        );
        let codec = png_failure(&path, png::EncodingError::LimitsExceeded);
        assert!(matches!(
            codec,
            ImageFailure::Picture(ImageIoError::Codec { format: "PNG", .. })
        ));
    }
}
