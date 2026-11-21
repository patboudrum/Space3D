//! STL and PLY: round trips through real files, files as other tools write them, hostile ones.

mod common;

use std::path::Path;

use common::{TempDir, add};
use glam::{DQuat, DVec3};
use space3d_core::{History, NodeKind, PrimitiveKind, Scene, Transform};
use space3d_io::{
    ModelConvention, ModelIoError, ModelProblem, UpAxis, export_model, export_model_with,
    export_selection, import_model, import_model_with,
};

/// A stretched cube, a mirrored cylinder under a turned group, and a light-free scene otherwise.
fn sample() -> (Scene, f64) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let group = add(
        &mut scene,
        &mut history,
        "group",
        NodeKind::Group,
        None,
        Transform {
            translation: DVec3::new(1.0, 2.0, 3.0),
            rotation: DQuat::from_rotation_y(0.5),
            scale: DVec3::ONE,
        },
    );
    add(
        &mut scene,
        &mut history,
        "box",
        NodeKind::Mesh(PrimitiveKind::Cube),
        Some(group),
        Transform {
            scale: DVec3::new(2.0, 1.0, 0.5),
            ..Transform::from_translation(DVec3::new(0.0, 0.5, 0.0))
        },
    );
    add(
        &mut scene,
        &mut history,
        "mirrored",
        NodeKind::Mesh(PrimitiveKind::Cylinder),
        Some(group),
        Transform {
            scale: DVec3::new(-1.0, 1.0, 1.0),
            ..Transform::from_translation(DVec3::new(4.0, 0.0, 0.0))
        },
    );
    let volume = volume_of(&scene);
    (scene, volume)
}

/// The volume the scene shows: each mesh's own volume times the size of its world transform.
fn volume_of(scene: &Scene) -> f64 {
    scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| {
            let mesh = scene.node(id)?.mesh()?;
            Some(mesh.signed_volume() * scene.world_matrix(id)?.determinant().abs())
        })
        .sum()
}

fn faces_of(model: &space3d_io::ImportedModel) -> usize {
    model
        .roots
        .iter()
        .map(|r| r.mesh.as_ref().unwrap().face_count())
        .sum()
}

fn volume_of_model(model: &space3d_io::ImportedModel) -> f64 {
    model
        .roots
        .iter()
        .map(|r| r.mesh.as_ref().unwrap().signed_volume())
        .sum()
}

#[test]
fn stl_round_trip_keeps_shape_and_outward_winding() {
    let (scene, volume) = sample();
    let dir = TempDir::new("stl-rt");
    let path = dir.path("part.stl");
    let summary = export_model(&path, &scene).unwrap();
    assert_eq!(summary.meshes, 2);
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(bytes.len(), 84 + 50 * summary.faces, "binary STL size");
    // Every facet carries the unit normal its winding gives.
    let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    for facet in 0..summary.faces {
        let at = 84 + 50 * facet;
        let v = |k: usize| {
            DVec3::new(
                f64::from(float(at + 12 + 12 * k)),
                f64::from(float(at + 16 + 12 * k)),
                f64::from(float(at + 20 + 12 * k)),
            )
        };
        let written = DVec3::new(
            f64::from(float(at)),
            f64::from(float(at + 4)),
            f64::from(float(at + 8)),
        );
        let wound = (v(1) - v(0)).cross(v(2) - v(0)).normalize();
        assert!(
            (written - wound).length() < 1e-4,
            "facet {facet}: {written} vs {wound}"
        );
    }
    let model = import_model(&path).unwrap();
    assert_eq!(model.roots.len(), 1);
    assert_eq!(model.roots[0].name, "part");
    // Two closed solids (the mirrored one kept outward) welded into one mesh.
    let mesh = model.roots[0].mesh.as_ref().unwrap();
    assert!(mesh.is_closed());
    assert_eq!(mesh.face_count(), summary.faces);
    assert!(
        (volume_of_model(&model) - volume).abs() < 1e-3 * volume,
        "volume"
    );
}

#[test]
fn ply_round_trip_keeps_polygons() {
    let (scene, volume) = sample();
    let dir = TempDir::new("ply-rt");
    let path = dir.path("part.ply");
    let summary = export_model(&path, &scene).unwrap();
    let head = String::from_utf8_lossy(&std::fs::read(&path).unwrap()[..40]).into_owned();
    assert!(
        head.starts_with("ply\nformat binary_little_endian 1.0"),
        "{head}"
    );
    let model = import_model(&path).unwrap();
    // Quads and polygon caps stay polygons: one face per scene face, no triangulation.
    assert_eq!(faces_of(&model), summary.faces);
    let mesh = model.roots[0].mesh.as_ref().unwrap();
    assert!(mesh.is_closed());
    assert!(faces_of(&model) < 2 * 12 + 32 * 2, "kept as polygons");
    assert!(
        (volume_of_model(&model) - volume).abs() < 1e-3 * volume,
        "volume"
    );
}

#[test]
fn a_convention_and_a_selection_apply_to_both_formats() {
    let (scene, _) = sample();
    let dir = TempDir::new("stl-conv");
    let convention = ModelConvention {
        unit: 0.001,
        up: UpAxis::Z,
    };
    for name in ["c.stl", "c.ply"] {
        let path = dir.path(name);
        export_model_with(&path, &scene, &convention).unwrap();
        let plain = import_model(&path).unwrap();
        let back = import_model_with(&path, &convention).unwrap();
        let bounds = |m: &space3d_io::ImportedModel| {
            let mesh = m.roots[0].mesh.as_ref().unwrap();
            let t = &m.roots[0].transform;
            mesh.positions()
                .iter()
                .map(|&p| t.matrix().transform_point3(p))
                .fold(
                    (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
                    |(lo, hi), p| (lo.min(p), hi.max(p)),
                )
        };
        // Written in millimetres, read as metres it is 1000 times too big; read back, it fits.
        let (small_hi, big_hi) = (bounds(&back).1, bounds(&plain).1);
        assert!(big_hi.length() > 100.0 * small_hi.length(), "{name}");
    }
    let node = scene
        .walk()
        .into_iter()
        .find(|(id, _)| scene.node(*id).is_some_and(|n| n.name == "box"))
        .unwrap()
        .0;
    for name in ["s.stl", "s.ply"] {
        let summary = export_selection(&dir.path(name), &scene, node).unwrap();
        assert_eq!(summary.meshes, 1, "{name}");
    }
}

fn write(dir: &TempDir, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.path(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn problem(path: &Path) -> ModelProblem {
    match import_model(path) {
        Err(ModelIoError::Invalid { problem, .. }) => problem,
        other => panic!("expected a refused file, got {:?}", other.map(|_| ())),
    }
}

const TETRA_ASCII: &str = "solid tetra\n\
 facet normal 0 0 0\n outer loop\n vertex 0 0 0\n vertex 1 0 0\n vertex 0 1 0\n endloop\n endfacet\n\
 facet normal 0 0 0\n outer loop\n vertex 0 0 0\n vertex 0 0 1\n vertex 1 0 0\n endloop\n endfacet\n\
 facet normal 0 0 0\n outer loop\n vertex 0 0 0\n vertex 0 1 0\n vertex 0 0 1\n endloop\n endfacet\n\
 facet normal 0 0 0\n outer loop\n vertex 1 0 0\n vertex 0 0 1\n vertex 0 1 0\n endloop\n endfacet\n\
endsolid tetra\n";

#[test]
fn ascii_stl_gives_one_object_per_solid_and_welds_corners() {
    let dir = TempDir::new("stl-ascii");
    let two = format!("{TETRA_ASCII}{}", TETRA_ASCII.replace("tetra", "second"));
    let model = import_model(&write(&dir, "two.stl", two.as_bytes())).unwrap();
    let names: Vec<_> = model.roots.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["tetra", "second"]);
    for root in &model.roots {
        let mesh = root.mesh.as_ref().unwrap();
        assert_eq!((mesh.vertex_count(), mesh.face_count()), (4, 4));
        assert!(mesh.is_closed());
    }
    assert_eq!(model.summary.nodes, 2);
    // A `solid` without a name reads under the file's name.
    let bare = TETRA_ASCII.replace("solid tetra", "solid");
    let model = import_model(&write(&dir, "bare.stl", bare.as_bytes())).unwrap();
    assert_eq!(model.roots[0].name, "bare");
}

#[test]
fn a_binary_stl_whose_header_says_solid_is_still_binary() {
    let (scene, _) = sample();
    let dir = TempDir::new("stl-solid");
    let path = dir.path("a.stl");
    export_model(&path, &scene).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[..5].copy_from_slice(b"solid");
    let model = import_model(&write(&dir, "b.stl", &bytes)).unwrap();
    assert_eq!(model.roots.len(), 1);
    // Trailing bytes after the last facet are ignored.
    bytes.extend_from_slice(&[0; 7]);
    assert!(import_model(&write(&dir, "c.stl", &bytes)).is_ok());
}

#[test]
fn bad_stl_files_are_refused_with_a_reason() {
    let dir = TempDir::new("stl-bad");
    let mut cut = vec![0u8; 84 + 50];
    cut[80] = 2; // two facets announced, one present
    assert_eq!(
        problem(&write(&dir, "cut.stl", &cut)),
        ModelProblem::StlTruncated
    );
    assert_eq!(
        problem(&write(&dir, "tiny.stl", b"hello")),
        ModelProblem::StlTruncated
    );
    let bad = TETRA_ASCII.replace("vertex 1 0 0\n endloop", "vertex 1 x 0\n endloop");
    assert_eq!(
        problem(&write(&dir, "num.stl", bad.as_bytes())),
        ModelProblem::StlVertex { line: 13 }
    );
    let odd = "solid a\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nvertex 5 5 5\nendsolid\n";
    assert_eq!(
        problem(&write(&dir, "odd.stl", odd.as_bytes())),
        ModelProblem::StlVertexCount { count: 4 }
    );
    let empty = write(&dir, "empty.stl", b"solid nothing\nendsolid nothing\n");
    assert!(matches!(
        import_model(&empty),
        Err(ModelIoError::NothingToImport)
    ));
    // A NaN corner cannot be welded or drawn.
    let mut nan = vec![0u8; 84 + 50];
    nan[80] = 1;
    nan[96..100].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(matches!(
        import_model(&write(&dir, "nan.stl", &nan)),
        Err(ModelIoError::NotFinite { node: None })
    ));
}

const QUAD_PLY: &str = "ply\nformat ascii 1.0\ncomment made by hand\nobj_info anything\n\
element vertex 4\nproperty float x\nproperty float y\nproperty float z\n\
property uchar red\nproperty uchar green\nproperty uchar blue\nproperty float nx\n\
element face 1\nproperty list uchar int vertex_indices\nproperty int flags\n\
element edge 1\nproperty int a\nproperty int b\nend_header\n\
0 0 0 255 0 0 0\n1 0 0 0 255 0 0\n1 1 0 0 0 255 0\n0 1 0 9 9 9 1\n\
4 0 1 2 3 7\n0 1\n";

#[test]
fn ascii_ply_skips_what_it_does_not_use() {
    let dir = TempDir::new("ply-ascii");
    let model = import_model(&write(&dir, "quad.ply", QUAD_PLY.as_bytes())).unwrap();
    let mesh = model.roots[0].mesh.as_ref().unwrap();
    assert_eq!((mesh.vertex_count(), mesh.face_count()), (4, 1));
    assert!((mesh.positions()[2] - DVec3::new(1.0, 1.0, 0.0)).length() < 1e-12);
    // Windows line endings, and `vertex_index` as some writers spell it.
    let crlf = QUAD_PLY
        .replace('\n', "\r\n")
        .replace("vertex_indices", "vertex_index");
    assert!(import_model(&write(&dir, "crlf.ply", crlf.as_bytes())).is_ok());
}

/// The same quad in binary, with doubles for positions and 16-bit indices.
fn quad_binary(big: bool) -> Vec<u8> {
    let name = if big {
        "binary_big_endian"
    } else {
        "binary_little_endian"
    };
    let mut out = format!(
        "ply\nformat {name} 1.0\nelement vertex 4\nproperty double x\nproperty double y\n\
property double z\nproperty uchar alpha\nelement face 1\n\
property list ushort ushort vertex_indices\nend_header\n"
    )
    .into_bytes();
    for p in [
        [0.0f64, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 3.0, 0.0],
        [0.0, 3.0, 0.0],
    ] {
        for v in p {
            out.extend_from_slice(&if big {
                v.to_be_bytes()
            } else {
                v.to_le_bytes()
            });
        }
        out.push(200);
    }
    let words: [u16; 5] = [4, 0, 1, 2, 3];
    for w in words {
        out.extend_from_slice(&if big {
            w.to_be_bytes()
        } else {
            w.to_le_bytes()
        });
    }
    out
}

#[test]
fn binary_ply_in_both_byte_orders() {
    let dir = TempDir::new("ply-bin");
    for (name, big) in [("le.ply", false), ("be.ply", true)] {
        let model = import_model(&write(&dir, name, &quad_binary(big))).unwrap();
        let mesh = model.roots[0].mesh.as_ref().unwrap();
        assert_eq!((mesh.vertex_count(), mesh.face_count()), (4, 1), "{name}");
        assert!(
            (mesh.positions()[2] - DVec3::new(2.0, 3.0, 0.0)).length() < 1e-12,
            "{name}"
        );
    }
}

#[test]
fn bad_ply_files_are_refused_with_a_reason() {
    let dir = TempDir::new("ply-bad");
    let check = |name: &str, bytes: &[u8], expected: ModelProblem| {
        assert_eq!(problem(&write(&dir, name, bytes)), expected, "{name}");
    };
    check("nohead.ply", b"hello\n", ModelProblem::PlyHeader);
    check(
        "nomagic.ply",
        b"format ascii 1.0\nend_header\n",
        ModelProblem::PlyHeader,
    );
    check(
        "fmt.ply",
        b"ply\nformat ebcdic 1.0\nend_header\n",
        ModelProblem::PlyFormat("ebcdic".into()),
    );
    check(
        "type.ply",
        b"ply\nformat ascii 1.0\nelement vertex 1\nproperty quad x\nend_header\n",
        ModelProblem::PlyHeader,
    );
    let index = QUAD_PLY.replace("4 0 1 2 3 7", "4 0 1 2 9 7");
    check(
        "index.ply",
        index.as_bytes(),
        ModelProblem::PlyIndexOutOfRange,
    );
    let short = QUAD_PLY.replace("4 0 1 2 3 7\n0 1\n", "");
    check("short.ply", short.as_bytes(), ModelProblem::PlyTruncated);
    let word = QUAD_PLY.replace("1 1 0 0 0 255 0", "1 1 zero 0 0 255 0");
    check("word.ply", word.as_bytes(), ModelProblem::PlyBadValue);
    let flat = QUAD_PLY.replace("property float z\n", "");
    check("xyz.ply", flat.as_bytes(), ModelProblem::PlyNoPosition);
    let nofaces = QUAD_PLY.replace("vertex_indices", "something");
    check("faces.ply", nofaces.as_bytes(), ModelProblem::PlyNoFaces);
    let order = "ply\nformat ascii 1.0\nelement face 0\nproperty list uchar int vertex_indices\n\
element vertex 0\nproperty float x\nproperty float y\nproperty float z\nend_header\n";
    check(
        "order.ply",
        order.as_bytes(),
        ModelProblem::PlyFaceBeforeVertex,
    );
    // Binary data cut short, and a list count that is not a count.
    let mut cut = quad_binary(false);
    cut.truncate(cut.len() - 3);
    check("cut.ply", &cut, ModelProblem::PlyTruncated);
    let mut count = quad_binary(false);
    let at = count.len() - 10;
    count[at..at + 2].copy_from_slice(&u16::MAX.to_le_bytes());
    check("count.ply", &count, ModelProblem::PlyTruncated);
}

#[test]
fn a_huge_declared_count_costs_nothing() {
    let dir = TempDir::new("ply-huge");
    // Billions of vertices announced, no data: refused at once, nothing allocated.
    let lie = "ply\nformat binary_little_endian 1.0\nelement vertex 4000000000\n\
property float x\nproperty float y\nproperty float z\nend_header\n";
    let result = import_model(&write(&dir, "lie.ply", lie.as_bytes()));
    assert!(matches!(
        result,
        Err(ModelIoError::TooLarge(_) | ModelIoError::Invalid { .. })
    ));
    // An element without properties is skipped however many it claims.
    let ghost = QUAD_PLY.replace(
        "element edge 1\nproperty int a\nproperty int b\n",
        "element ghost 4000000000\n",
    );
    let ghost = ghost.replace("0 1\n", "");
    assert!(import_model(&write(&dir, "ghost.ply", ghost.as_bytes())).is_ok());
}

#[test]
fn nothing_to_export_is_refused_and_writes_nothing() {
    let dir = TempDir::new("stl-none");
    for name in ["none.stl", "none.ply"] {
        let path = dir.path(name);
        assert!(matches!(
            export_model(&path, &Scene::new()),
            Err(ModelIoError::NothingToExport)
        ));
        assert!(!path.exists());
    }
}

/// A flat disc of `corners` corners, as an ASCII PLY (a polygon with that many corners).
fn disc_ply(corners: usize) -> String {
    let mut text = format!(
        "ply\nformat ascii 1.0\nelement vertex {corners}\nproperty float x\nproperty float y\n\
property float z\nelement face 1\nproperty list int int vertex_indices\nend_header\n"
    );
    for k in 0..corners {
        let a = std::f64::consts::TAU * k as f64 / corners as f64;
        text += &format!("{} {} 0\n", a.cos(), a.sin());
    }
    text += &format!("{corners}");
    for k in 0..corners {
        text += &format!(" {k}");
    }
    text + "\n"
}

#[test]
fn a_face_with_more_than_255_corners_is_written_as_triangles() {
    let dir = TempDir::new("ply-disc");
    let model = import_model(&write(&dir, "disc.ply", disc_ply(300).as_bytes())).unwrap();
    assert_eq!(model.roots[0].mesh.as_ref().unwrap().face_count(), 1);
    let mut scene = Scene::new();
    let command = space3d_core::ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    History::default().execute(&mut scene, command).unwrap();
    let path = dir.path("out.ply");
    export_model(&path, &scene).unwrap();
    let back = import_model(&path).unwrap();
    let mesh = back.roots[0].mesh.as_ref().unwrap();
    // 298 triangles of the fan, all in the same plane, the same area as the disc.
    assert_eq!(mesh.face_count(), 298);
    assert_eq!(mesh.vertex_count(), 300);
    // The largest corner count that still fits one byte stays whole.
    let whole = import_model(&write(&dir, "d255.ply", disc_ply(255).as_bytes())).unwrap();
    let mut scene = Scene::new();
    let command = space3d_core::ImportNodes::new(&mut scene, whole.roots, whole.materials).unwrap();
    History::default().execute(&mut scene, command).unwrap();
    export_model(&dir.path("o255.ply"), &scene).unwrap();
    let back = import_model(&dir.path("o255.ply")).unwrap();
    assert_eq!(back.roots[0].mesh.as_ref().unwrap().face_count(), 1);
}

#[test]
fn the_first_index_past_the_vertices_is_refused() {
    let dir = TempDir::new("ply-edge");
    let edge = QUAD_PLY.replace("4 0 1 2 3 7", "4 0 1 2 4 7");
    assert_eq!(
        problem(&write(&dir, "edge.ply", edge.as_bytes())),
        ModelProblem::PlyIndexOutOfRange
    );
}
