//! Rebuilds a [`Scene`] from the plain structures of a project file, checking every reference.

use super::*;

pub(super) fn build_scene(data: SceneDoc, deferred: bool) -> Result<Scene, ProjectError> {
    let mut scene = Scene::new();
    scene.set_deferred_booleans(deferred);
    if data.materials.len() > crate::material::MAX_MATERIALS {
        return Err(ProjectError::Invalid("too many materials".into()));
    }
    if data.images.len() > crate::image_library::MAX_IMAGES {
        return Err(ProjectError::Invalid("too many images".into()));
    }
    for doc in &data.images {
        let (id, image) = doc.to_image()?;
        if scene.images.insert(id, image).is_some() {
            return Err(ProjectError::Invalid(format!(
                "duplicate image id {}",
                id.raw()
            )));
        }
        scene.raise_next_image(id.raw().saturating_add(1));
    }
    scene.raise_next_image(data.next_image);
    for doc in &data.materials {
        let (id, material) = doc.to_material()?;
        if let Some(image) = material.base_map
            && !scene.images.contains_key(&image)
        {
            return Err(ProjectError::Invalid(format!(
                "material {} uses unknown image {}",
                id.raw(),
                image.raw()
            )));
        }
        if scene.materials.insert(id, material).is_some() {
            return Err(ProjectError::Invalid(format!(
                "duplicate material id {}",
                id.raw()
            )));
        }
        scene.raise_next_material(id.raw().saturating_add(1));
    }
    scene.raise_next_material(data.next_material);
    scene.world = data.world.to_world()?;
    scene.lens = data.lens.to_lens()?;
    scene.fog = data.fog.to_fog()?;
    scene.shadows = data.shadows.to_shadows()?;
    scene.ao = data.ao.to_ao()?;
    scene.post = data.post.to_post()?;
    if let Some(graph) = data.compositing {
        crate::compositing_command::check(&graph)
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        scene.compositing = Some(graph);
    }
    let library = mesh_doc::load_library(&data.meshes)?;
    for n in data.nodes {
        let numbers = [&n.translation[..], &n.rotation[..], &n.scale[..]].concat();
        if numbers.iter().any(|v| !v.is_finite()) {
            return Err(ProjectError::Invalid(format!(
                "node {} has a non-finite transform",
                n.id
            )));
        }
        let rotation = DQuat::from_array(n.rotation);
        if rotation.length_squared() < 1e-12 {
            return Err(ProjectError::Invalid(format!(
                "node {} has a null rotation",
                n.id
            )));
        }
        let kind = parse_kind(&n.kind)?;
        let mut node = Node::new(NodeId::from_raw(n.id), n.name.clone(), kind);
        if let Some(mesh) = mesh_doc::node_mesh(n.id, n.mesh.as_ref(), n.mesh_ref, &library)? {
            if !matches!(kind, NodeKind::Mesh(_)) {
                return Err(ProjectError::Invalid(format!(
                    "node {} has a mesh but is not a mesh node",
                    n.id
                )));
            }
            node.edited = Some(mesh);
        }
        if !n.modifiers.is_empty() {
            if !matches!(kind, NodeKind::Mesh(_)) {
                return Err(ProjectError::Invalid(format!(
                    "node {} has modifiers but is not a mesh node",
                    n.id
                )));
            }
            node.modifiers = n
                .modifiers
                .iter()
                .map(|m| m.to_modifier(n.id))
                .collect::<Result<_, _>>()?;
            // A modifier that cannot apply to the stored mesh is skipped, as after any edit.
            node.refresh_evaluation();
        }
        if let Some(recipe) = &n.generator {
            if node.edited.is_none() {
                return Err(ProjectError::Invalid(format!(
                    "node {} has a generator but no mesh",
                    n.id
                )));
            }
            // The stored mesh is kept as it is; the recipe must still be one this build knows.
            node.generator = Some(
                recipe
                    .validated()
                    .map_err(|e| ProjectError::Invalid(format!("node {}: {e}", n.id)))?,
            );
        }
        assign_materials(&scene, &mut node, &n)?;
        if !n.surface_materials.is_empty() {
            if node.generator.is_none() {
                return Err(ProjectError::Invalid(format!(
                    "node {} has surface materials but no generator",
                    n.id
                )));
            }
            node.surface_materials = surface_doc::from_doc(&scene, n.id, &n.surface_materials)?;
        }
        if let Some(doc) = &n.planet {
            if !matches!(kind, NodeKind::Mesh(PrimitiveKind::Sphere)) {
                return Err(ProjectError::Invalid(format!(
                    "node {} is a planet but not a sphere",
                    n.id
                )));
            }
            node.planet = Some(doc.to_planet(n.id)?);
        }
        if let Some(doc) = &n.star {
            if !matches!(kind, NodeKind::Mesh(PrimitiveKind::Sphere)) || n.planet.is_some() {
                return Err(ProjectError::Invalid(format!(
                    "node {} is a star but not a lone sphere",
                    n.id
                )));
            }
            node.star = Some(doc.to_star(n.id)?);
        }
        if let Some(doc) = &n.light {
            if kind != NodeKind::Group {
                return Err(ProjectError::Invalid(format!(
                    "node {} is a light but not a group",
                    n.id
                )));
            }
            node.light = Some(doc.to_light(n.id)?);
        }
        if let Some(doc) = &n.volume {
            if kind != NodeKind::Group || n.light.is_some() {
                return Err(ProjectError::Invalid(format!(
                    "node {} is a volume but not a lone group",
                    n.id
                )));
            }
            node.volume = Some(doc.to_volume(n.id)?);
        }
        node.transform = Transform {
            translation: DVec3::from_array(n.translation),
            rotation,
            scale: DVec3::from_array(n.scale),
        };
        // Parents must come first; appending keeps the stored child order.
        scene
            .insert_subtree(n.parent.map(NodeId::from_raw), usize::MAX, vec![node])
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
    }
    scene.raise_next_id(data.next_id);
    scene.show_pending_booleans();
    scene.resolve_links();
    Ok(scene)
}

/// Restores the material references of a node, refusing unknown materials and non-mesh nodes.
fn assign_materials(scene: &Scene, node: &mut Node, doc: &NodeDoc) -> Result<(), ProjectError> {
    if doc.material.is_none() && doc.face_materials.is_empty() {
        return Ok(());
    }
    if !matches!(node.kind, NodeKind::Mesh(_)) {
        return Err(ProjectError::Invalid(format!(
            "node {} has a material but is not a mesh node",
            doc.id
        )));
    }
    let known = |raw: u32| {
        let id = MaterialId::from_raw(raw);
        scene.material(id).map(|_| id).ok_or_else(|| {
            ProjectError::Invalid(format!("node {} uses unknown material {raw}", doc.id))
        })
    };
    node.material = doc.material.map(known).transpose()?;
    for &[face, material] in &doc.face_materials {
        if node.face_materials.insert(face, known(material)?).is_some() {
            return Err(ProjectError::Invalid(format!(
                "node {} paints face {face} twice",
                doc.id
            )));
        }
    }
    Ok(())
}
