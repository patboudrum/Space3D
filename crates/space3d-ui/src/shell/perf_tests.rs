//! The performance overlay: the command toggles it, and it shows the numbers it was given.

use egui::epaint::Shape;
use egui::{Context, RawInput};

use super::*;
use crate::commands::Command;
use crate::viewport::PerfReport;

fn shell() -> (Context, Shell) {
    space3d_i18n::set_language(space3d_i18n::Language::En);
    let ctx = Context::default();
    crate::apply_theme(&ctx);
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "Vulkan".into(),
        device_type: "Cpu".into(),
    };
    let mut shell = Shell::new(Layouts::default(), gpu);
    shell.close_welcome();
    (ctx, shell)
}

/// Every text the frame paints.
fn painted_text(ctx: &Context, shell: &mut Shell) -> String {
    let mut output = ctx.run_ui(RawInput::default(), |ui| shell.show(ui));
    output.textures_delta.clear();
    let mut text = String::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut text);
    }
    text
}

fn collect(shape: &Shape, out: &mut String) {
    match shape {
        Shape::Text(t) => {
            out.push_str(t.galley.text());
            out.push('\n');
        }
        Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
        _ => {}
    }
}

fn report() -> PerfReport {
    PerfReport {
        draw_calls: 42,
        triangles: 130_000,
        objects_drawn: 5,
        objects_culled: 3,
        ..PerfReport::default()
    }
}

#[test]
fn the_overlay_is_off_until_the_command_turns_it_on_and_off_again() {
    let (ctx, mut shell) = shell();
    assert!(!shell.wants_perf());
    shell.set_perf(report());
    assert!(!painted_text(&ctx, &mut shell).contains("draw calls"));

    assert!(shell.run_command(Command::Performance));
    assert!(shell.wants_perf());
    shell.set_perf(report());
    let text = painted_text(&ctx, &mut shell);
    assert!(text.contains("42 draw calls"), "{text}");
    assert!(text.contains("130.0 k triangles"), "{text}");
    assert!(text.contains("Objects: 5 drawn · 3 culled"), "{text}");

    // With simplified objects the line says how many.
    shell.set_perf(PerfReport {
        objects_reduced: 2,
        ..report()
    });
    let text = painted_text(&ctx, &mut shell);
    assert!(
        text.contains("Objects: 5 drawn (2 simplified) · 3 culled"),
        "{text}"
    );

    assert!(shell.run_command(Command::Performance));
    assert!(!shell.wants_perf());
    assert!(!painted_text(&ctx, &mut shell).contains("draw calls"));
}

#[test]
fn the_choice_is_a_saved_setting() {
    let (_, mut shell) = shell();
    shell.run_command(Command::Performance);
    assert!(shell.settings().show_perf);
}
