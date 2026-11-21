use std::io::{Error, ErrorKind};
use std::path::PathBuf;

use space3d_core::{MeshError, ProjectError, SceneError};
use space3d_i18n::Language;
use space3d_io::{ModelIoError, ModelLimit, ModelProblem, ProjectIoError};

use super::*;

fn path() -> PathBuf {
    PathBuf::from("/data/ship.s3d")
}

fn io(kind: ErrorKind) -> Error {
    Error::new(kind, "system said so")
}

/// The kinds that have a sentence of their own, plus one that has not.
fn io_kinds() -> Vec<ErrorKind> {
    vec![
        ErrorKind::NotFound,
        ErrorKind::PermissionDenied,
        ErrorKind::AlreadyExists,
        ErrorKind::IsADirectory,
        ErrorKind::NotADirectory,
        ErrorKind::StorageFull,
        ErrorKind::ReadOnlyFilesystem,
        ErrorKind::InvalidData,
        ErrorKind::TimedOut,
    ]
}

fn every_project_error() -> Vec<ProjectError> {
    vec![
        ProjectError::Malformed("expected value at line 1".into()),
        ProjectError::NotAProject,
        ProjectError::MissingVersion,
        ProjectError::TooOld { found: 2, min: 5 },
        ProjectError::TooNew {
            found: 99,
            current: 28,
        },
        ProjectError::Migration {
            from: 7,
            reason: "no such field".into(),
        },
        ProjectError::Invalid("duplicate node id".into()),
        ProjectError::NonFinite(12),
    ]
}

fn every_model_error() -> Vec<ModelIoError> {
    let mut all = vec![
        ModelIoError::UnsupportedFormat(path()),
        ModelIoError::FileTooLarge {
            path: path(),
            size: 600 * 1024 * 1024,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::ObjVertex { line: 3 },
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::ObjFaceIndex { line: 4 },
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::ObjFaceIndexZero { line: 5 },
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::ObjFaceUndefinedVertex { line: 6 },
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::ObjFaceTooShort { line: 7 },
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::GltfParser("invalid value at /nodes/0".into()),
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::GltfReaderFailed,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::NodesTooDeep,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::TransformNotFinite,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::IndexOutOfRange,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::BinaryChunkMissing,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::DataUriNotBase64,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::BadBase64,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::BadBufferUri("a%zz.bin".into()),
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::BufferUriNotRelative("../a.bin".into()),
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::BufferTooShort { index: 2 },
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::StlTruncated,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::StlVertex { line: 8 },
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::StlVertexCount { count: 4 },
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::PlyHeader,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::PlyFormat("ascii_2".into()),
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::PlyTruncated,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::PlyBadValue,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::PlyNoPosition,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::PlyNoFaces,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::PlyFaceBeforeVertex,
        },
        ModelIoError::Invalid {
            path: path(),
            problem: ModelProblem::PlyIndexOutOfRange,
        },
        ModelIoError::NothingToImport,
        ModelIoError::NothingToExport,
        ModelIoError::NothingInSelection,
        ModelIoError::InvalidUnit { unit: 0.0 },
        ModelIoError::Mesh(MeshError::TooLarge),
        ModelIoError::NotFinite { node: None },
        ModelIoError::NotFinite {
            node: Some("Hull".into()),
        },
        ModelIoError::Encode("recursion limit".into()),
    ];
    all.extend(
        [
            ModelLimit::Vertices,
            ModelLimit::Faces,
            ModelLimit::Geometry,
        ]
        .map(ModelIoError::TooLarge),
    );
    all.extend(io_kinds().into_iter().map(|kind| ModelIoError::Io {
        path: path(),
        source: io(kind),
    }));
    all
}

/// One of every failure, with the English message it would log.
fn every_failure() -> Vec<FileFailure> {
    let mut all: Vec<FileFailure> = every_project_error()
        .into_iter()
        .map(|source| {
            ProjectIoError::Project {
                path: path(),
                source,
            }
            .into()
        })
        .collect();
    all.extend(io_kinds().into_iter().map(|kind| {
        FileFailure::from(ProjectIoError::Io {
            path: path(),
            source: io(kind),
        })
    }));
    all.extend(every_model_error().into_iter().map(FileFailure::from));
    all.push(SceneError::TooManyNodes { count: 5, limit: 3 }.into());
    all.push(FileFailure::WorkerStart(io(ErrorKind::OutOfMemory)));
    all.push(FileFailure::WorkerStopped);
    all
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
        for failure in every_failure() {
            let text = file_failure(&failure);
            assert!(!text.is_empty(), "{language:?}: {failure:?}");
            assert!(
                !text.contains("error-"),
                "{language:?}: no text for {failure:?}: {text}"
            );
            assert!(!text.contains("{ $"), "{language:?}: unfilled {text}");
            for sentence in [
                open_failed(&failure),
                save_failed(&failure),
                import_failed(&failure),
                export_failed(&failure),
            ] {
                assert!(sentence.contains(&text), "{sentence}");
            }
        }
    });
}

#[test]
fn the_french_text_is_not_the_english_message() {
    space3d_i18n::set_language(Language::Fr);
    for failure in every_failure() {
        assert_ne!(file_failure(&failure), failure.to_string(), "{failure:?}");
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn no_two_failures_share_a_text() {
    in_both_languages(|language| {
        let mut seen = std::collections::BTreeMap::new();
        for failure in every_failure() {
            // A model and a project file fail the same way when the disk does.
            if matches!(failure, FileFailure::Model(ModelIoError::Io { .. })) {
                continue;
            }
            if let Some(other) = seen.insert(file_failure(&failure), format!("{failure:?}")) {
                panic!("{language:?}: {failure:?} and {other} read the same");
            }
        }
    });
}

#[test]
fn a_model_problem_is_worded_in_each_language() {
    let failure = |problem| {
        FileFailure::from(ModelIoError::Invalid {
            path: path(),
            problem,
        })
    };
    let bad_line = failure(ModelProblem::ObjFaceIndexZero { line: 12 });
    let quoted = failure(ModelProblem::BufferUriNotRelative("../a.bin".into()));
    space3d_i18n::set_language(Language::En);
    assert_eq!(
        import_failed(&bad_line),
        "Could not import: Invalid model file, /data/ship.s3d: line 12: face index 0 does not exist (indices start at 1)."
    );
    assert!(import_failed(&quoted).contains("\"../a.bin\""));
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(
        import_failed(&bad_line),
        "Échec de l'importation : Fichier de modèle invalide, /data/ship.s3d : ligne 12 : l'indice de face 0 n'existe pas (les indices commencent à 1)."
    );
    assert!(import_failed(&quoted).contains("« ../a.bin »"));
    space3d_i18n::set_language(Language::En);
}

#[test]
fn the_texts_carry_their_data() {
    space3d_i18n::set_language(Language::En);
    let project = |source| {
        FileFailure::from(ProjectIoError::Project {
            path: path(),
            source,
        })
    };
    assert_eq!(
        open_failed(&project(ProjectError::TooNew {
            found: 99,
            current: 28
        })),
        "Could not open: /data/ship.s3d: Project format 99 is newer than this version supports (28): update Space3D."
    );
    assert_eq!(
        open_failed(&project(ProjectError::TooOld { found: 2, min: 5 })),
        "Could not open: /data/ship.s3d: Project format 2 is too old (the oldest supported is 5)."
    );
    assert_eq!(
        open_failed(&project(ProjectError::Migration {
            from: 7,
            reason: "no such field".into()
        })),
        "Could not open: /data/ship.s3d: Cannot upgrade the project from format 7: no such field"
    );
    assert_eq!(
        open_failed(&project(ProjectError::NonFinite(12))),
        "Could not open: /data/ship.s3d: Node 12 has a non-finite number (NaN or infinity) in its transform or mesh."
    );
    assert_eq!(
        import_failed(
            &ModelIoError::FileTooLarge {
                path: path(),
                size: 600 * 1024 * 1024
            }
            .into()
        ),
        "Could not import: File too large: /data/ship.s3d (600 MiB, the limit is 512 MiB)."
    );
    assert_eq!(
        save_failed(
            &ProjectIoError::Io {
                path: path(),
                source: io(ErrorKind::PermissionDenied)
            }
            .into()
        ),
        "Could not save: Permission denied: /data/ship.s3d"
    );
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(
        open_failed(&project(ProjectError::NotAProject)),
        "Échec de l'ouverture : /data/ship.s3d : Ce fichier n'est pas un projet Space3D."
    );
    assert_eq!(
        export_failed(&ModelIoError::NothingToExport.into()),
        "Échec de l'exportation : La scène ne contient aucun maillage à exporter."
    );
    assert_eq!(
        export_failed(&ModelIoError::NothingInSelection.into()),
        "Échec de l'exportation : La sélection ne contient aucun maillage à exporter."
    );
    space3d_i18n::set_language(Language::En);
    assert_eq!(
        export_failed(&ModelIoError::NothingInSelection.into()),
        "Could not export: The selection holds no mesh to export."
    );
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(
        import_failed(&ModelIoError::TooLarge(ModelLimit::Faces).into()),
        format!(
            "Échec de l'importation : Modèle trop grand : plus de {} faces.",
            space3d_io::MAX_IMPORTED_FACES
        )
    );
    space3d_i18n::set_language(Language::En);
}

#[test]
fn an_unknown_kind_quotes_the_system_message() {
    space3d_i18n::set_language(Language::En);
    let text = file_failure(
        &ProjectIoError::Io {
            path: path(),
            source: io(ErrorKind::TimedOut),
        }
        .into(),
    );
    assert_eq!(text, "Cannot access /data/ship.s3d (system said so)");
}

#[test]
fn real_failures_of_the_io_layer_are_translated() {
    let dir = std::env::temp_dir().join(format!("space3d-file-errors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let garbage = dir.join("garbage.s3d");
    std::fs::write(&garbage, "not json at all").unwrap();
    space3d_i18n::set_language(Language::Fr);
    let missing = space3d_io::load_project(&dir.join("missing.s3d")).unwrap_err();
    assert!(file_failure(&missing.into()).starts_with("Fichier ou dossier introuvable"));
    let folder = space3d_io::load_project(&dir).unwrap_err();
    assert!(
        file_failure(&folder.into()).starts_with("C'est un dossier"),
        "reading a folder"
    );
    let bad = space3d_io::load_project(&garbage).unwrap_err();
    assert!(file_failure(&bad.into()).contains("Fichier de projet mal formé"));
    let model = space3d_io::import_model(&dir.join("a.fbx")).unwrap_err();
    assert!(file_failure(&model.into()).starts_with("Type de fichier non pris en charge"));
    // Files our own readers refuse for what is inside them.
    let obj = dir.join("broken.obj");
    std::fs::write(&obj, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\n").unwrap();
    let error = space3d_io::import_model(&obj).unwrap_err();
    let text = file_failure(&error.into());
    assert!(
        text.contains("ligne 4 : la face utilise un sommet"),
        "{text}"
    );
    let gltf = dir.join("escape.gltf");
    std::fs::write(
        &gltf,
        r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"../a.bin","byteLength":4}]}"#,
    )
    .unwrap();
    let error = space3d_io::import_model(&gltf).unwrap_err();
    let text = file_failure(&error.into());
    assert!(text.contains("chemin relatif simple"), "{text}");
    space3d_i18n::set_language(Language::En);
    let _ = std::fs::remove_dir_all(dir);
}
