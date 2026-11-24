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
