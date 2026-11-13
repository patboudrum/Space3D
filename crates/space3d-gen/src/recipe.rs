//! A [`Recipe`]: everything needed to rebuild a generated object.
//!
//! The recipe is what a project file stores next to the mesh, so it is also the on-disk format
//! of generated objects: keep its field names stable.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use space3d_mesh::HalfEdgeMesh;

use crate::generator::{GenError, Generator, find};
use crate::params::Params;
use crate::rng::{GenRng, fnv1a};
use crate::surface::Generated;

/// Generator id + seed + parameters + which of them re-roll must leave alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// Id of the generator (see [`crate::find`]).
    pub generator: String,
    /// Seed of the random stream.
    pub seed: u64,
    /// Parameter values.
    pub params: Params,
    /// Ids of the parameters kept as they are by [`Recipe::reroll`].
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub locked: BTreeSet<String>,
    /// `true` to keep the seed on re-roll (only the unlocked parameters change).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub seed_locked: bool,
}

impl Recipe {
    /// A fresh recipe: default parameters, nothing locked.
    pub fn new(generator: &str, seed: u64) -> Result<Self, GenError> {
        let def = find(generator).ok_or_else(|| GenError::UnknownGenerator(generator.into()))?;
        Ok(Self {
            generator: generator.to_owned(),
            seed,
            params: Params::defaults(def.schema()),
            locked: BTreeSet::new(),
            seed_locked: false,
        })
    }

    /// The generator this recipe names.
    pub fn definition(&self) -> Result<&'static dyn Generator, GenError> {
        find(&self.generator).ok_or_else(|| GenError::UnknownGenerator(self.generator.clone()))
    }

    /// Checks the recipe (known generator, valid parameters, locks on real parameters) and
    /// returns it with every parameter present.
    pub fn validated(&self) -> Result<Self, GenError> {
        let def = self.definition()?;
        let schema = def.schema();
        if let Some(id) = self
            .locked
            .iter()
            .find(|l| !schema.iter().any(|d| d.id == *l))
        {
            return Err(GenError::Recipe(format!(
                "cannot lock unknown parameter `{id}`"
            )));
        }
        Ok(Self {
            params: self.params.normalized(schema)?,
            ..self.clone()
        })
    }

    /// Builds the model. A pure function of the recipe (see [`Generator`]).
    pub fn generate(&self) -> Result<HalfEdgeMesh, GenError> {
        self.generate_surfaces().map(|g| g.mesh)
    }

    /// Like [`Recipe::generate`], also returning the [`Surface`](crate::Surface) of every face.
    pub fn generate_surfaces(&self) -> Result<Generated, GenError> {
        let recipe = self.validated()?;
        let generated = recipe
            .definition()?
            .generate(&recipe.params, &mut GenRng::new(recipe.seed))?;
        generated.mesh.validate()?;
        if generated.surfaces.len() != generated.mesh.face_count() {
            return Err(GenError::Recipe(
                "the generator labelled the wrong number of faces".into(),
            ));
        }
        Ok(generated)
    }

    /// The next variation: a new seed (unless locked) and new random values for every unlocked
    /// parameter. Deterministic — a function of the current seed and parameters only — so the
    /// sequence of variations is reproducible. Locking one parameter does not change what the
    /// others become.
    pub fn reroll(&self) -> Result<Self, GenError> {
        let recipe = self.validated()?;
        let schema = recipe.definition()?.schema();
        let fingerprint = fnv1a(format!("{:?}", recipe.params).as_bytes());
        let mut rng = GenRng::new(recipe.seed).fork("reroll", fingerprint);
        let seed = rng.next_u64();
        let mut next = recipe.clone();
        if !recipe.seed_locked {
            next.seed = seed;
        }
        for def in schema {
            // Draw for every parameter, locked or not, so the streams stay aligned.
            let value = def.random(&mut rng);
            if !recipe.locked.contains(def.id) {
                next.params.set(def.id, value);
            }
        }
        Ok(next)
    }
}
