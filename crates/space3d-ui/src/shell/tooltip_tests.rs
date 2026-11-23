//! Census of the buttons that have no tooltip.
//!
//! The real shell is drawn (every workspace, both modes, one node of every kind selected, the
//! dialogs), every button egui reports to the accessibility tree is hovered with the mouse, and
//! the test notes whether a tooltip opens. Nothing is clicked.
//!
//! Two rules come out of it:
//! * a control with **no visible label** (icon, bare check box) must have a tooltip, always;
//! * a labelled button may go without one only if it is in [`NO_TOOLTIP_YET`] (empty since E9.3e). The list is exact
//!   in both directions: a new button without a tooltip fails, and so does a listed button that
//!   got its tooltip (remove it from the list). It can only shrink.
//!
//! Not counted: choices among options and the headers of collapsible sections (the label says
//! it all), the names of scene nodes in the outliner, and the close button egui puts on its
//! own windows.

use std::collections::BTreeSet;

use egui::accesskit::{Node, Role};
use egui::{Event, Pos2, RawInput};

use super::*;
use crate::settings::{Settings, UiMode};

/// What the census knows about one button.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Seen {
    /// Where it was found (workspace, mode, selection…).
    context: String,
    /// Its visible label (empty for an icon-only button).
    label: String,
    /// Role as the accessibility tree reports it.
    role: String,
    tip: bool,
}

fn shell() -> (egui::Context, Shell) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    ctx.enable_accesskit();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.tooltip_grace_time = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_settings(Settings {
        onboarded: true,
        ..Settings::default()
    });
    (ctx, shell)
}

fn run(
    ctx: &egui::Context,
    shell: &mut Shell,
    pointer: Option<Pos2>,
) -> Option<egui::accesskit::TreeUpdate> {
    let mut input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            Pos2::ZERO,
            egui::vec2(1600.0, 1000.0),
        )),
        // A made-up clock, one pass = 0.1 s: animations and tooltip timing must not depend on
        // how loaded the machine is, or the census changes from one run to the next.
        time: Some(ctx.cumulative_pass_nr() as f64 * 0.1),
        predicted_dt: 0.1,
        ..RawInput::default()
    };
    input.events.push(match pointer {
        Some(pos) => Event::PointerMoved(pos),
        None => Event::PointerGone,
    });
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
    output.platform_output.accesskit_update
}

/// The egui id behind an accessibility node id (egui makes the second from the first).
fn widget_id(bits: u64) -> egui::Id {
    // SAFETY: `unsafe` only by egui's contract on entropy, not for memory: the bits are the
    // ones of an `Id` egui itself hashed and handed to the accessibility tree.
    unsafe { egui::Id::from_high_entropy_bits(bits) }
}

fn node_id_of(tree: &egui::accesskit::TreeUpdate, node: &Node) -> u64 {
    tree.nodes
        .iter()
        .find(|(_, n)| std::ptr::eq(n, node))
        .map(|(id, _)| id.0)
        .expect("the node comes from this tree")
}

fn is_button(node: &Node) -> bool {
    matches!(
        node.role(),
        Role::Button | Role::CheckBox | Role::RadioButton | Role::MenuItem
    )
}

/// Draws the shell as it is and hovers every button it shows.
/// Draws until the workers the shell started (a generated mesh, a modifier stack…) are done:
/// their progress indicators move the buttons around, so the census would depend on timing.
fn settle(ctx: &egui::Context, shell: &mut Shell) {
    for _ in 0..2000 {
        run(ctx, shell, None);
        let busy = shell.live_run.is_some()
            || shell.stack_run.is_some()
            || shell.boolean_run.is_some()
            || shell.apply_run.is_some()
            || shell.opening.is_some()
            || shell.importing.is_some()
            || shell.image_loading.is_some();
        if !busy {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    run(ctx, shell, None);
}

fn census(ctx: &egui::Context, shell: &mut Shell, context: &str, out: &mut BTreeSet<Seen>) {
    settle(ctx, shell);
    let Some(tree) = run(ctx, shell, None) else {
        panic!("accessibility is on, the tree must come out");
    };
    let node_names: Vec<String> = shell
        .scene()
        .walk()
        .into_iter()
        .filter_map(|(id, _)| shell.scene().node(id).map(|n| n.name.clone()))
        .collect();
    let buttons: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(_, node)| is_button(node))
        // Choices among options (egui reports them as a button with a toggled state: the label
        // is the choice), section headers, rows of the outliner, egui's own buttons.
        .filter(|(_, node)| node.role() != Role::Button || node.toggled().is_none())
        .filter(|(_, node)| {
            let label = node.label().unwrap_or_default();
            let header = node.role() == Role::Button && SECTION_HEADERS.contains(&label);
            !header && !node_names.iter().any(|name| name == label) && !EGUI_OWN.contains(&label)
        })
        .filter_map(|(_, node)| {
            let rect = node.bounds()?;
            let center = Pos2::new(
                ((rect.x0 + rect.x1) / 2.0) as f32,
                ((rect.y0 + rect.y1) / 2.0) as f32,
            );
            Some((center, node.label().unwrap_or_default().to_owned(), node))
        })
        .collect();
    for (center, label, node) in buttons {
        let id = widget_id(node_id_of(&tree, node));
        // The layout can still move a little between two passes (a row of buttons that wraps
        // differently): aim again at where the button really is.
        let mut aim = center;
        let mut reached = false;
        let mut tip = false;
        // A few tries: the layout can still move after the first pass, and a tooltip needs the
        // pointer to stay on the button for a pass to open. A tooltip that never opens in any
        // of them is a button without one.
        for _ in 0..4 {
            run(ctx, shell, Some(aim));
            run(ctx, shell, Some(aim));
            let Some(response) = ctx.read_response(id) else {
                break;
            };
            aim = response.rect.center();
            if response.contains_pointer() {
                reached = true;
                tip = response.is_tooltip_open();
                if tip {
                    break;
                }
            }
        }
        // Not reached: under a window, scrolled out of its panel…, the mouse cannot get there.
        if !reached {
            continue;
        }
        out.insert(Seen {
            context: context.to_owned(),
            label,
            role: format!("{:?}", node.role()),
            tip,
        });
    }
    run(ctx, shell, None);
}

/// Labelled buttons known to go without a tooltip (English labels, as the test runs in English).
/// Fix one by adding `.on_hover_text(..)` and remove it here; never add to this list a button
/// whose action is not obvious from its label.
const NO_TOOLTIP_YET: &[&str] = &[];

/// Collapsible sections of the properties panel (egui reports them as plain buttons).
const SECTION_HEADERS: &[&str] = &[
    "Camera",
    "Fog",
    "Shadows",
    "Ambient occlusion",
    "Post-processing",
    "Scatter",
];

/// Egui's own button on its windows.
const EGUI_OWN: &[&str] = &["Close window"];

/// Every state of the shell the census draws: `(name, how to get there)`.
type Setup = Box<dyn Fn(&mut Shell)>;

fn nodes() -> Vec<(String, Setup)> {
    use space3d_core::{LightKind, PlanetKind, StarKind, VolumeShape};
    let mut list: Vec<(String, Setup)> = vec![
        ("nothing selected".into(), Box::new(|_| {})),
        (
            "planet".into(),
            Box::new(|s| {
                s.apply(EditRequest::AddPlanet {
                    kind: PlanetKind::Ice,
                    parent: None,
                })
            }),
        ),
        (
            "star".into(),
            Box::new(|s| {
                s.apply(EditRequest::AddStar {
                    kind: StarKind::Sun,
                    parent: None,
                })
            }),
        ),
        (
            "area light".into(),
            Box::new(|s| {
                s.apply(EditRequest::AddLight {
                    kind: LightKind::Area,
                    parent: None,
                })
            }),
        ),
        (
            "volume".into(),
            Box::new(|s| {
                s.apply(EditRequest::AddVolume {
                    shape: VolumeShape::Sphere,
                    parent: None,
                })
            }),
        ),
        (
            // Two cubes, the selected one with a modifier: the boolean section lists the other
            // cube and "Apply" (modifiers) is enabled.
            "cube with a modifier".into(),
            Box::new(|s| {
                use space3d_core::{ArrayParams, Modifier, ModifierKind, NodeKind, PrimitiveKind};
                for _ in 0..2 {
                    s.apply(EditRequest::Add {
                        kind: NodeKind::Mesh(PrimitiveKind::Cube),
                        parent: None,
                    });
                }
                let node = s.selection().expect("the new cube is selected");
                s.apply(EditRequest::SetModifiers {
                    node,
                    modifiers: vec![Modifier::new(ModifierKind::Array(ArrayParams::default()))],
                });
            }),
        ),
    ];
    for generator in space3d_core::generators() {
        let id = generator.id();
        list.push((
            format!("generator {id}"),
            Box::new(move |s| {
                s.apply(EditRequest::AddGenerated {
                    generator: id,
                    parent: None,
                })
            }),
        ));
    }
    list
}

/// A dialog of the shell: its name and how to open it.
type Dialog = (&'static str, fn(&mut Shell));

fn dialogs() -> Vec<Dialog> {
    vec![
        ("settings", |s| s.settings_open = true),
        ("welcome", |s| s.open_welcome()),
        ("shortcuts", |s| s.open_shortcuts()),
        ("tour", |s| s.start_tour()),
        ("templates", |s| s.open_template_gallery()),
        ("save template", |s| s.open_save_template()),
        ("export image", |s| s.open_image_dialog()),
        ("open project", |s| {
            s.open_path_dialog(files::PathMode::Open)
        }),
        ("save project", |s| {
            s.open_path_dialog(files::PathMode::SaveAs)
        }),
        ("import model", |s| {
            s.open_path_dialog(files::PathMode::Import)
        }),
        ("export model", |s| {
            s.open_path_dialog(files::PathMode::Export)
        }),
        ("load image", |s| s.open_path_dialog(files::PathMode::Image)),
    ]
}

fn fresh(mode: UiMode) -> (egui::Context, Shell) {
    let (ctx, mut shell) = shell();
    shell.set_settings(Settings {
        ui_mode: mode,
        onboarded: true,
        language: space3d_i18n::LanguagePref::En,
        ..Settings::default()
    });
    (ctx, shell)
}

/// Hovers every button of every state; the result is what the two rules are checked against.
fn census_all() -> &'static BTreeSet<Seen> {
    // Once for the three tests: it is the heaviest test of the crate, and the others share the
    // machine with it.
    static CENSUS: std::sync::OnceLock<BTreeSet<Seen>> = std::sync::OnceLock::new();
    CENSUS.get_or_init(census_everything)
}

fn census_everything() -> BTreeSet<Seen> {
    let mut out = BTreeSet::new();
    for mode in [UiMode::Advanced, UiMode::Easy] {
        let (ctx, mut shell) = fresh(mode);
        for ws in Workspace::ALL {
            shell.set_active(ws);
            census(&ctx, &mut shell, &format!("{mode:?}/{ws:?}"), &mut out);
        }
        if mode == UiMode::Advanced {
            for (name, setup) in nodes() {
                let (ctx, mut shell) = fresh(mode);
                shell.set_active(Workspace::Model);
                setup(&mut shell);
                census(&ctx, &mut shell, &format!("{mode:?}/{name}"), &mut out);
            }
        }
        for (name, setup) in dialogs() {
            let (ctx, mut shell) = fresh(mode);
            setup(&mut shell);
            census(&ctx, &mut shell, &format!("{mode:?}/{name}"), &mut out);
        }
    }
    out
}

fn untipped(seen: &BTreeSet<Seen>) -> BTreeSet<String> {
    seen.iter()
        .filter(|s| !s.tip && !s.label.is_empty())
        .map(|s| s.label.clone())
        .collect()
}

#[test]
fn the_census_sees_the_buttons_and_tells_tooltips_apart() {
    let seen = census_all();
    let with = seen.iter().filter(|s| s.tip).count();
    let without = seen.iter().filter(|s| !s.tip).count();
    assert!(seen.len() >= 400, "only {} buttons seen", seen.len());
    assert!(with >= 100, "only {with} buttons with a tooltip");
    // The list of buttons without a tooltip is empty: what proves the census can tell a
    // missing tooltip is the ratchet below, which fails on the first one that comes back.
    assert_eq!(without, 0, "buttons without a tooltip: {without}");
    for context in [
        "Advanced/Render",
        "Easy/Model",
        "Advanced/generator ship",
        "Advanced/settings",
    ] {
        assert!(
            seen.iter().any(|s| s.context == context),
            "nothing seen in {context}"
        );
    }
}

#[test]
fn every_control_without_a_label_has_a_tooltip() {
    let seen = census_all();
    let bare: Vec<_> = seen
        .iter()
        .filter(|s| !s.tip && s.label.is_empty())
        .map(|s| format!("{} ({})", s.context, s.role))
        .collect();
    assert!(
        bare.is_empty(),
        "controls with neither a label nor a tooltip:\n{}",
        bare.join("\n")
    );
}

#[test]
fn labelled_buttons_without_a_tooltip_are_exactly_the_known_list() {
    let found = untipped(census_all());
    let known: BTreeSet<String> = NO_TOOLTIP_YET.iter().map(|s| (*s).to_owned()).collect();
    let new: Vec<_> = found.difference(&known).collect();
    let fixed: Vec<_> = known.difference(&found).collect();
    assert!(
        new.is_empty(),
        "new buttons without a tooltip (give them `.on_hover_text(..)`): {new:?}"
    );
    assert!(
        fixed.is_empty(),
        "these now have a tooltip everywhere, remove them from NO_TOOLTIP_YET: {fixed:?}"
    );
}

/// Prints the list to paste into [`NO_TOOLTIP_YET`].
#[test]
#[ignore = "prints the census"]
fn print_the_census() {
    let seen = census_all();
    for button in seen.iter().filter(|s| !s.tip) {
        println!("{:?} ({}) in {}", button.label, button.role, button.context);
    }
    for label in untipped(seen) {
        println!("    {label:?},");
    }
}
