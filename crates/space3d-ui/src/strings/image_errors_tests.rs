use std::io::{Error, ErrorKind};
use std::path::PathBuf;

use space3d_compositor::{CompositeError, GraphError, LutError, NodeId};
use space3d_i18n::Language;
use space3d_io::ImageIoError;

use super::*;

fn path() -> PathBuf {
    PathBuf::from("/data/ciel.exr")
}

fn io(kind: ErrorKind) -> Error {
    Error::new(kind, "system said so")
}

fn every_lut_error() -> Vec<LutError> {
    vec![
        LutError::Read("stream did not contain valid UTF-8".into()),
        LutError::TooBig(200 * 1024 * 1024),
        LutError::Line {
            line: 7,
            reason: "expected three numbers".into(),
        },
        LutError::OneDimensional,
        LutError::NoSize,
        LutError::BadSize(500),
        LutError::Count {
            expected: 27,
            found: 26,
        },
        LutError::BadDomain,
    ]
}

fn every_composite_error() -> Vec<CompositeError> {
    let mut all = vec![
        CompositeError::NoOutput,
        CompositeError::NoSource,
        CompositeError::MissingSource("depth".into()),
        CompositeError::SizeMismatch([640, 360], [320, 180]),
        CompositeError::BadImage("image".into(), 64, 36),
        CompositeError::Readback,
    ];
    all.extend(
        every_lut_error()
            .into_iter()
            .map(|reason| CompositeError::Lut {
                path: "looks/teal.cube".into(),
                reason,
            }),
    );
    all
}

fn every_picture_error() -> Vec<ImageIoError> {
    let mut all = vec![
        // Empty, too large, then a wrong number of values.
        ImageIoError::Size {
            width: 0,
            height: 9,
            expected: 0,
            got: 4,
        },
        ImageIoError::Size {
            width: 70_000,
            height: 9,
            expected: 2_520_000,
            got: 4,
        },
        ImageIoError::Size {
            width: 2,
            height: 2,
            expected: 16,
            got: 15,
        },
        ImageIoError::Codec {
            format: "OpenEXR",
            path: path(),
            message: "invalid header".into(),
        },
    ];
    all.extend(
        [
            ErrorKind::NotFound,
            ErrorKind::StorageFull,
            ErrorKind::TimedOut,
        ]
        .map(|kind| ImageIoError::Io {
            path: path(),
            source: io(kind),
        }),
    );
    all
}

fn every_tile_failure() -> Vec<TileFailure> {
    vec![
        TileFailure::Size {
            width: 0,
            height: 5,
            max: 16_384,
        },
        TileFailure::Samples { got: 99, max: 8 },
        TileFailure::Limits(512),
        TileFailure::Readback,
        TileFailure::Write(io(ErrorKind::StorageFull)),
    ]
}

/// One of every failure.
fn every_failure() -> Vec<ImageFailure> {
    let mut all: Vec<ImageFailure> = every_picture_error().into_iter().map(Into::into).collect();
    all.extend(every_composite_error().into_iter().map(ImageFailure::from));
    all.extend(every_tile_failure().into_iter().map(ImageFailure::from));
    all.extend(
        [
            PassesProblem::NeedGpu,
            PassesProblem::DrawFailed,
            PassesProblem::Pending,
        ]
        .map(ImageFailure::from),
    );
    all.extend([
        ImageFailure::NoRender,
        ImageFailure::NoPicture,
        ImageFailure::WorkerStart(io(ErrorKind::OutOfMemory)),
        ImageFailure::WorkerStopped,
    ]);
    all
}

fn every_graph_error() -> Vec<GraphError> {
    vec![
        GraphError::NoNode(NodeId(3)),
        GraphError::NoInput(NodeId(3), 2),
        GraphError::FromOutput(NodeId(4)),
        GraphError::Cycle {
            from: NodeId(1),
            to: NodeId(2),
        },
        GraphError::Parse("expected value at line 1".into()),
        GraphError::Version(99),
    ]
}

fn in_both_languages(check: impl Fn(Language)) {
    for language in [Language::Fr, Language::En] {
        space3d_i18n::set_language(language);
        check(language);
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn every_failure_has_a_text_in_both_languages() {
    in_both_languages(|language| {
        let mut texts: Vec<(String, String)> = every_failure()
            .iter()
            .map(|f| (image_failure(f), format!("{f:?}")))
            .collect();
        texts.extend(
            every_graph_error()
                .iter()
                .map(|e| (graph_error(e), format!("{e:?}"))),
        );
        for (text, what) in texts {
            assert!(!text.is_empty(), "{language:?}: {what}");
            assert!(
                !text.contains("error-"),
                "{language:?}: no text for {what}: {text}"
            );
            assert!(!text.contains("{ $"), "{language:?}: unfilled {text}");
        }
    });
}

#[test]
fn the_french_text_is_not_the_english_message() {
    space3d_i18n::set_language(Language::Fr);
    for failure in every_failure() {
        assert_ne!(image_failure(&failure), failure.to_string(), "{failure:?}");
    }
    for error in every_graph_error() {
        assert_ne!(graph_error(&error), error.to_string(), "{error:?}");
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn no_two_failures_share_a_text() {
    in_both_languages(|language| {
        let mut seen = std::collections::BTreeMap::new();
        for failure in every_failure() {
            // A picture and a tile fail the same way when the disk is full or the size is empty.
            if matches!(failure, ImageFailure::Tiles(_)) {
                continue;
            }
            if let Some(other) = seen.insert(image_failure(&failure), format!("{failure:?}")) {
                panic!("{language:?}: {failure:?} and {other} read the same");
            }
        }
    });
}

#[test]
fn the_texts_carry_their_data() {
    space3d_i18n::set_language(Language::En);
    let text = |failure: ImageFailure| image_failure(&failure);
    assert_eq!(
        text(CompositeError::SizeMismatch([640, 360], [320, 180]).into()),
        "Images of 640 × 360 and 320 × 180 pixels cannot be combined."
    );
    assert_eq!(
        text(CompositeError::MissingSource("depth".into()).into()),
        "The source image \"depth\" was not supplied."
    );
    assert_eq!(
        text(CompositeError::BadImage("image".into(), 64, 36).into()),
        "The source image \"image\" is not a valid 64 × 36 RGBA image."
    );
    assert_eq!(
        text(
            CompositeError::Lut {
                path: "looks/teal.cube".into(),
                reason: LutError::Count {
                    expected: 27,
                    found: 26
                }
            }
            .into()
        ),
        "LUT \"looks/teal.cube\": Expected 27 colours, found 26."
    );
    assert_eq!(
        text(
            CompositeError::Lut {
                path: "a.cube".into(),
                reason: LutError::TooBig(200 * 1024 * 1024)
            }
            .into()
        ),
        "LUT \"a.cube\": The file is too big for a LUT (200 MiB; maximum 96 MiB)."
    );
    assert_eq!(
        text(
            CompositeError::Lut {
                path: "a.cube".into(),
                reason: LutError::BadSize(500)
            }
            .into()
        ),
        "LUT \"a.cube\": LUT_3D_SIZE 500 is outside 2 to 129."
    );
    // An empty size and a wrong count of values read differently.
    assert_eq!(
        text(
            ImageIoError::Size {
                width: 0,
                height: 9,
                expected: 0,
                got: 4
            }
            .into()
        ),
        "A picture of 0 × 9 pixels is not valid (1 to 65535 pixels per side)."
    );
    assert_eq!(
        text(
            ImageIoError::Size {
                width: 2,
                height: 2,
                expected: 16,
                got: 15
            }
            .into()
        ),
        "A picture of 2 × 2 pixels needs 16 values, 15 given."
    );
    assert_eq!(
        text(TileFailure::Samples { got: 99, max: 8 }.into()),
        "99 samples per pixel is not valid (1 to 8)."
    );
    assert_eq!(
        text(
            ImageIoError::Io {
                path: path(),
                source: io(ErrorKind::StorageFull)
            }
            .into()
        ),
        "No space left on the device to write /data/ciel.exr."
    );
    assert_eq!(
        graph_unreadable(&GraphError::Cycle {
            from: NodeId(1),
            to: NodeId(2)
        }),
        "The project's compositing graph is unreadable (Connecting node 1 to node 2 would make the graph loop.): the starting graph replaces it."
    );
    assert_eq!(
        text(PassesProblem::NeedGpu.into()),
        "The passes need a render on the graphics card."
    );
    assert_eq!(
        text(PassesProblem::DrawFailed.into()),
        "The passes could not be drawn."
    );
    assert_eq!(
        text(PassesProblem::Pending.into()),
        "The passes are still being drawn."
    );
    assert_eq!(
        text(ImageFailure::NoRender),
        "There is no render to composite yet."
    );
    assert_eq!(
        text(ImageFailure::NoPicture),
        "There is no picture to save yet."
    );
    assert_eq!(
        text(ImageFailure::WorkerStopped),
        "The compositing calculation stopped."
    );
    assert_eq!(
        text(TileFailure::Limits(512).into()),
        "The graphics card's textures are too small for tiles with their margin (512 pixels)."
    );
    assert_eq!(
        text(CompositeError::NoSource.into()),
        "The graph reads no source image."
    );
    assert_eq!(
        text(CompositeError::Readback.into()),
        "Reading the result back from the graphics card failed."
    );
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(
        text(CompositeError::NoOutput.into()),
        "Le graphe n'a pas de nœud de sortie."
    );
    assert_eq!(
        crate::strings::image_failed(&ImageFailure::NoRender),
        "Échec de l'export de l'image : Il n'y a pas encore de rendu à composer."
    );
    space3d_i18n::set_language(Language::En);
}
