//! Properties panel driven by simulated egui events (no GPU, no window).

use egui::{Event, Modifiers, PointerButton, RawInput, Rect, Vec2, pos2};
use space3d_core::{
    AddMaterial, AddNode, ArrayParams, AssignMaterial, BooleanNodes, History, Material,
    MirrorParams, Modifier, ModifierKind, NodeId, NodeKind, PrimitiveKind, RemoveMaterial, Scene,
    SetMaterial, SetMesh, SetModifiers, SharedMesh,
};
use space3d_i18n::Language;

use super::*;

mod ao;
mod axis_names;
mod base_map;
mod boolean;
mod boolean_many;
mod boolean_modifier;
mod boolean_preview;
mod fog;
mod generator;
mod greebles;
mod lens;
mod light;
mod materials;
mod mirror;
mod mirror_clip;
mod mirror_link;
mod mirror_plane;
mod modifiers_header;
mod planet;
mod post;
mod reorder;
mod shadows;
mod star;
mod volume;
mod world;

struct Harness {
    egui: egui::Context,
    panel: PropertiesPanel,
    scene: Scene,
    history: History,
    node: NodeId,
    /// Selected face, as the shell would pass it.
    faces: Vec<u32>,
    /// Whether the node is selected (the panel shows the world alone when nothing is).
    selected: bool,
}

fn mirror() -> Modifier {
    Modifier::new(ModifierKind::Mirror(MirrorParams::default()))
}

fn array(count: u32) -> Modifier {
    Modifier::new(ModifierKind::Array(ArrayParams {
        count,
        ..ArrayParams::default()
    }))
}

impl Harness {
    fn new(kind: NodeKind, stack: Vec<Modifier>) -> Self {
        space3d_i18n::set_language(Language::En);
        let mut scene = Scene::new();
        let mut history = History::default();
        let node = scene.allocate_id();
        history
            .execute(&mut scene, AddNode::new(node, "Thing", kind))
            .unwrap();
        if !stack.is_empty() {
            history
                .execute(&mut scene, SetModifiers::new(node, stack))
                .unwrap();
        }
        Self {
            egui: egui::Context::default(),
            panel: PropertiesPanel::default(),
            scene,
            history,
            node,
            faces: Vec::new(),
            selected: true,
        }
    }

    fn cube(stack: Vec<Modifier>) -> Self {
        Self::new(NodeKind::Mesh(PrimitiveKind::Cube), stack)
    }

    fn frame(&mut self, events: Vec<Event>) -> Vec<EditRequest> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(320.0, 900.0))),
            events,
            ..Default::default()
        };
        let mut requests = Vec::new();
        let (panel, scene, faces) = (&mut self.panel, &self.scene, self.faces.clone());
        let node = self.selected.then_some(self.node);
        let mut output = self.egui.run_ui(input, |ui| {
            panel.show(ui, scene, (node, &faces), &mut requests)
        });
        output.textures_delta.clear();
        self.apply(&requests);
        requests
    }

    fn rect(&self, name: &str) -> Rect {
        self.panel
            .marks
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("no widget `{name}` in {:?}", self.panel.marks))
            .1
    }

    /// Settles layout (egui places widgets one frame late) and returns the centre of `name`.
    fn centre(&mut self, name: &str) -> egui::Pos2 {
        self.frame(vec![]);
        self.frame(vec![]);
        self.rect(name).center()
    }

    fn click(&mut self, at: egui::Pos2) -> Vec<EditRequest> {
        let mut all = self.frame(vec![Event::PointerMoved(at)]);
        all.extend(self.frame(vec![press(at, true)]));
        all.extend(self.frame(vec![press(at, false)]));
        all
    }

    /// Applies the requests like the shell does, right after the frame.
    fn apply(&mut self, requests: &[EditRequest]) {
        for request in requests {
            match request {
                EditRequest::SetModifiers { node, modifiers } => self
                    .history
                    .execute(&mut self.scene, SetModifiers::new(*node, modifiers.clone()))
                    .unwrap(),
                EditRequest::ApplyModifiers { node } => self
                    .history
                    .execute(&mut self.scene, space3d_core::ApplyModifiers::new(*node))
                    .unwrap(),
                EditRequest::Boolean {
                    target,
                    tools,
                    op,
                    keep_tool,
                } => self
                    .history
                    .execute(
                        &mut self.scene,
                        BooleanNodes::many(*target, tools.clone(), *op).keeping_tool(*keep_tool),
                    )
                    .unwrap(),
                EditRequest::AddMaterial(targets) => {
                    let id = self.scene.allocate_material_id();
                    let add = AddMaterial::new(id, Material::new("New"))
                        .assigned_to_all(targets.iter().copied());
                    self.history.execute(&mut self.scene, add).unwrap();
                }
                EditRequest::SetMaterial { id, material } => self
                    .history
                    .execute(&mut self.scene, SetMaterial::new(*id, material.clone()))
                    .unwrap(),
                EditRequest::AssignMaterial { targets, material } => self
                    .history
                    .execute(
                        &mut self.scene,
                        AssignMaterial::many(targets.clone(), *material),
                    )
                    .unwrap(),
                EditRequest::SetGenerator { node, recipe } => {
                    let mesh = space3d_core::generate_mesh(recipe).unwrap();
                    self.history
                        .execute(
                            &mut self.scene,
                            space3d_core::SetGenerated::new(*node, recipe.clone(), mesh),
                        )
                        .unwrap();
                }
                EditRequest::SetWorld(world) => self
                    .history
                    .execute(&mut self.scene, space3d_core::SetWorld::new(*world))
                    .unwrap(),
                EditRequest::SetLight(node, light) => self
                    .history
                    .execute(&mut self.scene, space3d_core::SetLight::new(*node, *light))
                    .unwrap(),
                EditRequest::SetVolume(node, volume) => self
                    .history
                    .execute(
                        &mut self.scene,
                        space3d_core::SetVolume::new(*node, *volume),
                    )
                    .unwrap(),
                EditRequest::SetLens(lens) => self
                    .history
                    .execute(&mut self.scene, space3d_core::SetLens::new(*lens))
                    .unwrap(),
                EditRequest::SetFog(fog) => self
                    .history
                    .execute(&mut self.scene, space3d_core::SetFog::new(*fog))
                    .unwrap(),
                EditRequest::SetAo(ao) => self
                    .history
                    .execute(&mut self.scene, space3d_core::SetAo::new(*ao))
                    .unwrap(),
                EditRequest::SetPost(post) => self
                    .history
                    .execute(&mut self.scene, space3d_core::SetPost::new(*post))
                    .unwrap(),
                EditRequest::SetShadows(shadows) => self
                    .history
                    .execute(&mut self.scene, space3d_core::SetShadows::new(*shadows))
                    .unwrap(),
                EditRequest::SetStar(node, star) => self
                    .history
                    .execute(&mut self.scene, space3d_core::SetStar::new(*node, *star))
                    .unwrap(),
                EditRequest::SetPlanet(node, planet) => self
                    .history
                    .execute(
                        &mut self.scene,
                        space3d_core::SetPlanet::new(*node, *planet),
                    )
                    .unwrap(),
                EditRequest::Scatter {
                    node,
                    faces,
                    params,
                } => {
                    let edit = space3d_core::scatter_greebles_on(&self.scene, *node, faces, params)
                        .unwrap();
                    self.history
                        .execute(&mut self.scene, SetMesh::new(*node, edit.mesh))
                        .unwrap();
                }
                EditRequest::RemoveMaterial(id) => self
                    .history
                    .execute(&mut self.scene, RemoveMaterial::new(*id))
                    .unwrap(),
                _ => {}
            }
        }
    }

    fn stack(&self) -> Vec<Modifier> {
        self.scene.node(self.node).unwrap().modifiers.clone()
    }
}

fn press(pos: egui::Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn one_stack(requests: &[EditRequest]) -> Vec<Modifier> {
    let [EditRequest::SetModifiers { modifiers, .. }] = requests else {
        panic!("expected exactly one SetModifiers, got {requests:?}");
    };
    modifiers.clone()
}

#[test]
fn draws_in_both_languages_and_asks_for_nothing_by_itself() {
    for language in Language::ALL {
        space3d_i18n::set_language(language);
        let mut h = Harness::cube(vec![mirror(), array(3)]);
        for _ in 0..3 {
            assert!(h.frame(vec![]).is_empty(), "{language:?}");
        }
    }
    // Nothing selected, a group and a mesh with a skipped modifier all draw.
    let mut h = Harness::new(NodeKind::Group, vec![]);
    assert!(h.frame(vec![]).is_empty());
    let mut h = Harness::cube(vec![mirror()]);
    h.history
        .execute(
            &mut h.scene,
            SetMesh::new(h.node, SharedMesh::new(PrimitiveKind::Plane.mesh().clone())),
        )
        .unwrap();
    assert_eq!(
        h.scene
            .node(h.node)
            .unwrap()
            .evaluated
            .as_ref()
            .unwrap()
            .skipped,
        vec![0]
    );
    assert!(h.frame(vec![]).is_empty());
    let mut requests = Vec::new();
    let mut panel = PropertiesPanel::default();
    let mut output = h.egui.run_ui(RawInput::default(), |ui| {
        panel.show(ui, &h.scene, (None, &[]), &mut requests)
    });
    output.textures_delta.clear();
    assert!(requests.is_empty());
}

#[test]
fn the_add_menu_appends_a_default_modifier() {
    let mut h = Harness::cube(vec![array(2)]);
    let add = h.centre("add");
    assert!(h.click(add).is_empty(), "opening the menu changes nothing");
    h.frame(vec![]);
    let item = h.centre("add-Mirror");
    let requests = h.click(item);
    let stack = one_stack(&requests);
    assert_eq!(stack.len(), 2);
    assert_eq!(stack[0], array(2));
    assert_eq!(stack[1], mirror());
    assert_eq!(h.stack().len(), 2, "applied by the harness");
    assert_eq!(
        h.scene.node(h.node).unwrap().mesh().unwrap().face_count(),
        24,
        "two cubes, mirrored"
    );
}

#[test]
fn remove_and_reorder_send_the_new_stack() {
    space3d_i18n::set_language(Language::En);
    let mut h = Harness::cube(vec![mirror(), array(4)]);
    let at = h.centre("Remove-0");
    assert_eq!(one_stack(&h.click(at)), vec![array(4)]);

    let mut h = Harness::cube(vec![mirror(), array(4)]);
    let at = h.centre("Down-0");
    assert_eq!(one_stack(&h.click(at)), vec![array(4), mirror()]);

    let mut h = Harness::cube(vec![mirror(), array(4)]);
    let at = h.centre("Up-1");
    assert_eq!(one_stack(&h.click(at)), vec![array(4), mirror()]);

    // The first cannot go up, the last cannot go down: the buttons are inert.
    let mut h = Harness::cube(vec![mirror(), array(4)]);
    let at = h.centre("Up-0");
    assert!(h.click(at).is_empty());
    let at = h.centre("Down-1");
    assert!(h.click(at).is_empty());
}

#[test]
fn the_enabled_checkbox_toggles_at_once() {
    let mut h = Harness::cube(vec![mirror()]);
    let at = h.centre("enabled-0");
    let stack = one_stack(&h.click(at));
    assert!(!stack[0].enabled);
    assert_eq!(stack[0].kind, mirror().kind);
}

#[test]
fn a_dragged_number_is_previewed_live_and_recorded_once_on_release() {
    let mut h = Harness::cube(vec![array(2)]);
    let from = h.centre("count-0");
    let mut requests = h.frame(vec![Event::PointerMoved(from)]);
    requests.extend(h.frame(vec![press(from, true)]));
    let mut previews = Vec::new();
    for dx in [10.0, 25.0, 40.0] {
        let frame = h.frame(vec![Event::PointerMoved(from + Vec2::new(dx, 0.0))]);
        assert!(
            frame
                .iter()
                .all(|r| matches!(r, EditRequest::PreviewModifiers { .. })),
            "only previews while dragging: {frame:?}"
        );
        previews.extend(frame);
    }
    assert!(!previews.is_empty(), "the drag is shown live");
    let Some(EditRequest::PreviewModifiers { node, modifiers }) = previews.last() else {
        unreachable!()
    };
    assert_eq!(*node, h.node);
    assert!(matches!(modifiers[0].kind, ModifierKind::Array(p) if p.count > 2));
    assert_eq!(
        h.stack(),
        vec![array(2)],
        "nothing is recorded while dragging"
    );
    assert!(h.panel.draft.is_some(), "the drag is held in a draft");
    requests.extend(h.frame(vec![press(from + Vec2::new(40.0, 0.0), false)]));
    let stack = one_stack(&requests);
    let ModifierKind::Array(p) = stack[0].kind else {
        panic!("still an array")
    };
    assert!(p.count > 2 && p.count <= 256, "count {}", p.count);
    assert!(h.panel.draft.is_none());
    assert_ne!(h.stack(), vec![array(2)], "the release changed the scene");
}

#[test]
fn dragging_a_number_back_to_its_start_drops_the_preview() {
    let mut h = Harness::cube(vec![array(2)]);
    let from = h.centre("count-0");
    h.frame(vec![Event::PointerMoved(from)]);
    h.frame(vec![press(from, true)]);
    let moved = h.frame(vec![Event::PointerMoved(from + Vec2::new(40.0, 0.0))]);
    assert!(
        moved
            .iter()
            .any(|r| matches!(r, EditRequest::PreviewModifiers { .. }))
    );
    h.frame(vec![Event::PointerMoved(from)]);
    let released = h.frame(vec![press(from, false)]);
    assert_eq!(
        released.len(),
        1,
        "no step recorded, the preview ends: {released:?}"
    );
    assert!(matches!(released[0], EditRequest::CancelPreview));
}

#[test]
fn releasing_a_number_without_changing_it_sends_nothing() {
    let mut h = Harness::cube(vec![array(2)]);
    let at = h.centre("relative-x-0");
    assert!(h.click(at).is_empty());
    assert!(h.panel.draft.is_none());
}

#[test]
fn typing_a_value_commits_when_the_field_loses_focus() {
    let mut h = Harness::cube(vec![array(2)]);
    let at = h.centre("constant-y-0");
    // A click without drag puts the DragValue in text-edit mode.
    h.click(at);
    h.frame(vec![Event::Text("1.5".into())]);
    h.frame(vec![]);
    let away = pos2(5.0, 690.0);
    let mut requests = h.frame(vec![Event::PointerMoved(away)]);
    requests.extend(h.frame(vec![press(away, true)]));
    requests.extend(h.frame(vec![press(away, false)]));
    requests.extend(h.frame(vec![]));
    let stack = one_stack(&requests);
    let ModifierKind::Array(p) = stack[0].kind else {
        panic!("still an array")
    };
    assert!(p.constant.y != 0.0, "{:?}", p.constant);
    assert_eq!(p.constant.x, 0.0);
    assert_eq!(p.constant.z, 0.0);
}

#[test]
fn the_draft_is_dropped_when_the_selection_changes() {
    let mut h = Harness::cube(vec![array(2)]);
    h.panel.draft = Some((h.node, vec![array(9)]));
    let mut requests = Vec::new();
    let panel = &mut h.panel;
    let scene = &h.scene;
    let mut output = h.egui.run_ui(RawInput::default(), |ui| {
        panel.show(ui, scene, (None, &[]), &mut requests)
    });
    output.textures_delta.clear();
    assert!(h.panel.draft.is_none());
    assert!(requests.is_empty());
}

#[test]
fn apply_bakes_the_stack_with_one_request() {
    let mut h = Harness::cube(vec![array(3)]);
    let at = h.centre("apply");
    let requests = h.click(at);
    assert_eq!(requests, vec![EditRequest::ApplyModifiers { node: h.node }]);
    let node = h.scene.node(h.node).unwrap();
    assert!(node.modifiers.is_empty());
    assert_eq!(node.base_mesh().unwrap().face_count(), 18);
}

#[test]
fn apply_is_inert_without_an_enabled_modifier() {
    let mut h = Harness::cube(vec![]);
    let at = h.centre("apply");
    assert!(h.click(at).is_empty(), "empty stack");

    let mut off = array(3);
    off.enabled = false;
    let mut h = Harness::cube(vec![off]);
    let at = h.centre("apply");
    assert!(h.click(at).is_empty(), "everything disabled");
}

#[test]
fn apply_is_inert_while_a_drag_is_pending() {
    let mut h = Harness::cube(vec![array(2)]);
    let from = h.centre("count-0");
    h.frame(vec![Event::PointerMoved(from)]);
    h.frame(vec![press(from, true)]);
    h.frame(vec![Event::PointerMoved(from + Vec2::new(30.0, 0.0))]);
    assert!(h.panel.draft.is_some());
    h.frame(vec![]);
    let apply = h.rect("apply");
    // The pointer is still down: a click on the button must not bake the saved stack.
    let at = apply.center();
    let requests = h.click(at);
    assert!(
        !requests
            .iter()
            .any(|r| matches!(r, EditRequest::ApplyModifiers { .. })),
        "{requests:?}"
    );
}

mod array;
