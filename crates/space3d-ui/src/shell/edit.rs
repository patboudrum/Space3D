//! Applying the editor's requests to the scene through undo-able commands.

use space3d_core::{
    AddNode, ApplyModifiers, AssignMaterial, NodeKind, RemoveImage, RemoveMaterial, RemoveNode,
    RenameNode, ReparentNode, SceneError, SetGenerated, SetMaterial, SetMesh, SetModifiers,
    SetPlanet, SetStar, SetTransform, SetWorld, edit_faces_shaped, generate_mesh, mirrored_faces,
    scatter_greebles_on, transform_faces_symmetric,
};

use space3d_core::{PlanetParams, PrimitiveKind, Recipe, StarParams};

use super::Shell;
use super::edit_defaults::{
    NEW_PLANET_RADIUS, NEW_STAR_RADIUS, default_seed, initial_transform, sphere_transform,
};
use crate::outliner::EditRequest;
use crate::strings;

impl Shell {
    /// Undoes the last edit (no-op if there is none).
    pub fn undo(&mut self) {
        self.clear_previews();
        let result = self.history.undo(&mut self.scene);
        self.finish_history_step(result);
        self.sync_composite();
    }

    /// Redoes the last undone edit (no-op if there is none).
    pub fn redo(&mut self) {
        self.clear_previews();
        let result = self.history.redo(&mut self.scene);
        self.finish_history_step(result);
        self.sync_composite();
    }

    /// Like [`Shell::finish_edit`] for undo / redo, which only dirty the project if they did something.
    fn finish_history_step(&mut self, result: Result<Option<&'static str>, SceneError>) {
        if matches!(result, Ok(Some(_))) {
            self.files.mark_dirty();
        }
        self.finish_edit(result.map(drop));
    }

    /// Applies one request from the UI through the command system.
    pub(super) fn apply(&mut self, request: EditRequest) {
        let axis = self.viewport.model_symmetry();
        let scene = &mut self.scene;
        let result = match request {
            EditRequest::Select(selection) => {
                self.modifier_preview = None;
                self.selection = selection;
                self.faces.clear();
                self.elements.clear();
                return;
            }
            EditRequest::SelectFace(node, face) => {
                self.modifier_preview = None;
                self.selection = Some(node);
                self.faces = vec![face];
                self.elements.clear();
                return;
            }
            EditRequest::ToggleFace(node, face) => {
                if self.selection != Some(node) {
                    self.faces.clear();
                }
                self.elements.clear();
                self.selection = Some(node);
                let face =
                    super::mirror_selection::toggled_face(scene, node, &self.faces, face, axis);
                match self.faces.iter().position(|&f| f == face) {
                    Some(at) => {
                        self.faces.remove(at);
                    }
                    None => self.faces.push(face),
                }
                return;
            }
            EditRequest::Preview(node, transform) => {
                self.preview = Some((node, transform));
                return;
            }
            EditRequest::PreviewFace { node, faces, delta } => {
                match transform_faces_symmetric(scene, node, &faces, delta, axis) {
                    Ok(mesh) => self.face_preview = Some((node, mesh)),
                    Err(err) => {
                        tracing::error!("face preview failed: {err}");
                        self.face_preview = None;
                    }
                }
                return;
            }
            EditRequest::PreviewModifiers { node, modifiers } => {
                self.modifier_preview = Some((node, modifiers));
                return;
            }
            EditRequest::PreviewOp(op) => {
                self.preview_op(*op);
                return;
            }
            EditRequest::CancelPreview => {
                self.clear_previews();
                return;
            }
            EditRequest::PreviewMaterial { id, material } => {
                self.material_preview = Some((id, material));
                return;
            }
            EditRequest::PreviewWorld(world) => {
                self.world_preview = Some(world);
                return;
            }
            EditRequest::PreviewPlanet(node, planet) => {
                self.planet_preview = Some((node, planet));
                return;
            }
            EditRequest::SetPlanet(node, planet) => {
                self.planet_preview = None;
                self.history.execute(scene, SetPlanet::new(node, planet))
            }
            EditRequest::PreviewStar(node, star) => {
                self.star_preview = Some((node, star));
                return;
            }
            EditRequest::SetStar(node, star) => {
                self.star_preview = None;
                self.history.execute(scene, SetStar::new(node, star))
            }
            EditRequest::AddStar { kind, parent } => {
                let id = scene.allocate_id();
                let command = AddNode::new(
                    id,
                    strings::star_kind_name(kind),
                    NodeKind::Mesh(PrimitiveKind::Sphere),
                )
                .under(parent)
                .with_star(StarParams::new(kind, default_seed(id)))
                .with_transform(sphere_transform(NEW_STAR_RADIUS, parent.is_none()));
                let result = self.history.execute(scene, command);
                if result.is_ok() {
                    self.selection = Some(id);
                    self.faces.clear();
                }
                result
            }
            EditRequest::AddPlanet { kind, parent } => {
                let id = scene.allocate_id();
                let planet = PlanetParams::new(kind, default_seed(id));
                let command = AddNode::new(
                    id,
                    strings::planet_kind_name(kind),
                    NodeKind::Mesh(PrimitiveKind::Sphere),
                )
                .under(parent)
                .with_planet(planet)
                .with_transform(sphere_transform(NEW_PLANET_RADIUS, parent.is_none()));
                let result = self.history.execute(scene, command);
                if result.is_ok() {
                    self.selection = Some(id);
                    self.faces.clear();
                }
                result
            }
            request @ (EditRequest::SelectElement(..)
            | EditRequest::ToggleElement(..)
            | EditRequest::PreviewElements { .. }
            | EditRequest::CommitElements { .. }
            | EditRequest::BevelEdges { .. }
            | EditRequest::BevelVertices { .. }) => match self.apply_element(request) {
                Some(result) => result,
                None => return,
            },
            request @ (EditRequest::AddLight { .. }
            | EditRequest::AddVolume { .. }
            | EditRequest::PreviewVolume(..)
            | EditRequest::SetVolume(..)
            | EditRequest::PreviewLight(..)
            | EditRequest::SetLight(..)
            | EditRequest::PreviewLens(..)
            | EditRequest::SetLens(..)
            | EditRequest::PreviewFog(..)
            | EditRequest::SetFog(..)
            | EditRequest::PreviewShadows(..)
            | EditRequest::SetShadows(..)
            | EditRequest::PreviewAo(..)
            | EditRequest::SetAo(..)
            | EditRequest::PreviewPost(..)
            | EditRequest::SetPost(..)) => match self.apply_light(request) {
                Some(result) => result,
                None => return,
            },
            EditRequest::SetWorld(world) => {
                self.world_preview = None;
                self.history.execute(scene, SetWorld::new(world))
            }
            EditRequest::SetMaterial { id, material } => {
                self.material_preview = None;
                self.history.execute(scene, SetMaterial::new(id, material))
            }
            EditRequest::AddMaterial(targets) => {
                super::material_add::add_material(scene, &mut self.history, None, targets)
            }
            EditRequest::AddPreset { preset, targets } => {
                super::material_add::add_material(scene, &mut self.history, Some(preset), targets)
            }
            EditRequest::AssignMaterial { targets, material } => self
                .history
                .execute(scene, AssignMaterial::many(targets, material)),
            EditRequest::RemoveMaterial(id) => {
                self.material_preview = None;
                self.history.execute(scene, RemoveMaterial::new(id))
            }
            EditRequest::PickImage(material) => {
                self.ask_for_image(material);
                return;
            }
            EditRequest::RemoveImage(id) => {
                self.material_preview = None;
                self.history.execute(scene, RemoveImage::new(id))
            }
            EditRequest::CommitFace { node, faces, delta } => {
                self.face_preview = None;
                match transform_faces_symmetric(scene, node, &faces, delta, axis) {
                    Ok(mesh) => self.history.execute(scene, SetMesh::new(node, mesh)),
                    Err(err) => Err(err),
                }
            }
            EditRequest::Commit { node, from, to } => {
                self.preview = None;
                self.history
                    .execute(scene, SetTransform::from_to(node, from, to))
            }
            EditRequest::SetModifiers { node, modifiers } => {
                self.modifier_preview = None;
                self.history
                    .execute(scene, SetModifiers::new(node, modifiers))
            }
            EditRequest::ApplyModifiers { node } => {
                self.modifier_preview = None;
                // An enabled boolean is baked on a worker (`apply_job`), the rest at once.
                match self.start_apply(node) {
                    Ok(true) => Ok(()),
                    Err(err) => Err(err),
                    Ok(false) => {
                        let result = self
                            .history
                            .execute(&mut self.scene, ApplyModifiers::new(node));
                        if result.is_ok() && self.selection == Some(node) {
                            // The faces of the baked mesh are not the faces that were selected.
                            self.faces.clear();
                            self.elements.clear();
                        }
                        result
                    }
                }
            }
            // Computed on a worker: the scene changes when it finishes (`boolean_job`).
            EditRequest::Boolean {
                target,
                tools,
                op,
                keep_tool,
            } => self.start_boolean(target, tools, op, keep_tool),
            // Computed on a worker, shown in the viewport, scene untouched (`boolean_preview`).
            EditRequest::PreviewBoolean {
                target,
                tools,
                op,
                keep_tool,
            } => self.start_boolean_preview(target, tools, op, keep_tool),
            EditRequest::CancelBooleanPreview => {
                self.clear_boolean_preview();
                return;
            }
            EditRequest::MeshOp {
                node,
                faces,
                op,
                amount,
                mode,
                shape,
            } => match mirrored_faces(scene, node, &faces, axis)
                .and_then(|faces| edit_faces_shaped(scene, node, &faces, op, amount, mode, shape))
            {
                Ok(edit) => {
                    self.face_preview = None;
                    let result = self.history.execute(scene, SetMesh::new(node, edit.mesh));
                    if result.is_ok() {
                        self.faces = edit.faces;
                        self.elements.clear();
                    }
                    result
                }
                Err(err) => Err(err),
            },
            EditRequest::Scatter {
                node,
                faces,
                params,
            } => match scatter_greebles_on(scene, node, &faces, &params) {
                Ok(edit) => {
                    tracing::info!("scattered {} parts", edit.parts);
                    self.history.execute(scene, SetMesh::new(node, edit.mesh))
                }
                Err(err) => Err(err),
            },
            EditRequest::Add { kind, parent } => {
                let id = scene.allocate_id();
                let command = AddNode::new(id, strings::node_kind_name(kind), kind)
                    .under(parent)
                    .with_transform(initial_transform(kind, parent.is_none()));
                let result = self.history.execute(scene, command);
                if result.is_ok() {
                    self.selection = Some(id);
                    self.faces.clear();
                }
                result
            }
            EditRequest::AddGenerated { generator, parent } => {
                let id = scene.allocate_id();
                let built = Recipe::new(generator, default_seed(id))
                    .map_err(|e| SceneError::Generation(e.to_string()))
                    .and_then(|recipe| {
                        generate_mesh(&recipe).map(|g| (recipe, g.named(strings::surface_names())))
                    });
                let result = built.and_then(|(recipe, mesh)| {
                    // Generated models stand on the ground plane (y = 0) by construction.
                    let command = AddNode::new(
                        id,
                        strings::generator_name(generator),
                        NodeKind::Mesh(PrimitiveKind::Cube),
                    )
                    .under(parent)
                    .with_generated(recipe, mesh);
                    self.history.execute(scene, command)
                });
                if result.is_ok() {
                    self.selection = Some(id);
                    self.faces.clear();
                }
                result
            }
            EditRequest::SetGenerator { node, recipe } => {
                let result = generate_mesh(&recipe).and_then(|g| {
                    let mesh = g.named(strings::surface_names());
                    self.history
                        .execute(scene, SetGenerated::new(node, recipe, mesh))
                });
                if result.is_ok() {
                    // The faces of the new mesh are unrelated to the selected one.
                    self.faces.clear();
                    self.elements.clear();
                }
                result
            }
            EditRequest::Remove(id) => self.history.execute(scene, RemoveNode::new(id)),
            EditRequest::Rename(id, name) => self.history.execute(scene, RenameNode::new(id, name)),
            EditRequest::MoveToRoot(id) => self.history.execute(scene, ReparentNode::new(id, None)),
        };
        if result.is_ok() {
            self.files.mark_dirty();
        }
        self.finish_edit(result);
    }
}
