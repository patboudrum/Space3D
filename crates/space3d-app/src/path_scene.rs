//! The scene as the path tracer takes it: meshes, cities and asteroid fields, planets, stars,
//! lamps, haze, the sky and the camera of the viewport.

use std::collections::HashMap;
use std::sync::Arc;

use space3d_pathtracer::{
    DEFAULT_SMOOTH_ANGLE, ImageData, PtCamera, PtEmissionMap, PtHull, PtLight, PtMaterial,
    PtObject, PtPlanet, PtScene, PtStar, PtVolume,
};
use space3d_ui::{
    EmissionPattern, FogParams, ImageId, Material, MaterialId, SceneCity, SceneField, SceneImage,
    SceneLight, SceneObject, SceneVolume, ViewportView, WorldParams,
};

use crate::path_layers::{city_objects, field_objects};
use crate::viewport::object_id;

/// Everything the viewport shows that the tracer draws too. Owned, so that the scene can be
/// built on a worker thread (a city takes a while to generate).
pub struct SceneData {
    pub objects: Vec<SceneObject>,
    pub cities: Vec<SceneCity>,
    pub fields: Vec<SceneField>,
    pub materials: Vec<(MaterialId, Material)>,
    pub images: Vec<(ImageId, SceneImage)>,
    pub lights: Vec<SceneLight>,
    pub volumes: Vec<SceneVolume>,
    pub world: WorldParams,
    pub fog: FogParams,
}

/// The tracer's scene for `data`.
pub fn build(data: &SceneData) -> PtScene {
    // Palette index of a material: 0 is the built-in default look, then the library in order.
    let indices: HashMap<MaterialId, u32> = data
        .materials
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i as u32 + 1))
        .collect();
    let index_of =
        |id: Option<MaterialId>| id.and_then(|id| indices.get(&id).copied()).unwrap_or(0);
    // Layer of a picture: its place in the library.
    let layers: HashMap<ImageId, u32> = data
        .images
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i as u32))
        .collect();
    let mut scene = PtScene {
        materials: data
            .materials
            .iter()
            .map(|(_, m)| material(m, &layers))
            .collect(),
        images: data
            .images
            .iter()
            .map(|(_, image)| ImageData {
                size: [image.width(), image.height()],
                rgba: image.rgba().clone(),
            })
            .collect(),
        lights: data
            .lights
            .iter()
            .map(|l| PtLight {
                light: l.light,
                world: l.world,
            })
            .collect(),
        volumes: data
            .volumes
            .iter()
            .map(|v| PtVolume {
                shape: v.volume.shape,
                world: v.world,
                density: v.volume.density,
                color: v.volume.color,
                glow: v.volume.glow,
                edge: v.volume.edge,
                noise: v.volume.noise,
            })
            .collect(),
        world: Some(data.world),
        fog: data.fog,
        smooth_angle: DEFAULT_SMOOTH_ANGLE,
        ..PtScene::default()
    };
    for object in &data.objects {
        let id = object_id(object.node);
        if let Some(planet) = object.planet {
            scene.planets.push(PtPlanet {
                planet,
                world: object.world,
                id,
            });
        } else if let Some(star) = object.star {
            scene.stars.push(PtStar {
                star,
                world: object.world,
                id,
            });
        } else {
            let flat = object.mesh.flat_mesh();
            if flat.indices.is_empty() {
                continue;
            }
            let base = index_of(object.material);
            let mut placed = PtObject::new(Arc::new(flat), object.world, base).with_id(id);
            placed.face_materials = object.face_materials.as_ref().map(|faces| {
                faces
                    .iter()
                    .map(|&face| face.map_or(base, |id| index_of(Some(id))))
                    .collect()
            });
            scene.objects.push(placed);
        }
    }
    for city in &data.cities {
        scene.objects.extend(city_objects(city, &index_of));
    }
    for field in &data.fields {
        scene.objects.extend(field_objects(field, &index_of));
    }
    scene
}

/// The camera of the viewport view.
pub fn camera(view: &ViewportView) -> PtCamera {
    PtCamera {
        eye: view.eye,
        right: view.right,
        up: view.up,
        forward: view.forward,
        fov_y: 2.0 * view.tan_half_fov.atan(),
    }
}

/// A scene material as the tracer takes it (the emission colour carries its strength);
/// `layers` places its base colour picture in the scene's list of pictures.
fn material(m: &Material, layers: &HashMap<ImageId, u32>) -> PtMaterial {
    PtMaterial {
        base_color: m.base_color,
        metallic: m.metallic,
        roughness: m.roughness,
        specular: m.specular,
        emission: m.emission.map(|c| c * m.emission_strength),
        clearcoat: m.clearcoat,
        clearcoat_roughness: m.clearcoat_roughness,
        hull: PtHull {
            plates: m.hull.plates,
            plate_size: m.hull.plate_size,
            line_width: m.hull.line_width,
            variation: m.hull.variation,
            wear: m.hull.wear,
            dirt: m.hull.dirt,
            seed: m.hull.seed,
        },
        emission_map: PtEmissionMap {
            pattern: match m.emission_map.pattern {
                EmissionPattern::Solid => 0,
                EmissionPattern::Bands => 1,
                EmissionPattern::Windows => 2,
            },
            cell_size: m.emission_map.cell_size,
            aspect: m.emission_map.aspect,
            fill: m.emission_map.fill,
            lit: m.emission_map.lit,
            variation: m.emission_map.variation,
            seed: m.emission_map.seed,
        },
        base_map: m.base_map.and_then(|id| layers.get(&id).copied()),
        checker: m.checker,
        uv_scale: m.uv_scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    #[test]
    fn the_emission_carries_its_strength() {
        let mut m = Material::new("glow");
        m.emission = [1.0, 0.5, 0.0];
        m.emission_strength = 4.0;
        assert_eq!(material(&m, &HashMap::new()).emission, [4.0, 2.0, 0.0]);
    }

    #[test]
    fn the_camera_keeps_the_field_of_view() {
        let view = ViewportView {
            eye: DVec3::new(1.0, 2.0, 3.0),
            right: DVec3::X,
            up: DVec3::Y,
            forward: DVec3::NEG_Z,
            tan_half_fov: 1.0,
        };
        let cam = camera(&view);
        assert!((cam.fov_y - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!((cam.eye, cam.forward), (view.eye, view.forward));
    }

    #[test]
    fn an_empty_scene_has_nothing_to_trace() {
        let world = WorldParams::default();
        let scene = build(&SceneData {
            objects: Vec::new(),
            cities: Vec::new(),
            fields: Vec::new(),
            materials: Vec::new(),
            images: Vec::new(),
            lights: Vec::new(),
            volumes: Vec::new(),
            world,
            fog: FogParams::default(),
        });
        assert!(scene.objects.is_empty() && scene.planets.is_empty() && scene.stars.is_empty());
        assert_eq!(scene.world, Some(world));
    }
}
