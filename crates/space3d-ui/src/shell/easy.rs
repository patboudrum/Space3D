//! Easy mode: a three-step assistant (a ship, a setting, a picture) instead of the workspaces.
//!
//! Picking a ship or a setting builds the whole scene as one undo step; "Render" starts the
//! path tracer. Everything it creates is an ordinary node, so Advanced mode edits it as is.

use egui::{Button, Frame, Margin, ProgressBar, RichText, Ui};
use space3d_core::{
    CityChoice, CityStyle, DesertChoice, EasyAmbience, EasyChoice, EasyScene, EasyShip, NodeId,
    NodeKind, PrimitiveKind, SceneError, StationChoice, StationStyle, TemplateScene, compose_city,
    compose_desert, compose_easy, compose_station,
};

use super::Shell;
use super::tour::TourTarget;
use crate::outliner::EditRequest;
use crate::render_panel::RenderCommand;
use crate::settings::UiMode;
use crate::strings::{self, EasyText};
use crate::theme;
use crate::viewport::{ViewPose, ViewportContext};
use crate::workspace::Workspace;

/// What the central area of Easy mode shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum EasyTab {
    /// The scene in the 3D view.
    #[default]
    View3d,
    /// The path-traced picture.
    Image,
}

/// The assistant's choices so far.
#[derive(Debug, Default)]
pub(super) struct EasyState {
    pub(super) ship: Option<EasyShip>,
    pub(super) ambience: Option<EasyAmbience>,
    /// The style of the city the last template built; `None` when the scene is not a city.
    city: Option<CityStyle>,
    /// The style of the station the last template built; `None` when it is not a station.
    station: Option<StationStyle>,
    /// Whether the last template built the desert scene.
    desert: bool,
    variation: u64,
    /// The group of the scene the assistant built, to replace when the choice changes.
    group: Option<NodeId>,
    pub(super) tab: EasyTab,
}

impl EasyState {
    /// Takes the picks of a template (the scene is built by the caller). A city or station
    /// template leaves the ship and ambience picks as they were: they come back with the next
    /// pick.
    pub(super) fn set_choice(&mut self, scene: TemplateScene) {
        match scene {
            TemplateScene::Ship(choice) => {
                self.ship = Some(choice.ship);
                self.ambience = Some(choice.ambience);
                self.variation = choice.variation;
                self.city = None;
                self.station = None;
                self.desert = false;
            }
            TemplateScene::City(choice) => {
                self.city = Some(choice.style);
                self.station = None;
                self.desert = false;
                self.variation = choice.variation;
            }
            TemplateScene::Station(choice) => {
                self.station = Some(choice.style);
                self.city = None;
                self.desert = false;
                self.variation = choice.variation;
            }
            TemplateScene::Desert(choice) => {
                self.desert = true;
                self.city = None;
                self.station = None;
                self.variation = choice.variation;
            }
        }
    }
}

/// Width of the assistant's column.
const ASSISTANT_WIDTH: f32 = 300.0;

impl Shell {
    /// Whether the assistant is shown instead of the workspaces.
    pub fn is_easy(&self) -> bool {
        self.settings.ui_mode == UiMode::Easy
    }

    /// Switches between the assistant and the workspaces.
    pub fn set_ui_mode(&mut self, mode: UiMode) {
        self.settings.ui_mode = mode;
    }

    /// Picks the ship and builds the scene (the click that opens the assistant's first step).
    pub fn easy_pick_ship(&mut self, ship: EasyShip) {
        self.easy.ship = Some(ship);
        self.easy.city = None;
        self.easy.station = None;
        self.easy.desert = false;
        self.easy_build();
    }

    /// Picks the setting and builds the scene.
    pub fn easy_pick_ambience(&mut self, ambience: EasyAmbience) {
        self.easy.ambience = Some(ambience);
        self.easy.city = None;
        self.easy.station = None;
        self.easy.desert = false;
        self.easy_build();
    }

    /// Builds the same choices again with the next variation.
    pub fn easy_vary(&mut self) {
        self.easy.variation = self.easy.variation.wrapping_add(1);
        self.easy_build();
    }

    /// Starts the render and shows its picture.
    pub fn easy_render(&mut self) {
        self.easy.tab = EasyTab::Image;
        self.request_render();
    }

    /// The nodes a new Easy scene takes the place of: the one built before, or else the cube the
    /// project starts with (still untouched). Anything the user made stays.
    fn easy_replaced(&self) -> Vec<NodeId> {
        let scene = &self.scene;
        let built_before = self.easy.group.filter(|&group| {
            let main = scene.children(Some(group)).first().copied();
            scene.node(group).is_some_and(|n| n.kind == NodeKind::Group)
                && main
                    .and_then(|id| scene.node(id))
                    .and_then(|n| n.generator.as_ref())
                    .is_some_and(|recipe| {
                        matches!(
                            recipe.generator.as_str(),
                            "ship" | "city" | "station" | "debris"
                        )
                    })
        });
        if let Some(group) = built_before {
            return vec![group];
        }
        let roots = scene.children(None);
        let untouched_cube = |id: NodeId| {
            scene.children(Some(id)).is_empty()
                && scene.node(id).is_some_and(|n| {
                    n.kind == NodeKind::Mesh(PrimitiveKind::Cube)
                        && n.generator.is_none()
                        && n.modifiers.is_empty()
                })
        };
        match roots {
            [only] if untouched_cube(*only) && scene.len() == 1 => vec![*only],
            _ => Vec::new(),
        }
    }

    /// Builds the scene of the current picks (a city if a city template was the last choice).
    fn easy_compose(&mut self, replace: &[NodeId]) -> Result<EasyScene, SceneError> {
        let names = strings::easy_names();
        if self.easy.desert {
            let choice = DesertChoice {
                variation: self.easy.variation,
            };
            return compose_desert(&mut self.scene, choice, &names, replace);
        }
        if let Some(style) = self.easy.city {
            let choice = CityChoice {
                style,
                variation: self.easy.variation,
            };
            return compose_city(&mut self.scene, choice, &names, replace);
        }
        if let Some(style) = self.easy.station {
            let choice = StationChoice {
                style,
                variation: self.easy.variation,
            };
            return compose_station(&mut self.scene, choice, &names, replace);
        }
        let choice = EasyChoice {
            ship: self.easy.ship.unwrap_or(EasyShip::Military),
            ambience: self.easy.ambience.unwrap_or(EasyAmbience::BluePlanet),
            variation: self.easy.variation,
        };
        compose_easy(&mut self.scene, choice, &names, replace)
    }

    pub(super) fn easy_build(&mut self) {
        let replace = self.easy_replaced();
        let built = self.easy_compose(&replace);
        let result = built.and_then(|easy| {
            let (group, ship, view) = (easy.group, easy.ship, easy.view);
            self.history.execute(&mut self.scene, easy.command)?;
            self.easy.group = Some(group);
            self.selection = Some(ship);
            self.camera_pose = Some(ViewPose {
                eye: view.eye,
                forward: view.forward,
                look_at: Some(view.look_at),
            });
            Ok(())
        });
        if result.is_ok() {
            self.faces.clear();
            self.elements.clear();
            self.clear_previews();
            self.world_preview = None;
            self.post_preview = None;
            // The 3D view must be on screen for the camera to move.
            self.easy.tab = EasyTab::View3d;
            self.files.mark_dirty();
        }
        self.finish_edit(result);
    }

    /// The mode switch of the top bar.
    pub(super) fn mode_switch(&mut self, ui: &mut Ui) {
        for (mode, text) in [
            (UiMode::Easy, EasyText::ModeEasy),
            (UiMode::Advanced, EasyText::ModeAdvanced),
        ] {
            let selected = self.settings.ui_mode == mode;
            let button = Button::new(strings::easy(text)).selected(selected);
            if ui
                .add(button)
                .on_hover_text(strings::easy(EasyText::ModeHint))
                .clicked()
            {
                self.settings.ui_mode = mode;
            }
        }
    }

    /// Draws the assistant and the view beside it; returns what the 3D view asked for.
    pub(super) fn easy_view(&mut self, root: &mut Ui) -> Vec<EditRequest> {
        let mut requests = Vec::new();
        let frame = Frame::new()
            .fill(theme::bg_raised())
            .inner_margin(Margin::same(14));
        egui::Panel::left("easy_assistant")
            .frame(frame)
            .exact_size(ASSISTANT_WIDTH)
            .show(root, |ui| {
                self.tour.note(TourTarget::Assistant, ui.max_rect());
                egui::ScrollArea::vertical().show(ui, |ui| self.easy_assistant(ui));
            });
        let frame = Frame::new().fill(theme::bg_deep());
        egui::CentralPanel::default().frame(frame).show(root, |ui| {
            self.tour.note(TourTarget::Viewport, ui.max_rect());
            ui.horizontal(|ui| {
                let tabs = [
                    (EasyTab::View3d, EasyText::Tab3d),
                    (EasyTab::Image, EasyText::TabImage),
                ];
                for (tab, text) in tabs {
                    ui.selectable_value(&mut self.easy.tab, tab, strings::easy(text));
                }
            });
            match self.easy.tab {
                EasyTab::View3d => {
                    let context = ViewportContext {
                        scene: &self.scene,
                        // Nothing is outlined or carries a gizmo: this view is for looking.
                        selection: None,
                        faces: &self.faces,
                        elements: &self.elements,
                        mesh_preview: &self.face_preview,
                        modifier_preview: &self.modifier_preview,
                        preview: self.preview,
                        view: self.view,
                    };
                    self.viewport.show(ui, &context, &mut requests);
                }
                EasyTab::Image => self.render.show_preview(ui),
            }
        });
        requests
    }

    fn easy_assistant(&mut self, ui: &mut Ui) {
        ui.label(
            RichText::new(strings::easy(EasyText::Title))
                .strong()
                .size(theme::scaled(18.0))
                .color(theme::accent()),
        );
        ui.label(
            RichText::new(strings::easy(EasyText::Hint))
                .small()
                .color(theme::text_dim()),
        );
        ui.add_space(12.0);

        ui.label(RichText::new(strings::easy(EasyText::StepShip)).strong());
        let ship = self.easy_ship_grid(ui);
        ui.add_space(10.0);

        ui.label(RichText::new(strings::easy(EasyText::StepAmbience)).strong());
        let ambience = self.easy_ambience_grid(ui);
        ui.add_space(10.0);

        ui.label(RichText::new(strings::easy(EasyText::StepRender)).strong());
        if self.render.status.running {
            ui.add(ProgressBar::new(self.render.status.progress).show_percentage());
            if ui
                .button(strings::render(strings::RenderText::Cancel))
                .clicked()
            {
                self.render.command = Some(RenderCommand::Cancel);
            }
        } else {
            let render = Button::new(RichText::new(strings::easy(EasyText::Render)).strong())
                .fill(theme::accent().gamma_multiply(0.35))
                .stroke(egui::Stroke::new(1.0, theme::accent()));
            let response = ui
                .add_sized([ui.available_width(), 34.0], render)
                .on_hover_text(strings::easy(EasyText::RenderHint));
            if response.clicked() {
                self.easy_render();
            }
        }
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);

        let built = self.easy.group.is_some();
        if !built {
            ui.label(
                RichText::new(strings::easy(EasyText::Empty))
                    .italics()
                    .color(theme::text_dim()),
            );
        }
        let vary = ui
            .add_enabled(built, Button::new(strings::easy(EasyText::Vary)))
            .on_hover_text(strings::easy(EasyText::VaryHint))
            .on_disabled_hover_text(strings::easy(EasyText::VaryHint));
        if vary.clicked() {
            self.easy_vary();
        }
        let advanced = ui
            .button(strings::easy(EasyText::ToAdvanced))
            .on_hover_text(strings::easy(EasyText::ToAdvancedHint));
        if advanced.clicked() {
            self.settings.ui_mode = UiMode::Advanced;
            self.layouts.active = Workspace::Scene;
        }
        ui.add_space(8.0);
        ui.separator();
        self.easy_templates(ui);

        if let Some(style) = ship {
            self.easy_pick_ship(style);
        } else if let Some(choice) = ambience {
            self.easy_pick_ambience(choice);
        }
    }
}
