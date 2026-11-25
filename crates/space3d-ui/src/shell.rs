//! The application shell: top bar with workspace tabs, docked panels, status bar.

use egui::{Align, Button, Frame, Id, Layout, Margin, RichText};
use egui_dock::{DockArea, TabViewer};
use space3d_core::{History, Material, MaterialId, NodeId, Scene};

pub(crate) use convention_ui::UnitPreset;
pub use file_failure::FileFailure;
pub use file_request::{FileOp, FileRequest};
pub use image_export::{IMAGE_SIZES, ImagePass, ImageRequest};
pub use image_failure::{ImageFailure, PassesProblem, TileFailure};
pub use importing::ImportOutcome;
pub use user_templates::UserTemplate;

use crate::GpuSummary;
use crate::commands::Command;
use crate::composite_panel::CompositePanel;
use crate::layout::Layouts;
use crate::log_panel::LogPanel;
use crate::outliner::{EditRequest, OutlinerPanel, add_menu};
use crate::properties::PropertiesPanel;
use crate::render_panel::RenderPanel;
use crate::render_settings::RenderSettings;
use crate::scene_objects::Preview;
use crate::settings::Settings;
use crate::strings::{self, KeysText, WelcomeText};
use crate::theme;
use crate::viewport::{ViewportContext, ViewportFrame, ViewportPanel, ViewportView};
use crate::workspace::{Panel, Workspace};
use tour::TourTarget;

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

    fn top_bar(&mut self, root: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(theme::bg_raised())
            .inner_margin(Margin::symmetric(12, 7));
        egui::Panel::top("top_bar").frame(frame).show(root, |ui| {
            let wide = self.wide_top_bar();
            let row = |ui: &mut egui::Ui| {
                ui.label(
                    RichText::new("Space3D")
                        .strong()
                        .size(theme::scaled(16.0))
                        .color(theme::accent()),
                );
                ui.add_space(10.0);
                let file = ui
                    .menu_button(strings::menu_file(), |ui| self.file_menu(ui))
                    .response
                    .on_hover_text(strings::welcome(WelcomeText::FileMenuHint));
                self.tour.note(TourTarget::FileMenu, file.rect);
                let easy = self.is_easy();
                if !easy {
                    let mut add_requests = Vec::new();
                    let add = ui
                        .menu_button(strings::menu_add(), |ui| {
                            add_menu(ui, self.selection, &mut add_requests);
                        })
                        .response
                        .on_hover_text(strings::welcome(WelcomeText::AddMenuHint));
                    self.tour.note(TourTarget::AddMenu, add.rect);
                    for request in add_requests {
                        self.apply(request);
                    }
                }
                let settings = ui
                    .button(strings::settings_button())
                    .on_hover_text(strings::welcome(WelcomeText::SettingsHint));
                if settings.clicked() {
                    self.settings_open = true;
                }
                let help = ui.menu_button(strings::welcome(WelcomeText::HelpMenu), |ui| {
                    self.help_menu(ui);
                });
                let help = help
                    .response
                    .on_hover_text(strings::button_hint(strings::ButtonHint::Help));
                self.tour.note(TourTarget::Help, help.rect);
                let palette = ui.button(strings::keys(KeysText::PaletteButton));
                let hint = self.shortcut_text(Command::Palette).unwrap_or_default();
                self.tour.note(TourTarget::Palette, palette.rect);
                if palette.on_hover_text(hint).clicked() {
                    self.open_palette();
                }
                ui.add_space(4.0);
                let modes = ui.horizontal(|ui| self.mode_switch(ui)).response;
                self.tour.note(TourTarget::ModeSwitch, modes.rect);
                ui.add_space(4.0);
                let workspaces = if easy { &[][..] } else { &Workspace::ALL[..] };
                for &ws in workspaces {
                    let selected = self.layouts.active == ws;
                    let text = RichText::new(strings::workspace_label(ws));
                    let button = if selected {
                        Button::new(text.strong())
                            .fill(theme::accent().gamma_multiply(0.30))
                            .stroke(egui::Stroke::new(1.0, theme::accent()))
                    } else {
                        Button::new(text.color(theme::text_dim()))
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::NONE)
                    };
                    let response = ui.add(button).on_hover_text(
                        self.shortcut_text(Command::Workspace(ws))
                            .unwrap_or_default(),
                    );
                    self.tour.note(TourTarget::Workspaces, response.rect);
                    if response.clicked() {
                        self.layouts.active = ws;
                    }
                }
                if wide {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.history_buttons(ui, easy);
                    });
                }
            };
            if wide {
                ui.horizontal(row);
            } else {
                ui.horizontal_wrapped(row);
            }
            // Large text: the undo / redo / reset buttons get their own row instead of
            // running over the workspace buttons.
            if !wide {
                let easy = self.is_easy();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.history_buttons(ui, easy);
                });
            }
        });
    }

    fn status_bar(&self, root: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(theme::bg_raised())
            .inner_margin(Margin::symmetric(12, 4));
        egui::Panel::bottom("status_bar")
            .frame(frame)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    let gpu = &self.gpu;
                    ui.label(
                        RichText::new(format!(
                            "{} · {} · {}",
                            gpu.name, gpu.backend, gpu.device_type
                        ))
                        .monospace()
                        .size(theme::scaled(12.0))
                        .color(theme::text_dim()),
                    );
                    if let Some(error) = &self.edit_error {
                        ui.label(
                            RichText::new(error)
                                .size(theme::scaled(12.0))
                                .color(theme::error()),
                        );
                    } else if let Some(percent) = self.stack_job_percent() {
                        ui.label(
                            RichText::new(strings::boolean_stack_progress(percent))
                                .size(theme::scaled(12.0))
                                .color(theme::text_dim()),
                        );
                    } else if let Some(notice) = &self.notice {
                        ui.label(
                            RichText::new(notice)
                                .size(theme::scaled(12.0))
                                .color(theme::text_dim()),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(env!("CARGO_PKG_VERSION"))
                                .monospace()
                                .size(theme::scaled(12.0))
                                .color(theme::text_dim()),
                        );
                    });
                });
            });
    }

    /// Draws the docked panels; returns what the user asked for in them.
    fn docks(&mut self, root: &mut egui::Ui) -> Vec<EditRequest> {
        let mut requests = Vec::new();
        let ws = self.layouts.active;
        let frame = Frame::new().fill(theme::bg_deep());
        egui::CentralPanel::default().frame(frame).show(root, |ui| {
            let style = theme::dock_style(ui.style());
            let dock = self.layouts.dock_mut(ws);
            dock.translations = strings::dock_translations();
            DockArea::new(dock)
                .id(Id::new(("dock", ws)))
                .style(style)
                .show_close_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(
                    ui,
                    &mut PanelViewer {
                        viewport: &mut self.viewport,
                        outliner: &mut self.outliner,
                        log: &mut self.log,
                        properties: &mut self.properties,
                        render: (&mut self.render, &mut self.settings.render),
                        composite: &mut self.composite,
                        scene: &self.scene,
                        selection: self.selection,
                        faces: &self.faces,
                        elements: &self.elements,
                        mesh_preview: &self.face_preview,
                        modifier_preview: &self.modifier_preview,
                        preview: self.preview,
                        view: self.view,
                        log_path: self.log_path.as_deref(),
                        requests: &mut requests,
                        tour: &mut self.tour,
                    },
                );
        });
        requests
    }
}

/// Renders the content of each panel (placeholders until the matching phase lands).
struct PanelViewer<'a> {
    viewport: &'a mut ViewportPanel,
    outliner: &'a mut OutlinerPanel,
    log: &'a mut LogPanel,
    properties: &'a mut PropertiesPanel,
    render: (&'a mut RenderPanel, &'a mut RenderSettings),
    composite: &'a mut CompositePanel,
    scene: &'a Scene,
    selection: Option<NodeId>,
    faces: &'a [u32],
    elements: &'a space3d_core::ElementSelection,
    mesh_preview: &'a crate::scene_objects::MeshPreview,
    modifier_preview: &'a crate::scene_objects::ModifierPreview,
    preview: Preview,
    view: Option<ViewportView>,
    log_path: Option<&'a std::path::Path>,
    requests: &'a mut Vec<EditRequest>,
    tour: &'a mut tour::Tour,
}

impl TabViewer for PanelViewer<'_> {
    type Tab = Panel;

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        strings::panel_title(*tab).into()
    }

    fn id(&mut self, tab: &mut Panel) -> Id {
        Id::new(*tab)
    }

    fn closeable(&mut self, _tab: &mut Panel) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        let target = match tab {
            Panel::Viewport => Some(TourTarget::Viewport),
            Panel::Outliner => Some(TourTarget::Outliner),
            Panel::Properties => Some(TourTarget::Properties),
            _ => None,
        };
        if let Some(target) = target {
            self.tour.note(target, ui.max_rect());
        }
        if *tab == Panel::Viewport {
            let context = ViewportContext {
                scene: self.scene,
                selection: self.selection,
                faces: self.faces,
                elements: self.elements,
                mesh_preview: self.mesh_preview,
                modifier_preview: self.modifier_preview,
                preview: self.preview,
                view: self.view,
            };
            self.viewport.show(ui, &context, self.requests);
            return;
        }
        if *tab == Panel::Outliner {
            self.outliner
                .show(ui, self.scene, self.selection, self.requests);
            return;
        }
        if *tab == Panel::Properties {
            self.properties
                .show(ui, self.scene, (self.selection, self.faces), self.requests);
            return;
        }
        match tab {
            Panel::RenderSettings => return self.render.0.show_settings(ui, self.render.1),
            Panel::RenderPreview => return self.render.0.show_preview(ui),
            Panel::NodeGraph => {
                self.composite.set_objects(self.scene);
                return self.composite.show_graph(ui);
            }
            Panel::CompositePreview => return self.composite.show_preview(ui),
            Panel::Log => return self.log.show(ui, self.log_path),
            _ => {}
        }
        let hint = strings::panel_hint(*tab);
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.4).max(0.0));
            ui.label(RichText::new(hint).color(theme::text_dim()).italics());
        });
    }
}

#[cfg(test)]
mod access_tests;
mod apply_job;
mod boolean_job;
mod boolean_preview;
mod commands;
mod composite;
#[cfg(test)]
mod composite_tests;
mod convention_ui;
mod easy;
#[cfg(test)]
mod easy_tests;
mod easy_thumbs;
#[cfg(test)]
mod easy_thumbs_tests;
mod edit;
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
