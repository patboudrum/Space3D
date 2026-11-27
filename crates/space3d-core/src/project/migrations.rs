//! Upgrades of older project documents, one function per format change.

use serde_json::Value;

/// Upgrades a document in place from version `N` to `N + 1`.
pub(super) type Migration = fn(&mut Value) -> Result<(), String>;

/// `MIGRATIONS[i]` upgrades version `MIN_SUPPORTED_VERSION + i` to the next one.
/// One function per format change.
pub(super) const MIGRATIONS: &[Migration] = &[
    v1_to_v2, v2_to_v3, v3_to_v4, v4_to_v5, v5_to_v6, v6_to_v7, v7_to_v8, v8_to_v9, v9_to_v10,
    v10_to_v11, v11_to_v12, v12_to_v13, v13_to_v14, v14_to_v15, v15_to_v16, v16_to_v17, v17_to_v18,
    v18_to_v19, v19_to_v20, v20_to_v21, v21_to_v22, v22_to_v23, v23_to_v24, v24_to_v25, v25_to_v26,
    v26_to_v27, v27_to_v28, v28_to_v29, v29_to_v30, v30_to_v31, v31_to_v32,
];

/// Version 2 added the optional `mesh` field of a node (an edited mesh). Version 1 documents are
/// valid version 2 documents as they are.
fn v1_to_v2(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 3 added the optional `modifiers` list of a node. Version 2 documents are valid
/// version 3 documents as they are.
fn v2_to_v3(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 4 added the material library (`materials`, `next_material`) and the optional
/// `material` / `face_materials` of a node. Version 3 documents are valid version 4 documents as
/// they are.
fn v3_to_v4(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 5 added the optional `generator` recipe of a node. Version 4 documents are valid
/// version 5 documents as they are.
fn v4_to_v5(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 6 added the `city` generator and the optional `surface_materials` of a node. Version 5
/// documents are valid version 6 documents as they are (a version 5 build cannot read a city,
/// hence the new version).
fn v5_to_v6(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 7 added the scene's `world` (starfield and nebula). Version 6 documents are valid
/// version 7 documents as they are: a missing `world` means the default one.
fn v6_to_v7(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 8 added the optional `planet` of a node. Version 7 documents are valid version 8
/// documents as they are.
fn v7_to_v8(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 9 added the atmosphere, clouds and city lights of a planet. A planet saved before had
/// none: they are written as 0 so it keeps the look it was saved with (a missing field in a
/// version 9 file means the usual value of the planet's kind instead).
fn v8_to_v9(doc: &mut Value) -> Result<(), String> {
    let nodes = doc
        .pointer_mut("/scene/nodes")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten();
    for planet in nodes.filter_map(|n| n.get_mut("planet")?.as_object_mut()) {
        for field in ["atmosphere", "clouds", "city_lights"] {
            planet.entry(field).or_insert(Value::from(0.0));
        }
    }
    Ok(())
}

/// Version 10 added the rings of a planet and the `moon` kind. Version 9 documents are valid
/// version 10 documents as they are: a planet without ring fields has no ring (a version 9 build
/// cannot read a moon, hence the new version).
fn v9_to_v10(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 11 added the optional `star` of a node. Version 10 documents are valid version 11
/// documents as they are (a version 10 build cannot read a star, hence the new version).
fn v10_to_v11(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 12 added `specular`, `clearcoat` and `clearcoat_roughness` to materials. A material
/// saved before has none of them: the reader gives it the plain dielectric values (4 % reflectance,
/// no coat), so version 11 documents are valid version 12 documents as they are.
fn v11_to_v12(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 13 added the procedural `hull` block to materials. A material saved before has none:
/// the reader gives it the "off" block, so version 12 documents are valid version 13 documents.
fn v12_to_v13(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 14 added the `emission_map` block to materials. A material saved before has none: the
/// reader gives it the uniform "solid" map, so version 13 documents are valid version 14 documents.
fn v13_to_v14(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 15 added the optional `light` of a node and the scene's `lens`. A document saved before
/// has neither: no light, and the default lens (29 mm, depth of field off), so version 14
/// documents are valid version 15 documents as they are.
fn v14_to_v15(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 16 added the scene's `fog`. A document saved before has none: the default fog, which is
/// off, so version 15 documents are valid version 16 documents as they are.
fn v15_to_v16(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 17 added the scene's `shadows`. A document saved before has none: the default, which is
/// off, so version 16 documents are valid version 17 documents as they are.
fn v16_to_v17(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 18 added the scene's `ao`. A document saved before has none: the default, which is
/// off, so version 17 documents are valid version 18 documents as they are.
fn v17_to_v18(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 19 added the scene's `post`. A document saved before has none: the default, which is
/// everything off, so version 18 documents are valid version 19 documents as they are.
fn v18_to_v19(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 20 added the optional `volume` of a group node. Version 19 documents are valid version
/// 20 documents as they are (a version 19 build cannot read a volume, hence the new version).
fn v19_to_v20(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 21 added the scene's optional `compositing` graph. A document saved before has none:
/// the starting graph, so version 20 documents are valid version 21 documents as they are.
fn v20_to_v21(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 22 added the optional `rotation_axis`, `angle` and `pivot` of an array modifier. A
/// document saved before has none: no rotation, so version 21 documents are valid version 22
/// documents as they are.
fn v21_to_v22(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 23 added the optional `merge` and `merge_distance` of an array modifier. A document
/// saved before has none: no welding, so version 22 documents are valid version 23 documents as
/// they are.
fn v22_to_v23(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 24 added the optional `offset` of a mirror modifier (the plane's position along its
/// axis). A document saved before has none: the plane through the origin, so version 23
/// documents are valid version 24 documents as they are.
fn v23_to_v24(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 25 added the optional `normal` of a mirror modifier (a free plane orientation). A
/// document saved before has none: the plane perpendicular to `axis`, so version 24 documents
/// are valid version 25 documents as they are.
fn v24_to_v25(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 26 added the optional `link` of a mirror modifier (a plane that follows another
/// object). A document saved before has none: version 25 documents are valid version 26 documents
/// as they are.
fn v25_to_v26(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 27 added the optional `clip` of a mirror modifier (cut at the plane before mirroring).
/// A document saved before has none (no clip): version 26 documents are valid version 27 documents
/// as they are.
fn v26_to_v27(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 28 added the `boolean` modifier (a boolean with another object). A document saved
/// before has none: version 27 documents are valid version 28 documents as they are.
fn v27_to_v28(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 29 added the `meshes` library of a scene and the optional `mesh_ref` of a node (a mesh
/// shared with other nodes, stored once). A document saved before has neither: every mesh is
/// inline, so version 28 documents are valid version 29 documents as they are.
fn v28_to_v29(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 30 added the optional `uvs` of a mesh (its own texture coordinates, one per corner). A
/// document saved before has none: version 29 documents are valid version 30 documents as they
/// are.
fn v29_to_v30(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 31 added the `images` library of a scene and the optional `base_map` of a material. A
/// document saved before has neither: no images, so version 30 documents are valid version 31
/// documents as they are.
fn v30_to_v31(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Version 32 added the optional `normals` of a mesh (its own shading normals, one per corner). A
/// document saved before has none: version 31 documents are valid version 32 documents as they
/// are.
fn v31_to_v32(_doc: &mut Value) -> Result<(), String> {
    Ok(())
}
