//! The application shell: top bar with workspace tabs, docked panels, status bar.

use space3d_core::{History, Material, MaterialId, NodeId, Scene};

pub(crate) use convention_ui::UnitPreset;
pub use file_failure::FileFailure;
pub use file_request::{FileOp, FileRequest};
pub use image_export::{IMAGE_SIZES, ImagePass, ImageRequest};
pub use image_failure::{ImageFailure, PassesProblem, TileFailure};
pub use importing::ImportOutcome;
pub use user_templates::UserTemplate;

use crate::GpuSummary;
use crate::composite_panel::CompositePanel;
use crate::layout::Layouts;
use crate::log_panel::LogPanel;
use crate::outliner::OutlinerPanel;
use crate::properties::PropertiesPanel;
use crate::render_panel::RenderPanel;
use crate::scene_objects::Preview;
use crate::settings::Settings;
use crate::viewport::{ViewportFrame, ViewportPanel, ViewportView};
use crate::workspace::Workspace;

// The test modules below reach these through `use super::*`.
#[cfg(test)]
use crate::{commands::Command, outliner::EditRequest, strings};

/// UI state of the whole window: layouts of every workspace plus what the status bar shows.
pub struct Shell {
    layouts: Layouts,
    gpu: GpuSummary,
    viewport: ViewportPanel,
    outliner: OutlinerPanel,
    log: LogPanel,
    properties: PropertiesPanel,
    render: RenderPanel,
    composite: CompositePanel,
    scene: Scene,
    history: History,
    selection: Option<NodeId>,
    /// Faces of the selected mesh highlighted in face mode; the last one is the active face.
    faces: Vec<u32>,
    /// Edges or vertices of the selected mesh highlighted in edge / vertex mode.
    elements: space3d_core::ElementSelection,
    /// Gizmo drag in progress: shown live, committed to the history on release.
    preview: Preview,
    /// Face drag in progress: the node's mesh with the face moved, shown instead of its real mesh.
    face_preview: crate::scene_objects::MeshPreview,
    /// Modifier stack being edited in the panel: shown live, recorded when the edit ends.
    modifier_preview: crate::scene_objects::ModifierPreview,
    /// Material being edited in the panel: shown live, recorded when the edit ends.
    material_preview: Option<(MaterialId, Material)>,
    /// World shown while it is being edited (not recorded yet).
    world_preview: Option<space3d_core::WorldParams>,
    /// Planet shown while it is being edited (not recorded yet).
    planet_preview: Option<(NodeId, space3d_core::PlanetParams)>,
    /// Star shown while it is being edited (not recorded yet).
    star_preview: Option<(NodeId, space3d_core::StarParams)>,
    /// Light shown while it is being edited (not recorded yet).
    light_preview: Option<(NodeId, space3d_core::LightParams)>,
    /// Volume shown while it is being edited (not recorded yet).
    volume_preview: Option<(NodeId, space3d_core::VolumeParams)>,
    /// Lens shown while it is being edited (not recorded yet).
    lens_preview: Option<space3d_core::LensParams>,
    /// Fog shown while it is being edited (not recorded yet).
    fog_preview: Option<space3d_core::FogParams>,
    /// Shadows shown while they are being edited (not recorded yet).
    shadow_preview: Option<space3d_core::ShadowParams>,
    /// Ambient occlusion shown while it is being edited (not recorded yet).
    ao_preview: Option<space3d_core::AoParams>,
    post_preview: Option<space3d_core::PostParams>,
    /// Camera of the last rendered 3D frame.
    view: Option<ViewportView>,
    files: files::FileState,
    settings: Settings,
    settings_open: bool,
    /// The read-only list of shortcuts (Help menu, F1).
    shortcuts_open: bool,
    /// Look last sent to egui (it is re-applied when the settings change it).
    applied_look: Option<crate::Appearance>,
    /// Autosaved project waiting for the user to restore or ignore it.
    recovery: Option<Scene>,
    log_path: Option<std::path::PathBuf>,
    /// Message of the last failed edit or file operation, shown in the status bar until the next success.
    edit_error: Option<String>,
    /// Neutral message of the last import / export, shown in the status bar until the next edit.
    notice: Option<String>,
    /// Boolean being computed on a worker thread (see `boolean_job`).
    boolean_run: Option<boolean_job::Run>,
    /// Modifier stack being baked on a worker (see `apply_job`).
    apply_run: Option<apply_job::Run>,
    /// Project being read on a worker (see `opening`).
    opening: Option<opening::Opening>,
    /// World box the camera must be brought to look at, handed over with the next viewport frame.
    camera_framing: Option<(glam::DVec3, glam::DVec3)>,
    /// Point of view taken from an imported camera, handed over like `camera_framing`.
    camera_pose: Option<crate::ViewPose>,
    /// Model being read on a worker (see `importing`).
    importing: Option<importing::Importing>,
    /// Picture being read on a worker (see `image_loading`), and the material that asked for the
    /// picture still being chosen.
    image_loading: Option<image_loading::ImageLoading>,
    image_for: Option<space3d_core::MaterialId>,
    /// Boolean of a modifier stack being computed on a worker (see `stack_job`).
    stack_run: Option<stack_job::Run>,
    /// Booleans of the stacks being previewed, asked by the drawing and computed by a worker.
    live_stacks: crate::scene_objects::LiveStacks,
    live_run: Option<stack_job::Run>,
    /// Boolean result computed and shown but not applied (see `boolean_preview`).
    boolean_preview: Option<boolean_preview::Preview>,
    /// The Easy mode assistant (see `easy`).
    easy: easy::EasyState,
    /// The template gallery (see `templates`).
    templates: templates::Templates,
    /// Thumbnails of the Easy assistant's choices (see `easy_thumbs`).
    easy_thumbs: easy_thumbs::EasyThumbs,
    /// The user's own templates (see `user_templates`).
    user_templates: user_templates::UserTemplates,
    /// Whether the welcome window is showing (see `welcome`).
    welcome_open: bool,
    /// The guided tour (see `tour`).
    tour: tour::Tour,
    /// The command palette (see `palette`).
    palette: palette::Palette,
    /// The shortcut being changed in the settings (see `keymap_ui`).
    rebind: keymap_ui::Rebind,
}

impl Shell {
    /// Creates the shell with previously saved (or default) layouts.
    pub fn new(layouts: Layouts, gpu: GpuSummary) -> Self {
        let mut scene = file_util::starting_scene();
        scene.set_deferred_booleans(true);
        let selection = scene.children(None).first().copied();
        Self {
            layouts,
            gpu,
            viewport: ViewportPanel::default(),
            outliner: OutlinerPanel::default(),
            log: LogPanel::default(),
            properties: PropertiesPanel::default(),
            render: RenderPanel::default(),
            composite: CompositePanel::default(),
            scene,
            history: History::default(),
            selection,
            faces: Vec::new(),
            elements: space3d_core::ElementSelection::default(),
            preview: None,
            face_preview: None,
            modifier_preview: None,
            material_preview: None,
            world_preview: None,
            planet_preview: None,
            star_preview: None,
            light_preview: None,
            volume_preview: None,
            lens_preview: None,
            fog_preview: None,
            shadow_preview: None,
            ao_preview: None,
            post_preview: None,
            view: None,
            files: files::FileState::default(),
            settings: Settings::default(),
            settings_open: false,
            shortcuts_open: false,
            applied_look: None,
            recovery: None,
            log_path: None,
            edit_error: None,
            notice: None,
            boolean_run: None,
            apply_run: None,
            opening: None,
            camera_framing: None,
            camera_pose: None,
            importing: None,
            image_loading: None,
            image_for: None,
            stack_run: None,
            live_stacks: crate::scene_objects::LiveStacks::default(),
            live_run: None,
            boolean_preview: None,
            easy: easy::EasyState::default(),
            templates: templates::Templates::default(),
            easy_thumbs: easy_thumbs::EasyThumbs::default(),
            user_templates: user_templates::UserTemplates::default(),
            welcome_open: false,
            tour: tour::Tour::default(),
            palette: palette::Palette::default(),
            rebind: keymap_ui::Rebind::default(),
        }
    }

    /// The scene being edited.
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Switches the displayed workspace.
    pub fn set_active(&mut self, ws: Workspace) {
        self.layouts.active = ws;
    }

    /// The layouts, for persistence.
    pub fn layouts(&self) -> &Layouts {
        &self.layouts
    }

    /// Sets the texture showing the latest 3D viewport render.
    pub fn set_viewport_texture(&mut self, texture: Option<egui::TextureId>) {
        self.viewport.set_texture(texture);
    }

    /// Size and gestures of the 3D viewport for the frame just drawn (`None` if it is hidden).
    pub fn take_viewport_frame(&mut self) -> Option<ViewportFrame> {
        let mut frame = self.viewport.take_frame()?;
        // A camera move asked for while the viewport was hidden waits for the next frame drawn.
        frame.frame_bounds = self.camera_framing.take();
        frame.view_pose = self.camera_pose.take();
        Some(frame)
    }

    /// Draws the whole shell for one frame.
    pub fn show(&mut self, root: &mut egui::Ui) {
        self.sync_appearance(root.ctx());
        self.viewport.begin_frame();
        self.viewport.set_keys(&self.settings.keymap);
        self.tour.begin_frame();
        let busy = self.opening.is_some() || self.importing.is_some() || self.picking_file();
        if !busy && !self.tour.active() {
            self.handle_shortcuts(root);
        }
        self.top_bar(root);
        self.status_bar(root);
        self.refresh_boolean_preview();
        self.properties
            .set_boolean_preview(self.boolean_preview_key());
        self.viewport.set_look_only(self.is_easy());
        let requests = if self.is_easy() {
            self.easy_view(root)
        } else {
            self.docks(root)
        };
        for request in requests {
            self.apply(request);
        }
        let ctx = root.ctx().clone();
        self.commit_composite(ctx.input(|i| i.pointer.any_down()));
        self.poll_boolean(&ctx);
        self.poll_stack_jobs(&ctx);
        self.poll_live_stacks(&ctx);
        self.poll_apply(&ctx);
        self.poll_opening(&ctx);
        self.poll_importing(&ctx);
        self.poll_image_loading(&ctx);
        self.poll_picker(&ctx);
        self.show_boolean_run(&ctx);
        self.show_apply_run(&ctx);
        self.show_opening(&ctx);
        self.show_importing(&ctx);
        self.show_picker(&ctx);
        self.show_dialogs(&ctx);
        self.templates_window(&ctx);
        self.user_template_windows(&ctx);
        self.welcome_window(&ctx);
        self.palette_window(&ctx);
        self.shortcuts_window(&ctx);
        self.settings_window(&ctx);
        self.recovery_dialog(&ctx);
        self.tour_overlay(&ctx);
    }
}

#[cfg(test)]
mod access_tests;
mod apply_job;
mod bars;
mod boolean_job;
mod boolean_preview;
mod commands;
mod composite;
#[cfg(test)]
mod composite_tests;
mod convention_ui;
mod docks;
mod easy;
#[cfg(test)]
mod easy_tests;
mod easy_thumbs;
#[cfg(test)]
mod easy_thumbs_tests;
mod edit;
mod edit_defaults;
mod edit_state;
mod element_edit;
mod exchange;
mod file_failure;
mod file_menu;
mod file_request;
mod file_util;
mod files;
mod history_bar;
mod image_export;
mod image_failure;
mod image_loading;
mod importing;
#[cfg(test)]
mod keyboard_tests;
mod keymap_ui;
mod light_edit;
mod live_stack;
mod material_add;
mod material_sample;
mod op_preview;
mod opening;
mod palette;
#[cfg(test)]
mod palette_tests;
#[cfg(test)]
mod perf_tests;
mod render;
mod scene_view;
mod session;
mod shortcuts_help;
#[cfg(test)]
mod shortcuts_help_tests;
mod stack_job;
#[cfg(test)]
mod system_theme_tests;
mod templates;
#[cfg(test)]
mod templates_tests;
#[cfg(test)]
mod tooltip_tests;
mod tour;
#[cfg(test)]
mod tour_tests;
mod user_templates;
#[cfg(test)]
mod user_templates_tests;
mod welcome;
#[cfg(test)]
mod welcome_tests;

#[cfg(test)]
mod apply_job_tests;
#[cfg(test)]
mod boolean_many_tests;
#[cfg(test)]
mod boolean_preview_tests;
#[cfg(test)]
mod boolean_tests;
#[cfg(test)]
mod element_tests;
#[cfg(test)]
mod face_selection_tests;
#[cfg(test)]
mod generator_tests;
#[cfg(test)]
mod greeble_tests;
#[cfg(test)]
mod image_loading_tests;
#[cfg(test)]
mod light_tests;
#[cfg(test)]
mod live_stack_tests;
#[cfg(test)]
mod material_tests;
mod mirror_selection;
#[cfg(test)]
mod mirror_selection_tests;
#[cfg(test)]
mod modifier_preview_tests;
#[cfg(test)]
mod op_preview_tests;
#[cfg(test)]
mod opening_tests;
#[cfg(test)]
mod planet_tests;
#[cfg(test)]
mod stack_job_tests;
#[cfg(test)]
mod star_tests;
#[cfg(test)]
mod symmetry_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod volume_tests;
#[cfg(test)]
mod world_tests;
