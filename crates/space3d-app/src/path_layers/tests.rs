use super::*;
use space3d_gen::{ParamValue, Recipe};

/// Two material ids of a scene: the palette indices 1 and 2.
fn ids() -> [MaterialId; 2] {
    let mut scene = space3d_core::Scene::new();
    [scene.allocate_material_id(), scene.allocate_material_id()]
}

fn city(blocks: i64, world: DMat4) -> SceneCity {
    let mut recipe = Recipe::new(space3d_gen::CITY_ID, 7).unwrap();
    recipe.params.set("blocks", ParamValue::Int(blocks));
    SceneCity {
        node: space3d_core::Scene::new().allocate_id(),
        recipe,
        world,
        material: None,
        surfaces: vec![(Surface::Window, ids()[0])],
    }
}

fn field(count: i64, world: DMat4) -> SceneField {
    let mut recipe = Recipe::new(space3d_gen::ASTEROIDS_ID, 3).unwrap();
    recipe.params.set("count", ParamValue::Int(count));
    SceneField {
        node: space3d_core::Scene::new().allocate_id(),
        recipe,
        world,
        material: Some(ids()[1]),
    }
}

/// Palette index: the first id is 1, the second 2, none 0.
fn index_of(id: Option<MaterialId>) -> u32 {
    let [first, second] = ids();
    match id {
        Some(id) if id == first => 1,
        Some(id) if id == second => 2,
        _ => 0,
    }
}

#[test]
fn a_city_becomes_one_object_per_building_sharing_its_prototypes() {
    let world = DMat4::from_translation(DVec3::new(50.0, 0.0, -20.0));
    let city = city(2, world);
    let model = city_model(&city.recipe.validated().unwrap()).unwrap();
    let objects = city_objects(&city, &index_of);
    assert_eq!(objects.len(), model.placements.len());
    assert!(objects.len() > 4);
    let id = object_id(city.node);
    assert!(objects.iter().all(|o| o.id == id));
    // Buildings of one prototype share its mesh and face materials (one tree in the BVH).
    let distinct = |key: fn(&PtObject) -> usize| {
        let mut keys: Vec<usize> = objects.iter().map(key).collect();
        keys.sort_unstable();
        keys.dedup();
        keys.len()
    };
    assert!(distinct(|o| Arc::as_ptr(&o.mesh) as usize) <= model.variants.len());
    assert!(
        distinct(|o| o.face_materials.as_ref().unwrap().as_ptr() as usize) <= model.variants.len()
    );
    // The node's matrix moves every building.
    let p = &model.placements[0];
    let at = objects[0].world.transform_point3(DVec3::ZERO);
    let want = DVec3::new(50.0 + p.position[0], 0.0, -20.0 + p.position[1]);
    assert!((at - want).length() < 1e-6, "{at:?} vs {want:?}");
}

#[test]
fn building_faces_take_the_material_of_their_surface() {
    let city = city(1, DMat4::IDENTITY);
    let model = city_model(&city.recipe.validated().unwrap()).unwrap();
    let objects = city_objects(&city, &index_of);
    let variant = model.placements[0].variant as usize;
    let faces = objects[0].face_materials.as_ref().unwrap();
    for (face, surface) in model.variants[variant].full.surfaces.iter().enumerate() {
        let want = if *surface == Surface::Window { 1 } else { 0 };
        assert_eq!(faces[face], want, "face {face} is {surface:?}");
    }
}

#[test]
fn an_asteroid_field_becomes_one_object_per_rock_with_the_nodes_material() {
    let field = field(40, DMat4::from_scale(DVec3::splat(2.0)));
    let objects = field_objects(&field, &index_of);
    assert_eq!(objects.len(), 40);
    assert!(objects.iter().all(|o| o.material == 2));
    let model = asteroid_model(&field.recipe.validated().unwrap()).unwrap();
    let p = &model.placements[0];
    let at = objects[0].world.transform_point3(DVec3::ZERO);
    assert!((at - DVec3::from(p.position) * 2.0).length() < 1e-6);
    // Rocks use the most detailed level, shared by every rock of a model.
    let full = model.variants[p.variant as usize].levels[0]
        .flat_mesh()
        .indices
        .len();
    assert_eq!(objects[0].mesh.indices.len(), full);
    let meshes: std::collections::HashSet<_> = objects
        .iter()
        .map(|o| Arc::as_ptr(&o.mesh) as usize)
        .collect();
    assert!(meshes.len() <= model.variants.len());
}

#[test]
fn a_recipe_that_cannot_be_built_leaves_the_layer_out() {
    let mut bad = city(1, DMat4::IDENTITY);
    bad.recipe.generator = "nonsense".into();
    assert!(city_objects(&bad, &index_of).is_empty());
}
