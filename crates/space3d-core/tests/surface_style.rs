//! Generated surfaces become materials: glowing windows, coloured lights, in one undo step.

use space3d_core::{
    AddNode, History, Material, MaterialId, MaterialTarget, NodeId, NodeKind, PrimitiveKind,
    Recipe, Scene, SetGenerated, SetMaterial, Surface, generate_mesh, scene_from_json,
    scene_to_json,
};

struct World {
    scene: Scene,
    history: History,
}

impl World {
    fn new() -> Self {
        Self {
            scene: Scene::new(),
            history: History::default(),
        }
    }

    fn add(&mut self, recipe: &Recipe) -> NodeId {
        let id = self.scene.allocate_id();
        let mesh = generate_mesh(recipe).unwrap().named(names());
        let add = AddNode::new(id, "Ship", NodeKind::Mesh(PrimitiveKind::Cube))
            .with_generated(recipe.clone(), mesh);
        self.history.execute(&mut self.scene, add).unwrap();
        id
    }

    fn regenerate(&mut self, id: NodeId, recipe: &Recipe) {
        let mesh = generate_mesh(recipe).unwrap().named(names());
        self.history
            .execute(&mut self.scene, SetGenerated::new(id, recipe.clone(), mesh))
            .unwrap();
    }

    fn named(&self, name: &str) -> Option<MaterialId> {
        self.scene
            .materials()
            .find(|(_, m)| m.name == name)
            .map(|(id, _)| id)
    }
}

fn names() -> Vec<(Surface, String)> {
    vec![
        (Surface::Glow, "Moteurs".to_owned()),
        (Surface::Hull, "Coque".to_owned()),
    ]
}

fn ship(seed: u64) -> Recipe {
    Recipe::new("ship", seed).unwrap()
}

#[test]
fn adding_a_ship_creates_its_materials_in_one_undo_step() {
    let mut w = World::new();
    let id = w.add(&ship(3));
    let node = w.scene.node(id).unwrap();
    // One material per surface used: hull, trim, window, port, starboard, glow, beacon.
    assert_eq!(w.scene.material_count(), 7);
    assert_eq!(node.material, w.named("Coque"));
    assert!(!node.face_materials.is_empty());
    // Faces got the right looks: the glow material is emissive, on a face of the glow surface.
    let glow = w.named("Moteurs").unwrap();
    let m = w.scene.material(glow).unwrap();
    assert!(m.emission_strength > 1.0 && m.emission != [0.0; 3]);
    let surfaces = generate_mesh(&ship(3)).unwrap();
    for (&face, &mat) in &node.face_materials {
        let expected = match surfaces.surfaces()[face as usize] {
            Surface::Glow => Some(glow),
            _ => None,
        };
        if let Some(e) = expected {
            assert_eq!(mat, e);
        }
    }

    assert_eq!(w.history.undo_len(), 1);
    w.history.undo(&mut w.scene).unwrap();
    assert!(w.scene.node(id).is_none());
    assert_eq!(w.scene.material_count(), 0);
    w.history.redo(&mut w.scene).unwrap();
    assert_eq!(w.scene.material_count(), 7);
    assert_eq!(w.scene.node(id).unwrap().material, w.named("Coque"));
}

#[test]
fn a_reroll_reuses_materials_and_keeps_the_users_edits() {
    let mut w = World::new();
    let r = ship(1);
    let id = w.add(&r);
    let glow = w.named("Moteurs").unwrap();
    let mut edited: Material = w.scene.material(glow).unwrap().clone();
    edited.emission = [1.0, 0.0, 1.0];
    w.history
        .execute(&mut w.scene, SetMaterial::new(glow, edited))
        .unwrap();

    w.regenerate(id, &r.reroll().unwrap());
    assert_eq!(w.scene.material_count(), 7, "nothing was duplicated");
    assert_eq!(w.scene.material(glow).unwrap().emission, [1.0, 0.0, 1.0]);
    assert!(!w.scene.node(id).unwrap().face_materials.is_empty());

    w.history.undo(&mut w.scene).unwrap();
    assert_eq!(w.scene.material_count(), 7);
    assert_eq!(w.scene.node(id).unwrap().generator.as_ref().unwrap(), &r);
}

#[test]
fn the_users_object_material_wins_over_the_hull_look() {
    let mut w = World::new();
    let r = ship(2);
    let id = w.add(&r);
    let mine = w.scene.allocate_material_id();
    let mut add = space3d_core::AddMaterial::new(mine, Material::new("Mine"));
    w.history
        .execute(&mut w.scene, {
            add = add.assigned_to(MaterialTarget::object(id));
            add
        })
        .unwrap();
    w.regenerate(id, &r.reroll().unwrap());
    assert_eq!(w.scene.node(id).unwrap().material, Some(mine));
}

#[test]
fn a_model_without_labels_creates_no_material() {
    let mut w = World::new();
    w.add(&Recipe::new("pylon", 1).unwrap());
    assert_eq!(w.scene.material_count(), 0);
}

#[test]
fn ship_materials_survive_a_project_round_trip() {
    let mut w = World::new();
    let id = w.add(&ship(9));
    let text = scene_to_json(&w.scene).unwrap();
    let back = scene_from_json(&text).unwrap();
    assert_eq!(back.material_count(), 7);
    assert_eq!(
        back.node(id).unwrap().face_materials,
        w.scene.node(id).unwrap().face_materials
    );
    assert_eq!(scene_to_json(&back).unwrap(), text);
}
