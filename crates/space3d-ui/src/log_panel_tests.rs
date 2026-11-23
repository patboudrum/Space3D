use std::{fs, path::PathBuf};

use super::*;

fn temp_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("space3d-logpanel-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.join("space3d.log")
}

fn numbered(count: usize) -> String {
    (0..count).map(|i| format!("line {i:06}\n")).collect()
}

#[test]
fn a_cut_start_loses_its_half_line_and_a_whole_file_loses_nothing() {
    assert_eq!(tail_lines(b"half\nfull\nlast\n", true), ["full", "last"]);
    assert_eq!(
        tail_lines(b"half\nfull\nlast\n", false),
        ["half", "full", "last"]
    );
    assert!(tail_lines(b"", false).is_empty());
    assert!(tail_lines(b"only half", true).is_empty());
}

#[test]
fn only_the_newest_lines_are_kept() {
    let lines = tail_lines(numbered(MAX_LINES + 30).as_bytes(), false);
    assert_eq!(lines.len(), MAX_LINES);
    assert_eq!(lines[0], "line 000030");
    assert_eq!(
        lines.last().unwrap(),
        &format!("line {:06}", MAX_LINES + 29)
    );
}

#[test]
fn bytes_that_are_not_utf8_do_not_stop_the_reading() {
    let lines = tail_lines(b"ok \xff\xfe broken\nnext\n", false);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("ok "));
    assert_eq!(lines[1], "next");
}

#[test]
fn a_big_file_is_read_by_its_end_only() {
    let path = temp_file("big");
    // Far more than TAIL_BYTES, and a multi-byte character cut by the start of the window.
    let mut text = "é".repeat(50_000);
    text.push('\n');
    text.push_str(&numbered(20_000));
    fs::write(&path, &text).unwrap();
    let lines = read_tail(&path).unwrap();
    assert_eq!(lines.len(), MAX_LINES);
    assert_eq!(lines.last().unwrap(), "line 019999");
    assert!(lines.iter().all(|l| l.starts_with("line ")), "no half line");
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn levels_are_read_from_the_tracing_format() {
    let line = |level: &str| format!("2026-11-23T10:00:00.123456Z {level:>5} space3d_app: message");
    assert_eq!(level(&line("ERROR")), Level::Error);
    assert_eq!(level(&line("WARN")), Level::Warn);
    assert_eq!(level(&line("INFO")), Level::Other);
    // The word in the message does not count.
    assert_eq!(
        level("2026-11-23T10:00:00Z INFO x: ERROR WARN"),
        Level::Other
    );
    assert_eq!(level(""), Level::Other);
}

#[test]
fn the_panel_follows_growth_rotation_and_a_missing_file() {
    let path = temp_file("follow");
    let mut panel = LogPanel::default();
    panel.refresh(&path, 0.0);
    assert!(panel.problem.is_some(), "missing file is reported");
    assert!(panel.lines().is_empty());

    fs::write(&path, "a\nb\n").unwrap();
    panel.refresh(&path, 1.0);
    assert!(panel.problem.is_none(), "found again");
    assert_eq!(panel.lines(), ["a", "b"]);

    // Growth: not seen before the delay, seen after.
    fs::write(&path, "a\nb\nc\n").unwrap();
    panel.refresh(&path, 1.1);
    assert_eq!(panel.lines().len(), 2, "looked at too soon");
    panel.refresh(&path, 1.6);
    assert_eq!(panel.lines(), ["a", "b", "c"]);

    // Rotation: a fresh, shorter file.
    fs::write(&path, "z\n").unwrap();
    panel.refresh(&path, 3.0);
    assert_eq!(panel.lines(), ["z"]);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn the_panel_draws_in_both_languages_with_and_without_a_file() {
    let path = temp_file("draw");
    fs::write(
        &path,
        "t  INFO x: fine\nt  WARN x: careful\nt ERROR x: broken\n",
    )
    .unwrap();
    let ctx = egui::Context::default();
    crate::apply_theme(&ctx);
    let mut panel = LogPanel::default();
    for language in [space3d_i18n::Language::Fr, space3d_i18n::Language::En] {
        space3d_i18n::set_language(language);
        for file in [Some(path.as_path()), None] {
            let mut output = ctx.run_ui(Default::default(), |ui| panel.show(ui, file));
            output.textures_delta.clear();
        }
    }
    assert_eq!(panel.lines().len(), 3);
    space3d_i18n::set_language(space3d_i18n::Language::En);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn an_unchanged_file_is_not_read_again() {
    let path = temp_file("stamp");
    fs::write(&path, "a\nb\n").unwrap();
    let mut panel = LogPanel::default();
    panel.refresh(&path, 0.0);
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    // Other text, same size, same modification time: the stamp says nothing moved.
    fs::write(&path, "x\ny\n").unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    panel.refresh(&path, 5.0);
    assert_eq!(panel.lines(), ["a", "b"]);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}
