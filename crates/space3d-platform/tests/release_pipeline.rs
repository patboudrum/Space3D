//! The release pipeline files (P10.3, ADR-0214) must stay consistent with each other: what the
//! notices tool accepts must be allowed by `cargo deny`, and the release workflow must refuse to
//! ship without the third-party notices.

const ABOUT: &str = include_str!("../../../about.toml");
const DENY: &str = include_str!("../../../deny.toml");
const RELEASE: &str = include_str!("../../../.github/workflows/release.yml");
const APPIMAGE: &str = include_str!("../../../.github/workflows/linux-appimage.yml");

/// The quoted entries of `key = [ ... ]` in a TOML file (comments after `#` ignored).
fn list(toml: &str, header: &str, key: &str) -> Vec<String> {
    let after_header = if header.is_empty() {
        toml
    } else {
        toml.split(header).nth(1).expect("header not found")
    };
    let start = after_header
        .find(&format!("{key} = ["))
        .unwrap_or_else(|| panic!("`{key}` not found"));
    let body = &after_header[start..];
    let body = &body[..body.find(']').expect("closing bracket")];
    body.lines()
        .map(|l| l.split('#').next().unwrap_or(""))
        .flat_map(|l| l.split('"').skip(1).step_by(2))
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_licence_the_notices_accept_is_allowed_by_deny() {
    let accepted = list(ABOUT, "", "accepted");
    let allowed = list(DENY, "[licenses]", "allow");
    assert!(accepted.len() > 5, "parsed {accepted:?}");
    for licence in &accepted {
        assert!(
            allowed.contains(licence),
            "{licence} is accepted by about.toml but not allowed by deny.toml"
        );
    }
    for licence in &allowed {
        assert!(
            accepted.contains(licence),
            "{licence} is allowed by deny.toml but not accepted by about.toml: the notices would fail"
        );
    }
}

#[test]
fn the_release_refuses_to_ship_without_notices_or_with_a_wrong_tag() {
    assert!(RELEASE.contains("REQUIRE_NOTICES=1 ./packaging/linux/build-appimage.sh"));
    assert!(RELEASE.contains("REQUIRE_NOTICES=1 SMOKE_LAUNCH=1"));
    assert!(RELEASE.contains("build.ps1 -RequireNotices"));
    assert!(RELEASE.contains("(Get-ChildItem out/Space3D-*-setup.exe).FullName -RequireNotices"));
    assert!(RELEASE.contains("./scripts/release-version.sh \"$GITHUB_REF_NAME\""));
}

#[test]
fn the_release_only_drafts_and_never_publishes() {
    assert!(RELEASE.contains("--draft"));
    assert!(!RELEASE.contains("--latest"));
    assert!(!RELEASE.contains("cargo publish"));
}

/// The smoke test launches the application under Xvfb: winit loads `libxkbcommon-x11` at start
/// and panics without it (found by the first release run: Ubuntu runners only have the `-dev`
/// package of libxkbcommon).
#[test]
fn the_workflows_that_launch_the_app_install_the_x11_keyboard_library() {
    for (name, text) in [("release.yml", RELEASE), ("linux-appimage.yml", APPIMAGE)] {
        assert!(text.contains("SMOKE_LAUNCH=1"), "{name} launches the app");
        assert!(text.contains("libxkbcommon-x11-0"), "{name}");
    }
}
