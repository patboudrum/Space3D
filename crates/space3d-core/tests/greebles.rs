//! Scattering greebles on a node: one undo-able step, original faces untouched.

use glam::DVec3;
use space3d_core::{
    AddMaterial, AddNode, AssignMaterial, GreebleStyle, History, Material, MaterialTarget, NodeId,
    NodeKind, PrimitiveKind, ScatterParams, Scene, SceneError, SetMesh, scatter_greebles,
    scatter_greebles_on,
};

fn scene_with_cube() -> (Scene, History, NodeId) {
    let mut scene = Scene::new();
    let mut history = History::default();
    let id = scene.allocate_id();
    history
        .execute(
            &mut scene,
            AddNode::new(id, "Cube", NodeKind::Mesh(PrimitiveKind::Cube)),
        )
        .unwrap();
    (scene, history, id)
}

fn top_face() -> u32 {
    let cube = PrimitiveKind::Cube.mesh();
    cube.faces()
        .find(|&f| cube.face_normal(f).dot(DVec3::Y) > 0.99)
        .unwrap()
        .index() as u32
}

fn params() -> ScatterParams {
    ScatterParams {
        density: 30.0,
        min_size: 0.05,
        max_size: 0.15,
        ..ScatterParams::default()
    }
}

#[test]
fn a_scatter_is_one_undo_step_and_leaves_the_original_faces_alone() {
    let (mut scene, mut history, id) = scene_with_cube();
    let before = PrimitiveKind::Cube.mesh().face_count();
    let edit = scatter_greebles(&scene, id, Some(top_face()), &params()).unwrap();
    assert!(scene.node(id).unwrap().edited.is_none(), "scene untouched");
    assert!(edit.parts > 0 && edit.mesh.face_count() > before);
    edit.mesh.validate().unwrap();

    let steps = history.undo_len();
    history
        .execute(&mut scene, SetMesh::new(id, edit.mesh))
        .unwrap();
    assert_eq!(history.undo_len(), steps + 1);
    history.undo(&mut scene).unwrap();
    assert!(
        scene.node(id).unwrap().edited.is_none(),
        "undo restores the primitive"
    );
}

#[test]
fn no_face_means_every_face_and_the_style_and_seed_matter() {
    let (scene, _, id) = scene_with_cube();
    let one = scatter_greebles(&scene, id, Some(top_face()), &params()).unwrap();
    let all = scatter_greebles(&scene, id, None, &params()).unwrap();
    assert!(all.parts > one.parts * 3, "{} vs {}", all.parts, one.parts);
    let vents = ScatterParams {
        style: GreebleStyle::Vents,
        ..params()
    };
    let other = scatter_greebles(&scene, id, None, &vents).unwrap();
    assert_ne!(other.mesh.face_count(), all.mesh.face_count());
    let again = scatter_greebles(&scene, id, None, &params()).unwrap();
    assert_eq!(
        all.mesh.positions(),
        again.mesh.positions(),
        "deterministic"
    );
}

#[test]
fn per_face_materials_survive_because_original_face_indices_do_not_move() {
    let (mut scene, mut history, id) = scene_with_cube();
    let steel = scene.allocate_material_id();
    history
        .execute(&mut scene, AddMaterial::new(steel, Material::new("Steel")))
        .unwrap();
    history
        .execute(
            &mut scene,
            AssignMaterial::new(MaterialTarget::face(id, top_face()), Some(steel)),
        )
        .unwrap();
    let edit = scatter_greebles(&scene, id, None, &params()).unwrap();
    history
        .execute(&mut scene, SetMesh::new(id, edit.mesh))
        .unwrap();
    assert_eq!(
        scene.node(id).unwrap().material_of_face(top_face()),
        Some(steel)
    );
}

#[test]
fn bad_requests_are_errors_and_the_scene_is_untouched() {
    let (mut scene, _, id) = scene_with_cube();
    let ghost = scene.allocate_id();
    assert!(matches!(
        scatter_greebles(&scene, id, Some(999), &params()),
        Err(SceneError::Generation(_))
    ));
    let bad = ScatterParams {
        density: -1.0,
        ..params()
    };
    assert!(matches!(
        scatter_greebles(&scene, id, None, &bad),
        Err(SceneError::Generation(_))
    ));
    assert!(matches!(
        scatter_greebles(&scene, ghost, None, &params()),
        Err(SceneError::NotFound(_))
    ));
    assert!(scene.node(id).unwrap().edited.is_none());
}

#[test]
fn several_faces_get_parts_on_each_and_a_face_listed_twice_counts_once() {
    let (scene, _, id) = scene_with_cube();
    let top = top_face();
    let other = (top + 1) % 6;
    let one = scatter_greebles_on(&scene, id, &[top], &params()).unwrap();
    let two = scatter_greebles_on(&scene, id, &[top, other], &params()).unwrap();
    assert!(two.parts > one.parts, "{} vs {}", two.parts, one.parts);
    let all = scatter_greebles_on(&scene, id, &[], &params()).unwrap();
    assert!(all.parts > two.parts, "an empty list means every face");

    let twice = scatter_greebles_on(&scene, id, &[top, other, top], &params()).unwrap();
    assert_eq!(twice.mesh.positions(), two.mesh.positions());
    let reversed = scatter_greebles_on(&scene, id, &[other, top], &params()).unwrap();
    assert_eq!(
        reversed.mesh.positions(),
        two.mesh.positions(),
        "the order of the selection does not change the result"
    );
    // A single face through either entry point is the same scatter.
    let via_option = scatter_greebles(&scene, id, Some(top), &params()).unwrap();
    assert_eq!(via_option.mesh.positions(), one.mesh.positions());
}

#[test]
fn a_missing_face_among_several_is_refused() {
    let (scene, _, id) = scene_with_cube();
    assert!(matches!(
        scatter_greebles_on(&scene, id, &[top_face(), 999], &params()),
        Err(SceneError::Generation(_))
    ));
}
