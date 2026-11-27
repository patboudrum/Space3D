//! What the user can ask for in the editor: the requests the panels hand back to the shell.

use glam::DMat4;
use space3d_core::{
    BooleanOp, Material, MaterialId, MaterialTarget, MeshOp, Modifier, NodeId, NodeKind, Transform,
};

/// Something the user asked for in the outliner.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum EditRequest {
    /// Change the selection (selection is UI state, not undo-able).
    Select(Option<NodeId>),
    /// Create a node of `kind` under `parent` (`None` = top level).
    Add {
        kind: NodeKind,
        parent: Option<NodeId>,
    },
    /// Create a generated object (`space3d_gen` id) under `parent`, with default parameters.
    AddGenerated {
        generator: &'static str,
        parent: Option<NodeId>,
    },
    /// Rebuild a generated node from this recipe (new seed, parameters or locks; one undo step).
    SetGenerator {
        node: NodeId,
        recipe: space3d_core::Recipe,
    },
    /// Create a planet of this kind under `parent`, with default settings.
    AddPlanet {
        kind: space3d_core::PlanetKind,
        parent: Option<NodeId>,
    },
    /// Create a ready-made star under `parent`, with default settings.
    AddStar {
        kind: space3d_core::StarKind,
        parent: Option<NodeId>,
    },
    /// Show these star settings while they are being edited; nothing is recorded.
    PreviewStar(NodeId, space3d_core::StarParams),
    /// Replace the settings of a star (one undo step).
    SetStar(NodeId, space3d_core::StarParams),
    /// Create a light of this kind under `parent`, with default settings.
    AddLight {
        kind: space3d_core::LightKind,
        parent: Option<NodeId>,
    },
    /// Create a volume of haze of this shape under `parent`, with default settings.
    AddVolume {
        shape: space3d_core::VolumeShape,
        parent: Option<NodeId>,
    },
    /// Show these volume settings while they are being edited; nothing is recorded.
    PreviewVolume(NodeId, space3d_core::VolumeParams),
    /// Replace the medium of a volume node (one undo step).
    SetVolume(NodeId, space3d_core::VolumeParams),
    /// Show these light settings while they are being edited; nothing is recorded.
    PreviewLight(NodeId, space3d_core::LightParams),
    /// Replace the settings of a light (one undo step).
    SetLight(NodeId, space3d_core::LightParams),
    /// Show this lens while it is being edited; nothing is recorded.
    PreviewLens(space3d_core::LensParams),
    /// Replace the camera's lens (one undo step).
    SetLens(space3d_core::LensParams),
    /// Show this fog while it is being edited; nothing is recorded.
    PreviewFog(space3d_core::FogParams),
    /// Replace the scene's fog (one undo step).
    SetFog(space3d_core::FogParams),
    /// Show these shadows while they are being edited; nothing is recorded.
    PreviewShadows(space3d_core::ShadowParams),
    /// Replace the scene's shadows (one undo step).
    SetShadows(space3d_core::ShadowParams),
    /// Show this ambient occlusion while it is being edited; nothing is recorded.
    PreviewAo(space3d_core::AoParams),
    /// Replace the scene's ambient occlusion (one undo step).
    SetAo(space3d_core::AoParams),
    /// Show this post-processing while it is being edited; nothing is recorded.
    PreviewPost(space3d_core::PostParams),
    /// Replace the scene's post-processing (one undo step).
    SetPost(space3d_core::PostParams),
    /// Show these planet settings while they are being edited; nothing is recorded.
    PreviewPlanet(NodeId, space3d_core::PlanetParams),
    /// Replace the settings of a planet (one undo step).
    SetPlanet(NodeId, space3d_core::PlanetParams),
    /// Show this world (starfield, nebula, light) while it is being edited; nothing is recorded.
    PreviewWorld(space3d_core::WorldParams),
    /// Replace the world of the scene (one undo step).
    SetWorld(space3d_core::WorldParams),
    /// Delete a node and its descendants.
    Remove(NodeId),
    /// Rename a node.
    Rename(NodeId, String),
    /// Move a node to the top level.
    MoveToRoot(NodeId),
    /// Select a face of a mesh node (and that node), replacing the selected faces.
    SelectFace(NodeId, u32),
    /// Add a face to the selected faces, or remove it if it is already selected (Shift+click).
    /// On another node, it replaces the selection like [`EditRequest::SelectFace`].
    ToggleFace(NodeId, u32),
    /// Select an edge or a vertex of a mesh node (and that node), replacing the selected elements.
    SelectElement(NodeId, space3d_core::Element),
    /// Add an edge or vertex to the selected elements, or remove it if it is already selected
    /// (Shift+click). On another node, or of the other kind, it starts a new selection.
    ToggleElement(NodeId, space3d_core::Element),
    /// Show the selected edges / vertices of a mesh node moved by `delta` (node-local space)
    /// while a gizmo is dragged.
    PreviewElements {
        /// The edited node.
        node: NodeId,
        /// The elements to move (the ends of edges move; neighbours follow).
        elements: space3d_core::ElementSelection,
        /// Transform applied to their vertices.
        delta: DMat4,
    },
    /// The element drag ended: record one undo-able mesh change.
    CommitElements {
        /// The edited node.
        node: NodeId,
        /// The moved elements.
        elements: space3d_core::ElementSelection,
        /// Transform applied to their vertices.
        delta: DMat4,
    },
    /// Bevel the given edges of a mesh node by `amount` (one undo-able step).
    BevelEdges {
        /// The edited node.
        node: NodeId,
        /// The edges to bevel.
        edges: Vec<space3d_core::EdgeKey>,
        /// Width, in local units.
        amount: f64,
        /// Segments and profile of the bevel.
        shape: space3d_core::BevelShape,
    },
    /// Bevel the given vertices of a mesh node: each becomes a small face (one undo-able step).
    BevelVertices {
        /// The edited node.
        node: NodeId,
        /// Indices of the vertices to bevel.
        vertices: Vec<u32>,
        /// Distance along the edges, in local units.
        amount: f64,
        /// Segments and profile of the bevel.
        shape: space3d_core::BevelShape,
    },
    /// Show `Transform` on a node while a gizmo is dragged (nothing is recorded).
    Preview(NodeId, Transform),
    /// The drag ended: record one undo-able transform change.
    Commit {
        /// The edited node.
        node: NodeId,
        /// Transform when the drag started.
        from: Transform,
        /// Transform when it ended.
        to: Transform,
    },
    /// Show faces of a mesh node moved by `delta` (node-local space) while a gizmo is dragged.
    PreviewFace {
        /// The edited node.
        node: NodeId,
        /// Moved faces (their vertices move; neighbours follow).
        faces: Vec<u32>,
        /// Transform applied to the face's vertices.
        delta: DMat4,
    },
    /// The face drag ended: record one undo-able mesh change.
    CommitFace {
        /// The edited node.
        node: NodeId,
        /// Moved faces.
        faces: Vec<u32>,
        /// Transform applied to the face's vertices.
        delta: DMat4,
    },
    /// Forget the live preview (object or face) without changing anything.
    CancelPreview,
    /// Show a mesh node with this modifier stack while a parameter is dragged (nothing is
    /// recorded; [`EditRequest::SetModifiers`] or [`EditRequest::CancelPreview`] ends it).
    PreviewModifiers {
        /// The edited node.
        node: NodeId,
        /// The stack being edited.
        modifiers: Vec<Modifier>,
    },
    /// Replace the modifier stack of a mesh node (one undo-able step).
    SetModifiers {
        /// The edited node.
        node: NodeId,
        /// The new stack.
        modifiers: Vec<Modifier>,
    },
    /// Bake the enabled modifiers of a mesh node into its base mesh (one undo-able step).
    ApplyModifiers {
        /// The edited node.
        node: NodeId,
    },
    /// Replace the mesh of `target` with `target op t1 op t2 ...` and delete the tools unless
    /// `keep_tool` (one undo-able step, computed off the UI thread).
    Boolean {
        /// The node that receives the result.
        target: NodeId,
        /// The other operands (at least one), consumed by the operation unless kept.
        tools: Vec<NodeId>,
        /// Which boolean.
        op: BooleanOp,
        /// Leave the other operands in the scene.
        keep_tool: bool,
    },
    /// Compute `target op t1 op t2 ...` off the UI thread and show it in the viewport in place of
    /// `target`, without touching the scene. A later [`EditRequest::Boolean`] with the same
    /// choice applies that result without computing it again.
    PreviewBoolean {
        /// The node that would receive the result.
        target: NodeId,
        /// The other operands (at least one).
        tools: Vec<NodeId>,
        /// Which boolean.
        op: BooleanOp,
        /// Whether the other operands would stay in the scene.
        keep_tool: bool,
    },
    /// Drop the boolean preview, if any.
    CancelBooleanPreview,
    /// Run a mesh operator on faces of a mesh node (one undo-able step).
    MeshOp {
        /// The edited node.
        node: NodeId,
        /// Faces of its mesh the operator works on.
        faces: Vec<u32>,
        /// Which operator.
        op: MeshOp,
        /// Whether faces that touch work as one region or each on its own.
        mode: space3d_core::RegionMode,
        /// Distance, thickness or width, in the node's local units.
        amount: f64,
        /// Segments and profile of the bevel (ignored by the other operators).
        shape: space3d_core::BevelShape,
    },
    /// Show what the mesh operator, bevel of edges or bevel of vertices wrapped here would give,
    /// without recording anything, while its value is dragged (any other request is ignored).
    PreviewOp(Box<EditRequest>),
    /// Scatter kitbash parts on faces (or on the whole object) of a mesh node (one undo-able step).
    Scatter {
        /// The edited node.
        node: NodeId,
        /// Faces to scatter on; empty for every face.
        faces: Vec<u32>,
        /// What and how much.
        params: space3d_core::ScatterParams,
    },
    /// Create a material and assign it to every slot of `targets` (one undo-able step).
    AddMaterial(Vec<MaterialTarget>),
    /// Create a material from the library preset `preset` (an id of
    /// [`space3d_core::PRESETS`]) and assign it to `target` if there is one (one undo-able step).
    AddPreset {
        /// Id of the preset.
        preset: &'static str,
        /// Where to assign the new material (nothing when empty).
        targets: Vec<MaterialTarget>,
    },
    /// Give a material new parameters (one undo-able step).
    SetMaterial {
        /// The edited material.
        id: MaterialId,
        /// Its new content.
        material: Material,
    },
    /// Show `material` in the viewport while it is being edited (nothing is recorded).
    PreviewMaterial {
        /// The edited material.
        id: MaterialId,
        /// Its content so far.
        material: Material,
    },
    /// Assign a material (or clear the slots with `None`) to an object or to faces.
    AssignMaterial {
        /// The object or faces.
        targets: Vec<MaterialTarget>,
        /// The material, `None` to clear.
        material: Option<MaterialId>,
    },
    /// Delete a material from the library.
    RemoveMaterial(MaterialId),
    /// Ask for a picture file (a system picker, else the path window) to add to the image
    /// library and make the base map of this material.
    PickImage(MaterialId),
    /// Delete an image from the library; the materials that used it lose their base map.
    RemoveImage(space3d_core::ImageId),
}
