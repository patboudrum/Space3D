//! What an OBJ export names: object lines and the material library.

use std::collections::{HashMap, HashSet};

use space3d_core::{MaterialId, Scene};

use crate::mtl;

/// A name that fits on one OBJ line.
pub(crate) fn line_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() { '_' } else { c })
        .collect();
    let clean = clean.trim();
    if clean.is_empty() { "Object" } else { clean }.to_owned()
}

/// The materials written so far, under names that are unique and free of spaces.
#[derive(Default)]
pub(crate) struct Library {
    pub names: HashMap<MaterialId, String>,
    taken: HashSet<String>,
    pub order: Vec<MaterialId>,
}

impl Library {
    /// The name of material `id` in the library, adding it the first time. `None` if the scene
    /// has no such material.
    pub fn name(&mut self, scene: &Scene, id: MaterialId) -> Option<&str> {
        if !self.names.contains_key(&id) {
            let base = mtl::token(&scene.material(id)?.name);
            let mut name = base.clone();
            let mut n = 1;
            while name == mtl::NO_MATERIAL || !self.taken.insert(name.clone()) {
                n += 1;
                name = format!("{base}_{n}");
            }
            self.names.insert(id, name);
            self.order.push(id);
        }
        self.names.get(&id).map(String::as_str)
    }
}
