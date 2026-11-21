//! Unit and vertical axis of model files: what an import and an export do to the coordinates.

mod common;

use common::{TempDir, add};
use glam::{DQuat, DVec3};
use space3d_core::{History, ImportNodes, NodeId, NodeKind, PrimitiveKind, Scene, Transform};
use space3d_io::{
    ModelConvention, ModelIoError, UNIT_RANGE, UpAxis, export_model, export_model_with,
    export_selection_with, import_model, import_model_with,
};

const FILES: [&str; 3] = ["scene.glb", "scene.gltf", "scene.obj"];

fn cm_z_up() -> ModelConvention {
    ModelConvention {
        unit: 0.01,
        up: UpAxis::Z,
    }
}

/// Every mesh object's name with the distinct world positions of its corners, rounded, sorted.
fn shown(scene: &Scene) -> Vec<(String, Vec<DVec3>)> {
    scene
        .walk()
        .into_iter()
        .filter_map(|(id, _)| {
            let node = scene.node(id)?;
            let mesh = node.mesh()?;
            let world = scene.world_matrix(id)?;
            let mut corners: Vec<[i64; 3]> = mesh
                .faces()
                .flat_map(|f| mesh.face_vertices(f).to_vec())
                .map(|v| world.transform_point3(mesh.position(v)))
                .map(|p| [p.x, p.y, p.z].map(|c| (c * 1e3).round() as i64))
                .collect();
            corners.sort_unstable();
            corners.dedup();
            let corners = corners
                .into_iter()
                .map(|c| DVec3::from_array(c.map(|v| v as f64 / 1e3)))
                .collect();
            Some((node.name.clone(), corners))
        })
        .collect()
}

fn into_scene(model: space3d_io::ImportedModel) -> Scene {
    let mut scene = Scene::new();
    let command = ImportNodes::new(&mut scene, model.roots, model.materials).unwrap();
    History::default().execute(&mut scene, command).unwrap();
    scene
}

/// A tilted, stretched `hull` with a `fin` child, and a lone `ball`: every kind of local
/// transform at the top and below.
fn sample() -> (Scene, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let hull = add(
        &mut scene,
        &mut history,
        "hull",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform {
            translation: DVec3::new(1.0, 2.0, 3.0),
            rotation: DQuat::from_euler(glam::EulerRot::XYZ, 0.3, -0.7, 1.1),
            scale: DVec3::new(1.0, 2.0, 0.5),
        },
    );
    add(
        &mut scene,
        &mut history,
        "fin",
        NodeKind::Mesh(PrimitiveKind::Cone),
        Some(hull),
        Transform {
            translation: DVec3::new(0.0, 1.5, 0.2),
            rotation: DQuat::from_rotation_z(0.4),
            scale: DVec3::new(0.5, 0.5, 1.5),
        },
    );
    add(
        &mut scene,
        &mut history,
        "ball",
        NodeKind::Mesh(PrimitiveKind::Sphere),
        None,
        Transform::from_translation(DVec3::new(-5.0, 1.0, 4.0)),
    );
    (scene, hull)
}

fn assert_close(got: &[(String, Vec<DVec3>)], want: &[(String, Vec<DVec3>)], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: object count");
    for ((gn, g), (wn, w)) in got.iter().zip(want) {
        assert_eq!(gn, wn, "{what}: names");
        assert_eq!(g.len(), w.len(), "{what}: {gn}: corner count");
        for (a, b) in g.iter().zip(w) {
            assert!((*a - *b).length() < 2e-3, "{what}: {gn}: {a} vs {b}");
        }
    }
}

/// A one-triangle OBJ with distinct coordinates on each axis.
const TRIANGLE: &str = "o tri\nv 100 0 0\nv 0 200 0\nv 0 0 300\nf 1 2 3\n";

fn corners_of(scene: &Scene) -> Vec<DVec3> {
    shown(scene).remove(0).1
}

#[test]
fn an_import_scales_by_the_unit_and_stands_a_z_up_file_up() {
    let dir = TempDir::new("import");
    let path = dir.path("tri.obj");
    std::fs::write(&path, TRIANGLE).unwrap();

    let plain = into_scene(import_model(&path).unwrap());
    assert_eq!(
        corners_of(&plain),
        vec![
            DVec3::new(0.0, 0.0, 300.0),
            DVec3::new(0.0, 200.0, 0.0),
            DVec3::new(100.0, 0.0, 0.0)
        ],
        "default convention: untouched"
    );
    let metres = into_scene(
        import_model_with(
            &path,
            &ModelConvention {
                unit: 0.01,
                up: UpAxis::Y,
            },
        )
        .unwrap(),
    );
    assert_eq!(
        corners_of(&metres),
        vec![
            DVec3::new(0.0, 0.0, 3.0),
            DVec3::new(0.0, 2.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0)
        ],
        "centimetres to metres"
    );
    // Z up: the file's (x, y, z) lands at (x, z, -y).
    let upright = into_scene(import_model_with(&path, &cm_z_up()).unwrap());
    assert_eq!(
        corners_of(&upright),
        vec![
            DVec3::new(0.0, 0.0, -2.0),
            DVec3::new(0.0, 3.0, 0.0),
            DVec3::new(1.0, 0.0, 0.0)
        ],
        "z up, centimetres"
    );
    // The meshes themselves are not rewritten: only the top-level node carries the change.
    let node = upright.walk()[0].0;
    let transform = upright.node(node).unwrap().transform;
    assert!((transform.scale - DVec3::splat(0.01)).length() < 1e-12);
    assert!(
        (transform
            .rotation
            .angle_between(DQuat::from_rotation_x(-std::f64::consts::FRAC_PI_2)))
            < 1e-9
    );
}

#[test]
fn an_export_divides_by_the_unit_and_lays_a_z_up_file_down() {
    let mut scene = Scene::new();
    let mut history = History::default();
    add(
        &mut scene,
        &mut history,
        "tri",
        NodeKind::Mesh(PrimitiveKind::Cube),
        None,
        Transform::from_translation(DVec3::new(1.0, 2.0, 3.0)),
    );
    let dir = TempDir::new("export");
    let reference = corners_of(&scene);
    for file in FILES {
        let path = dir.path(file);
        export_model_with(&path, &scene, &cm_z_up()).unwrap();
        // Read back with no convention: what is in the file, as it is.
        let raw = corners_of(&into_scene(import_model(&path).unwrap()));
        let mut want: Vec<DVec3> = reference
            .iter()
            .map(|p| DVec3::new(p.x, -p.z, p.y) * 100.0)
            .collect();
        want.sort_by(|a, b| a.to_array().partial_cmp(&b.to_array()).unwrap());
        let mut raw = raw;
        raw.sort_by(|a, b| a.to_array().partial_cmp(&b.to_array()).unwrap());
        assert_eq!(raw.len(), want.len(), "{file}");
        for (a, b) in raw.iter().zip(&want) {
            assert!((*a - *b).length() < 2e-2, "{file}: {a} vs {b}");
        }
    }
}

#[test]
fn every_unit_and_axis_comes_back_where_it_started() {
    let (scene, _) = sample();
    let want = shown(&scene);
    let dir = TempDir::new("round");
    let conventions = [
        ModelConvention::SCENE,
        cm_z_up(),
        ModelConvention {
            unit: 0.001,
            up: UpAxis::Y,
        },
        ModelConvention {
            unit: 0.0254,
            up: UpAxis::Z,
        },
    ];
    for convention in conventions {
        for file in FILES {
            let path = dir.path(file);
            export_model_with(&path, &scene, &convention).unwrap();
            let back = into_scene(import_model_with(&path, &convention).unwrap());
            assert_close(&shown(&back), &want, &format!("{file} {convention:?}"));
        }
    }
}

#[test]
fn a_selection_is_written_in_the_requested_convention() {
    let (scene, hull) = sample();
    let want: Vec<_> = shown(&scene)
        .into_iter()
        .filter(|(name, _)| name != "ball")
        .collect();
    let dir = TempDir::new("selection");
    for file in FILES {
        let path = dir.path(file);
        export_selection_with(&path, &scene, hull, &cm_z_up()).unwrap();
        let back = into_scene(import_model_with(&path, &cm_z_up()).unwrap());
        assert_close(&shown(&back), &want, file);
    }
}

#[test]
fn an_export_leaves_the_scene_as_it_was() {
    let (scene, _) = sample();
    let before: Vec<_> = scene
        .walk()
        .into_iter()
        .map(|(id, _)| scene.node(id).unwrap().transform)
        .collect();
    let dir = TempDir::new("untouched");
    export_model_with(&dir.path("a.glb"), &scene, &cm_z_up()).unwrap();
    let after: Vec<_> = scene
        .walk()
        .into_iter()
        .map(|(id, _)| scene.node(id).unwrap().transform)
        .collect();
    assert_eq!(before, after);
}

#[test]
fn the_default_convention_writes_the_same_bytes_as_before() {
    let (scene, _) = sample();
    let dir = TempDir::new("default");
    for file in FILES {
        let (plain, with) = (dir.path(file), dir.path(&format!("with-{file}")));
        export_model(&plain, &scene).unwrap();
        export_model_with(&with, &scene, &ModelConvention::default()).unwrap();
        let strip = |p: &std::path::Path| {
            // The OBJ names its material library after itself.
            String::from_utf8_lossy(&std::fs::read(p).unwrap()).replace("with-", "")
        };
        assert_eq!(strip(&plain), strip(&with), "{file}");
    }
}

#[test]
fn a_unit_that_is_not_a_sensible_number_is_refused_and_nothing_is_written() {
    let (scene, hull) = sample();
    let dir = TempDir::new("bad");
    let source = dir.path("in.obj");
    std::fs::write(&source, TRIANGLE).unwrap();
    let bad = [
        0.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        UNIT_RANGE.0 / 2.0,
        UNIT_RANGE.1 * 2.0,
    ];
    for unit in bad {
        let convention = ModelConvention {
            unit,
            up: UpAxis::Y,
        };
        let out = dir.path("out.glb");
        assert!(matches!(
            import_model_with(&source, &convention),
            Err(ModelIoError::InvalidUnit { .. })
        ));
        assert!(matches!(
            export_model_with(&out, &scene, &convention),
            Err(ModelIoError::InvalidUnit { .. })
        ));
        assert!(matches!(
            export_selection_with(&out, &scene, hull, &convention),
            Err(ModelIoError::InvalidUnit { .. })
        ));
        assert!(!out.exists(), "unit {unit}: nothing written");
    }
    for unit in [UNIT_RANGE.0, 1.0, UNIT_RANGE.1] {
        let convention = ModelConvention {
            unit,
            up: UpAxis::Y,
        };
        assert!(
            import_model_with(&source, &convention).is_ok(),
            "{unit} is allowed"
        );
    }
}
