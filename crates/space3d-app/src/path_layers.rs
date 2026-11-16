//! Cities and asteroid fields for the path tracer (P7.8): the buildings and rocks the viewport
//! draws by instancing become tracer objects that share one mesh per prototype, which the
//! tracer's two-level BVH stores once (so a city costs its prototypes' triangles, not its
//! buildings'). Always the most detailed level: the render has no level of detail.

use std::sync::Arc;

use glam::{DMat4, DQuat, DVec3};
use space3d_gen::{AsteroidModel, CityModel, Surface, asteroid_model, city_model};
use space3d_pathtracer::PtObject;
use space3d_ui::{MaterialId, SceneCity, SceneField};

use crate::viewport::object_id;

/// Palette index of a material (`None` = the node has none, which the tracer reads as 0).
pub type IndexOf<'a> = &'a dyn Fn(Option<MaterialId>) -> u32;

/// The buildings of `city`, built from its recipe. A city that cannot be built is reported
/// (log) and left out of the render.
pub fn city_objects(city: &SceneCity, index_of: IndexOf) -> Vec<PtObject> {
    match city.recipe.validated().and_then(|r| city_model(&r)) {
        Ok(model) => city_instances(&model, city, index_of),
        Err(err) => {
            tracing::error!("render: cannot build the city: {err}");
            Vec::new()
        }
    }
}

/// The rocks of `field`, built from its recipe (see [`city_objects`] for failures).
pub fn field_objects(field: &SceneField, index_of: IndexOf) -> Vec<PtObject> {
    match field.recipe.validated().and_then(|r| asteroid_model(&r)) {
        Ok(model) => field_instances(&model, field, index_of),
        Err(err) => {
            tracing::error!("render: cannot build the asteroid field: {err}");
            Vec::new()
        }
    }
}

/// One object per building: its prototype's mesh and face materials are shared by `Arc`.
pub(crate) fn city_instances(
    model: &CityModel,
    city: &SceneCity,
    index_of: IndexOf,
) -> Vec<PtObject> {
    let hull = index_of(city.material);
    let of_surface = |surface: Surface| {
        city.surfaces
            .iter()
            .find(|(s, _)| *s == surface)
            .map_or(hull, |&(_, m)| index_of(Some(m)))
    };
    let id = object_id(city.node);
    let prototypes: Vec<_> = model
        .variants
        .iter()
        .map(|v| {
            let faces: Arc<[u32]> = v.full.surfaces.iter().map(|&s| of_surface(s)).collect();
            (Arc::new(v.full.mesh.flat_mesh()), faces)
        })
        .collect();
    model
        .placements
        .iter()
        .filter_map(|p| {
            let (mesh, faces) = prototypes.get(p.variant as usize)?;
            let local = DMat4::from_scale_rotation_translation(
                DVec3::from(p.scale),
                DQuat::from_rotation_y(p.yaw),
                DVec3::new(p.position[0], 0.0, p.position[1]),
            );
            let mut object = PtObject::new(mesh.clone(), city.world * local, hull).with_id(id);
            object.face_materials = Some(faces.clone());
            Some(object)
        })
        .collect()
}

/// One object per rock: the mesh is shared by every rock of its model.
pub(crate) fn field_instances(
    model: &AsteroidModel,
    field: &SceneField,
    index_of: IndexOf,
) -> Vec<PtObject> {
    let material = index_of(field.material);
    let id = object_id(field.node);
    let meshes: Vec<_> = model
        .variants
        .iter()
        .map(|v| v.levels.first().map(|m| Arc::new(m.flat_mesh())))
        .collect();
    model
        .placements
        .iter()
        .filter_map(|p| {
            let mesh = meshes.get(p.variant as usize)?.as_ref()?;
            let [x, y, z, w] = p.rotation.map(f64::from);
            let local = DMat4::from_scale_rotation_translation(
                DVec3::from(p.scale.map(f64::from)),
                DQuat::from_xyzw(x, y, z, w),
                DVec3::from(p.position),
            );
            Some(PtObject::new(mesh.clone(), field.world * local, material).with_id(id))
        })
        .collect()
}

#[cfg(test)]
mod tests;
