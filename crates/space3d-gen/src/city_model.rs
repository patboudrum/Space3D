//! Everything a viewport needs to draw a city node: the building prototypes and where to put them.
//!
//! [`city_model`] is a pure function of the `city` recipe. It is the expensive part (tens of
//! prototype buildings and up to a million placements), so the editor runs it off the UI thread
//! and keeps the result until the recipe changes. Prototype `i` of `n` is taller than prototype
//! `i - 1`: the layout gives tall buildings to high variants, so every prototype is built at the
//! height its placements need and instances keep the proportions of their windows.

use crate::city::{CityParams, Placement, city_layout};
use crate::generator::GenError;
use crate::params::ParamValue;
use crate::recipe::Recipe;
use crate::rng::GenRng;
use crate::surface::Generated;

/// Heights the building generator accepts.
const BUILDING_HEIGHT: (f64, f64) = (6.0, 120.0);

/// One building prototype in two levels of detail.
#[derive(Debug, Clone)]
pub struct CityVariant {
    /// With lit windows, trim bands and beacons, labelled by surface.
    pub full: Generated,
    /// The same silhouette without windows, bands or beacons (a plain hull).
    pub bare: Generated,
    /// Height of both meshes, in world units.
    pub height: f64,
}

/// A city ready to be instanced.
#[derive(Debug, Clone)]
pub struct CityModel {
    /// The layout parameters the recipe stands for.
    pub params: CityParams,
    /// The prototypes, lowest first.
    pub variants: Vec<CityVariant>,
    /// Where the buildings go; `scale` is relative to the height of the chosen variant.
    pub placements: Vec<Placement>,
}

fn variant(params: &CityParams, seed: u64, index: u32) -> Result<CityVariant, GenError> {
    let mut rng = GenRng::new(seed).fork("variant", u64::from(index));
    let rank = (f64::from(index) + 0.5) / f64::from(params.variants);
    let height = (params.min_height + (params.max_height - params.min_height) * rank)
        .clamp(BUILDING_HEIGHT.0, BUILDING_HEIGHT.1);
    let mut recipe = Recipe::new("building", rng.next_u64())?;
    // The lowest prototypes are modular blocks, the others towers.
    let kind = if rank < 0.2 && params.variants >= 3 {
        "blocks"
    } else {
        "tower"
    };
    let set = |recipe: &mut Recipe, id: &str, value: ParamValue| recipe.params.set(id, value);
    set(&mut recipe, "kind", ParamValue::Choice(kind.into()));
    set(
        &mut recipe,
        "width",
        ParamValue::Float(params.prototype_width),
    );
    set(&mut recipe, "height", ParamValue::Float(height));
    set(&mut recipe, "modules", ParamValue::Int(rng.int_range(2, 5)));
    set(
        &mut recipe,
        "taper",
        ParamValue::Float(rng.range(0.04, 0.25)),
    );
    set(
        &mut recipe,
        "irregularity",
        ParamValue::Float(rng.range(0.15, 0.6)),
    );
    let (bands, windows) = (rng.range(0.3, 0.7), rng.range(0.45, 0.85));
    let beacons = rank > 0.5;
    let full = {
        set(&mut recipe, "bands", ParamValue::Float(bands));
        set(&mut recipe, "windows", ParamValue::Float(windows));
        set(&mut recipe, "beacons", ParamValue::Bool(beacons));
        recipe.generate_surfaces()?
    };
    // The silhouette must stay the same: only the labelled details are dropped.
    set(&mut recipe, "bands", ParamValue::Float(0.0));
    set(&mut recipe, "windows", ParamValue::Float(0.0));
    set(&mut recipe, "beacons", ParamValue::Bool(false));
    let bare = recipe.generate_surfaces()?;
    Ok(CityVariant { full, bare, height })
}

/// Builds the prototypes and the placements of a `city` recipe.
pub fn city_model(recipe: &Recipe) -> Result<CityModel, GenError> {
    if recipe.generator != crate::CITY_ID {
        return Err(GenError::Recipe(format!(
            "`{}` is not a city recipe",
            recipe.generator
        )));
    }
    let recipe = recipe.validated()?;
    let params = CityParams::from_params(&recipe.params);
    let mut placements = city_layout(&params, recipe.seed)?;
    let variants = (0..params.variants)
        .map(|i| variant(&params, recipe.seed, i))
        .collect::<Result<Vec<_>, _>>()?;
    for p in &mut placements {
        // The layout works with one reference height; each prototype has its own.
        let metres = p.height(params.prototype_height);
        p.scale[1] = metres / variants[p.variant as usize].height;
    }
    Ok(CityModel {
        params,
        variants,
        placements,
    })
}
