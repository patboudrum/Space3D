//! The city used by the instancing tests and the reference scene: one batch per prototype, each
//! with a full and a bare level.

use glam::{DVec3, Quat, Vec3};
use space3d_gen::{CityParams, ParamValue, Recipe, city_layout};
use space3d_render::{Instance, InstanceBatch};

use super::{batch, instance, level};

pub fn building(windows: f64, seed: u64) -> space3d_mesh::FlatMesh {
    let mut recipe = Recipe::new("building", seed).unwrap();
    recipe.params.set("windows", ParamValue::Float(windows));
    recipe.params.set("bands", ParamValue::Float(windows));
    recipe
        .params
        .set("beacons", ParamValue::Bool(windows > 0.0));
    recipe.generate().unwrap().flat_mesh()
}

/// A city of `blocks`² blocks drawn as one batch per prototype (each with three levels).
pub fn city_scene(
    blocks: u32,
) -> (
    Vec<InstanceBatch>,
    CityParams,
    Vec<(u64, space3d_mesh::FlatMesh)>,
) {
    let params = CityParams {
        blocks,
        ..CityParams::default()
    };
    let placements = city_layout(&params, 42).unwrap();
    let mut meshes = Vec::new();
    let mut batches = Vec::new();
    for variant in 0..params.variants {
        let (full, bare) = (100 + u64::from(variant) * 2, 101 + u64::from(variant) * 2);
        meshes.push((full, building(0.5, u64::from(variant))));
        meshes.push((bare, building(0.0, u64::from(variant))));
        let instances: Vec<Instance> = placements
            .iter()
            .filter(|p| p.variant == variant)
            .map(|p| {
                let [sx, sy, sz] = p.scale.map(|s| s as f32);
                instance(
                    DVec3::new(p.position[0], 0.0, p.position[1]),
                    Quat::from_rotation_y(p.yaw as f32),
                    Vec3::new(sx, sy, sz),
                )
            })
            .collect();
        batches.push(batch(
            vec![level(full, 150.0), level(bare, 25.0)],
            instances,
        ));
    }
    (batches, params, meshes)
}
