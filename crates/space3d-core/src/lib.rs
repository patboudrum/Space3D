//! Scene graph, command system (undo/redo), versioned project model.
//!
//! Headless by design (no UI or windowing dependency). Scene edits are only possible through
//! [`Command`]s executed by a [`History`]; reading goes through [`Scene`]. Mesh nodes reference
//! a [`PrimitiveKind`] and may carry an edited [`SharedMesh`]; [`pick`] finds the mesh face under a world-space [`Ray`].

mod ao_command;
mod apply_modifiers;
pub mod base64;
mod batch;
mod boolean;
mod boolean_error;
mod boolean_modifier;
mod city_scene;
mod command;
mod commands;
mod compositing_command;
mod desert_scene;
mod easy;
mod element_ops;
mod emission_map;
mod fog_command;
mod generated;
mod hull;
mod image_commands;
mod image_library;
mod import;
mod light_command;
mod material;
mod material_commands;
mod material_presets;
mod material_sample;
mod mesh_ops;
mod model_symmetry;
mod modifiers;
mod pick;
mod plane_link;
mod planet_command;
mod post_command;
mod primitive;
mod project;
mod scene;
mod shadow_command;
mod shared_mesh;
mod stack_job;
mod star_command;
mod station_scene;
mod surface_style;
mod templates;
mod volume_command;
mod world_command;

pub use ao_command::SetAo;
pub use apply_modifiers::ApplyModifiers;
pub use batch::Batch;
pub use boolean::{BooleanJob, BooleanNodes, boolean_nodes, boolean_nodes_many};
pub use boolean_error::{BooleanRefusal, SelectionError};
pub use city_scene::{CityChoice, CityStyle, compose as compose_city};
pub use command::{Command, DEFAULT_MAX_DEPTH, History};
pub use commands::{
    AddNode, RemoveNode, RenameNode, ReparentNode, SetMesh, SetModifiers, SetTransform,
};
pub use compositing_command::SetCompositing;
pub use desert_scene::{DesertChoice, compose as compose_desert};
pub use easy::{
    EasyAmbience, EasyChoice, EasyNames, EasyScene, EasyShip, EasyView, compose as compose_easy,
};
pub use element_ops::{
    EdgeKey, Element, ElementSelection, bevel_selected_edges, bevel_selected_vertices, edge_key,
    elements_centroid, find_halfedge, halfedge_key, transform_elements,
};
pub use emission_map::{
    ASPECT_RANGE, CELL_SIZE_RANGE, EmissionMap, EmissionPattern, FILL_RANGE, MAX_EMISSION_SEED,
};
pub use fog_command::SetFog;
pub use generated::{SetGenerated, generate_mesh};
pub use hull::{Hull, MAX_HULL_SEED, MAX_LINE_WIDTH, PLATE_SIZE_RANGE};
pub use image_commands::{AddImage, RemoveImage};
pub use image_library::{
    ImageError, ImageId, MAX_IMAGE_FILE, MAX_IMAGE_NAME, MAX_IMAGE_SIDE, MAX_IMAGES, SceneImage,
};
pub use import::{ImportNodes, ImportedCamera, ImportedNode, MAX_IMPORTED_NODES};
pub use light_command::{SetLens, SetLight};
pub use material::{
    DEFAULT_COAT_ROUGHNESS, DEFAULT_SPECULAR, MAX_EMISSION_STRENGTH, MAX_MATERIAL_NAME,
    MAX_MATERIALS, Material, MaterialId, MaterialTarget, UV_SCALE_RANGE,
};
pub use material_commands::{AddMaterial, AssignMaterial, RemoveMaterial, SetMaterial};
pub use material_presets::{MaterialPreset, PRESETS, PresetCategory, preset, presets_in};
pub use material_sample::{MaterialSample, material_sample};
pub use mesh_ops::{
    GreebleEdit, MeshEdit, MeshOp, edit_face, edit_faces, edit_faces_shaped, faces_centroid,
    scatter_greebles, scatter_greebles_on, transform_face, transform_faces,
};
pub use model_symmetry::{
    mirrored_elements, mirrored_faces, transform_elements_symmetric, transform_faces_symmetric,
};
pub use modifiers::{Evaluated, evaluate_modifiers};
pub use pick::{Pick, Ray, pick};
pub use planet_command::SetPlanet;
pub use post_command::SetPost;
pub use primitive::PrimitiveKind;
pub use project::{
    MIN_SUPPORTED_VERSION, PROJECT_FORMAT, PROJECT_VERSION, ProjectError, scene_from_json,
    scene_from_json_deferred, scene_to_json,
};
pub use scene::{Node, NodeId, NodeKind, Scene, SceneError, Subtree, Transform};
pub use shadow_command::SetShadows;
pub use shared_mesh::SharedMesh;
pub use space3d_gen::{ASTEROIDS_ID, CITY_ID, Surface};
pub use space3d_gen::{Generator, ParamDef, ParamKind, ParamValue, Params, Recipe, generators};
pub use space3d_gen::{GreebleStyle, MAX_PARTS, ScatterParams};
pub use space3d_gen::{Preset, presets_for};
pub use space3d_mesh::{
    ArrayParams, Axis, BevelShape, BooleanControl, BooleanError, BooleanOp, BooleanParams,
    ClipSide, Evaluation, FaceId, HalfEdgeId, HalfEdgeMesh, MAX_ARRAY_ANGLE, MAX_ARRAY_COUNT,
    MAX_BEVEL_SEGMENTS, MeshError, MirrorParams, Modifier, ModifierKind, PlaneLink, RegionMode,
    VertexId,
};
pub use space3d_mesh::{Param as MeshParam, ParamProblem, SelectionProblem, UnsupportedCase};
pub use space3d_spacekit::{AO_QUALITIES, AoError, AoParams, MAX_AO_INTENSITY, MAX_AO_RADIUS};
pub use space3d_spacekit::{
    F_STOP_RANGE, FOCAL_RANGE, FOCUS_RANGE, FOG_BASE_RANGE, FOG_HEIGHT_RANGE, FogError, FogParams,
    LensError, LensParams, LightError, LightKind, LightParams, MAX_FOG_GLOW, MAX_LIGHT_SIZE,
    MAX_LIGHTS, MAX_LOCAL_INTENSITY, MAX_SUN_DIAMETER, SENSOR_HEIGHT_MM, SHADOW_RESOLUTIONS,
    ShadowError, ShadowParams, VISIBILITY_RANGE,
};
pub use space3d_spacekit::{FogNoise, MAX_NOISE_OCTAVES, MAX_NOISE_SCALE};
pub use space3d_spacekit::{MAX_BLOOM_INTENSITY, MAX_TAA_FEEDBACK, PostError, PostParams};
pub use space3d_spacekit::{MAX_CASCADES, MAX_SHADOW_BIAS, MAX_SHADOW_DISTANCE};
pub use space3d_spacekit::{PlanetError, PlanetKind, PlanetParams, PlanetSurface, planet_surface};
pub use space3d_spacekit::{StarError, StarKind, StarParams, TEMPERATURE_RANGE, star_color};
pub use space3d_spacekit::{VOLUME_DENSITY_RANGE, VolumeError, VolumeParams, VolumeShape};
pub use space3d_spacekit::{WorldError, WorldLight, WorldParams, lighting};
pub use stack_job::StackJob;
pub use star_command::SetStar;
pub use station_scene::{StationChoice, StationStyle, compose as compose_station};
pub use surface_style::GeneratedMesh;
pub use templates::{
    MAX_TEMPLATE_STEM, TEMPLATES, Template, TemplateScene, template_by_id, template_stem,
};
pub use volume_command::SetVolume;
pub use world_command::SetWorld;
