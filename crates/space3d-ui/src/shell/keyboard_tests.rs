//! Keyboard-only use of the whole window: Tab walks every control, reaches the 3D view and
//! never gets stuck.

use egui::{Event, Key, Modifiers, RawInput};

use super::*;
use crate::settings::{Settings, UiMode};

fn tab(forward: bool) -> RawInput {
    let modifiers = if forward {
        Modifiers::NONE
    } else {
        Modifiers::SHIFT
    };
    RawInput {
        events: vec![
            Event::ModifiersChanged(modifiers),
            Event::Key {
                key: Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            },
        ],
        ..Default::default()
    }
}

fn run(ctx: &egui::Context, shell: &mut Shell, input: RawInput) {
    let mut output = ctx.run_ui(input, |ui| shell.show(ui));
    output.textures_delta.clear();
}

/// The focus after each Tab press, until it comes back to where it started (or 400 presses).
fn tab_cycle(mode: UiMode, forward: bool) -> (Vec<Option<egui::Id>>, bool) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let ctx = egui::Context::default();
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_settings(Settings {
        ui_mode: mode,
        onboarded: true,
        ..Settings::default()
    });
    for _ in 0..3 {
        run(&ctx, &mut shell, RawInput::default());
    }
    let mut stops = Vec::new();
    let mut view_reached = false;
    for _ in 0..400 {
        run(&ctx, &mut shell, tab(forward));
        run(&ctx, &mut shell, RawInput::default());
        view_reached |= shell.viewport.shows_keyboard_focus();
        let now = ctx.memory(|m| m.focused());
        if stops.first() == Some(&now) {
            return (stops, view_reached);
        }
        stops.push(now);
    }
    panic!("Tab never came back to its start: the focus is trapped or the order is endless");
}

#[test]
fn tab_walks_the_window_in_both_directions_and_reaches_the_3d_view() {
    for mode in [UiMode::Advanced, UiMode::Easy] {
        let (forward, view_forward) = tab_cycle(mode, true);
        let (backward, view_backward) = tab_cycle(mode, false);
        assert!(forward.len() >= 8, "{mode:?}: {} stops", forward.len());
        assert!(forward.iter().all(Option::is_some), "{mode:?}: focus lost");
        assert_eq!(forward.len(), backward.len(), "{mode:?}: same stops");
        assert!(
            view_forward && view_backward,
            "{mode:?}: the 3D view is skipped"
        );
    }
}

fn key(key: Key) -> RawInput {
    RawInput {
        events: vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    }
}

fn settled_shell(ctx: &egui::Context, mode: UiMode) -> Shell {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.set_settings(Settings {
        ui_mode: mode,
        onboarded: true,
        language: space3d_i18n::LanguagePref::En,
        ..Settings::default()
    });
    for _ in 0..3 {
        run(ctx, &mut shell, RawInput::default());
    }
    shell
}

#[test]
fn the_palette_goes_to_the_3d_view_in_one_step_and_the_arrows_then_orbit() {
    for mode in [UiMode::Advanced, UiMode::Easy] {
        let ctx = egui::Context::default();
        let mut shell = settled_shell(&ctx, mode);
        assert!(!shell.viewport.shows_keyboard_focus());
        // Through the palette, as a keyboard user would: open it, type, Enter.
        shell.open_palette();
        shell.set_palette_query("go to the 3d");
        assert_eq!(
            shell.palette_matches("go to the 3d")[0],
            Command::FocusViewport
        );
        run(&ctx, &mut shell, RawInput::default());
        run(&ctx, &mut shell, key(Key::Enter));
        assert!(!shell.palette_is_open(), "{mode:?}");
        for _ in 0..2 {
            run(&ctx, &mut shell, RawInput::default());
        }
        assert!(shell.viewport.shows_keyboard_focus(), "{mode:?}: no ring");
        assert!(ctx.memory(|m| m.focused()).is_some(), "{mode:?}: no focus");
        // The camera answers the arrows without the pointer.
        run(&ctx, &mut shell, key(Key::ArrowRight));
        let frame = shell.take_viewport_frame().expect("the view was drawn");
        assert!(frame.orbit[0] > 0.0, "{mode:?}: {:?}", frame.orbit);
        // Escape gives the view back.
        run(&ctx, &mut shell, key(Key::Escape));
        run(&ctx, &mut shell, RawInput::default());
        assert!(!shell.viewport.shows_keyboard_focus(), "{mode:?}: stuck");
    }
}

#[test]
fn going_to_the_3d_view_is_offered_only_while_it_is_on_screen_and_never_fires_later() {
    let ctx = egui::Context::default();
    let mut shell = settled_shell(&ctx, UiMode::Advanced);
    assert!(shell.command_enabled(Command::FocusViewport));
    // A request made, then the view hidden: it must not grab the focus when it comes back.
    shell.viewport.request_focus();
    shell.layouts.active = Workspace::Composite;
    for _ in 0..3 {
        run(&ctx, &mut shell, RawInput::default());
    }
    assert!(!shell.command_enabled(Command::FocusViewport));
    shell.layouts.active = Workspace::Model;
    for _ in 0..3 {
        run(&ctx, &mut shell, RawInput::default());
    }
    assert!(!shell.viewport.shows_keyboard_focus());
}
