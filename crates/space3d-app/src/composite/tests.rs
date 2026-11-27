//! Tests of `composite`.

use space3d_ui::{DenoiseMode, GpuSummary, Layouts};

use super::*;
use crate::path_render_tests::{settle, started};

fn shell() -> Shell {
    let gpu = GpuSummary {
        name: "test".into(),
        backend: "test".into(),
        device_type: "test".into(),
    };
    Shell::new(Layouts::default(), gpu)
}

#[test]
fn the_render_reaches_the_compositor_as_linear_light() {
    let Some((mut render, ctx, s)) = started(4, DenoiseMode::Off) else {
        return;
    };
    assert!(render.source_stamp().is_none() && render.source_picture().is_none());
    settle(&mut render, &ctx, &s);
    let picture = render.source_picture().expect("a picture");
    assert_eq!(picture.size, [32, 24]);
    assert_eq!(picture.rgba.len(), 32 * 24 * 4);
    // The sky of the test scene is (0.3, 0.4, 0.6) in linear light, seen in a corner.
    for (got, want) in picture.rgba[..3].iter().zip([0.3, 0.4, 0.6]) {
        assert!((got - want).abs() < 0.02, "{got} vs {want}");
    }
    assert_eq!(picture.rgba[3], 1.0);
    let stamp = render.source_stamp().expect("a stamp");
    assert_eq!(
        render.source_stamp(),
        Some(stamp),
        "stable while nothing changes"
    );
}

/// Calls `wire` until the evaluation in flight has landed.
fn wire_until_idle(
    composite: &mut Composite,
    shell: &mut Shell,
    render: &PathRender,
    ctx: &Context,
) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    composite.wire(shell, render, ctx);
    while composite.busy() {
        assert!(
            std::time::Instant::now() < end,
            "the evaluation never ended"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
        composite.wire(shell, render, ctx);
    }
}

#[test]
fn the_preview_is_made_only_when_visible_and_only_when_something_changed() {
    let Some((mut render, ctx, s)) = started(4, DenoiseMode::Off) else {
        return;
    };
    let (device, queue) = crate::path_render_tests::device().expect("a device");
    let mut composite = Composite::new(&device, &queue);
    let mut shell = shell();
    settle(&mut render, &ctx, &s);
    // Not on screen: nothing is evaluated.
    shell.set_active(Workspace::Model);
    assert!(!composite.wire(&mut shell, &render, &ctx));
    assert!(!composite.busy() && shell.composite_texture().is_none());
    // On screen: the job leaves at once, the picture comes later, without the caller waiting.
    shell.set_active(Workspace::Composite);
    assert!(!composite.wire(&mut shell, &render, &ctx));
    assert!(composite.busy() && shell.composite_busy());
    assert!(shell.composite_texture().is_none(), "not there yet");
    wire_until_idle(&mut composite, &mut shell, &render, &ctx);
    assert_eq!(shell.composite_texture().map(|t| t.1), Some([32, 24]));
    assert!(shell.composite_error().is_none());
    assert!(!shell.composite_busy());
    // Nothing changed: nothing is evaluated again.
    assert!(!composite.wire(&mut shell, &render, &ctx));
    assert!(!composite.busy());
    // A new graph is evaluated, and the old picture stays on show meanwhile.
    shell.set_composite_graph(Graph::default());
    assert!(!composite.wire(&mut shell, &render, &ctx));
    assert!(composite.busy() && shell.composite_texture().is_some());
    assert_eq!(
        composite.latest, 2,
        "each change makes the previous job stale"
    );
    wire_until_idle(&mut composite, &mut shell, &render, &ctx);
    // A new render brings a new stamp, and with it a new evaluation.
    let before = render.source_stamp();
    let (scene, camera) = crate::path_render_tests::scene();
    render.start(&scene, &camera, &s);
    settle(&mut render, &ctx, &s);
    assert_ne!(render.source_stamp(), before);
    composite.wire(&mut shell, &render, &ctx);
    assert!(composite.busy());
    wire_until_idle(&mut composite, &mut shell, &render, &ctx);
    assert!(shell.composite_texture().is_some());
}

#[test]
fn a_reply_to_an_older_job_is_not_shown() {
    let (device, queue) =
        crate::path_render_tests::device().map_or((None, None), |(d, q)| (Some(d), Some(q)));
    let (Some(device), Some(queue)) = (device, queue) else {
        return;
    };
    let ctx = Context::default();
    let mut composite = Composite::new(&device, &queue);
    let mut shell = shell();
    composite.latest = 7;
    composite.busy = true;
    let stale = Reply {
        id: 6,
        outcome: Outcome::Picture([1, 1], vec![255; 4]),
    };
    assert!(!composite.apply(stale, &mut shell, &ctx));
    assert!(composite.busy() && shell.composite_texture().is_none());
    let failed = Reply {
        id: 7,
        outcome: Outcome::Failed(ImageFailure::NoRender),
    };
    assert!(composite.apply(failed, &mut shell, &ctx));
    assert!(matches!(
        shell.composite_error(),
        Some(ImageFailure::NoRender)
    ));
    assert!(!composite.busy() && !shell.composite_busy());
    let fresh = Reply {
        id: 7,
        outcome: Outcome::Picture([1, 1], vec![255; 4]),
    };
    assert!(composite.apply(fresh, &mut shell, &ctx));
    assert_eq!(shell.composite_texture().map(|t| t.1), Some([1, 1]));
    assert!(shell.composite_error().is_none());
}
