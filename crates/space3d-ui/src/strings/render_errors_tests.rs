use space3d_i18n::Language;

use super::*;
use crate::strings::render_failed;

fn every_denoise_failure() -> Vec<DenoiseFailure> {
    vec![
        DenoiseFailure::Size {
            width: 64,
            height: 36,
            pixels: 100,
        },
        DenoiseFailure::OidnUnavailable("libOpenImageDenoise.so not found".into()),
        DenoiseFailure::Oidn("out of memory".into()),
    ]
}

fn every_failure() -> Vec<RenderFailure> {
    let mut all = vec![
        RenderFailure::NeedGpu,
        RenderFailure::Size {
            width: 0,
            height: 0,
        },
        RenderFailure::TooLarge {
            triangles: 90_000_000,
        },
        RenderFailure::Readback,
        RenderFailure::Crashed,
        RenderFailure::WorkerStart("Resource temporarily unavailable".into()),
        RenderFailure::BuilderStart("Resource temporarily unavailable".into()),
        RenderFailure::BuilderStopped,
        RenderFailure::PassesStopped,
    ];
    all.extend(every_denoise_failure().into_iter().map(RenderFailure::from));
    all
}

fn in_both_languages(check: impl Fn(Language)) {
    for language in [Language::Fr, Language::En] {
        space3d_i18n::set_language(language);
        check(language);
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn every_failure_has_a_text_in_both_languages() {
    in_both_languages(|language| {
        for failure in every_failure() {
            let text = render_failure(&failure);
            assert!(!text.is_empty(), "{language:?}: {failure:?}");
            assert!(
                !text.contains("error-"),
                "{language:?}: no text for {failure:?}: {text}"
            );
            assert!(!text.contains("{ $"), "{language:?}: unfilled {text}");
        }
    });
}

#[test]
fn the_french_text_is_not_the_english_message() {
    space3d_i18n::set_language(Language::Fr);
    for failure in every_failure() {
        assert_ne!(render_failure(&failure), failure.to_string(), "{failure:?}");
    }
    space3d_i18n::set_language(Language::En);
}

#[test]
fn no_two_failures_share_a_text() {
    in_both_languages(|language| {
        let mut seen = std::collections::BTreeMap::new();
        for failure in every_failure() {
            if let Some(other) = seen.insert(render_failure(&failure), format!("{failure:?}")) {
                panic!("{language:?}: {failure:?} and {other} read the same");
            }
        }
    });
}

#[test]
fn the_texts_carry_their_data() {
    space3d_i18n::set_language(Language::En);
    assert_eq!(
        render_failure(&RenderFailure::NeedGpu),
        "This graphics card cannot run the path tracer: choose the processor."
    );
    assert_eq!(
        render_failure(&RenderFailure::Size {
            width: 0,
            height: 360
        }),
        "The image size (0 × 360) is not valid."
    );
    assert_eq!(
        render_failure(&RenderFailure::TooLarge {
            triangles: 90_000_000
        }),
        "The scene is too large for the path tracer (90000000 triangles)."
    );
    assert_eq!(
        render_failure(&RenderFailure::Crashed),
        "The render thread crashed."
    );
    assert_eq!(
        render_failure(&RenderFailure::BuilderStopped),
        "The scene could not be built."
    );
    assert_eq!(
        render_failure(&RenderFailure::PassesStopped),
        "The calculation of the passes stopped."
    );
    assert_eq!(
        render_failure(&DenoiseFailure::Oidn("out of memory".into()).into()),
        "Intel OIDN failed: out of memory"
    );
    assert_eq!(
        render_failure(
            &DenoiseFailure::Size {
                width: 64,
                height: 36,
                pixels: 100
            }
            .into()
        ),
        "The image is 64 × 36 but a buffer holds 100 pixels."
    );
    assert_eq!(
        render_failed(&RenderFailure::Readback),
        "The render failed: Cannot read the picture back from the graphics card."
    );
    space3d_i18n::set_language(Language::Fr);
    assert_eq!(
        render_failure(&RenderFailure::NeedGpu),
        "Cette carte graphique ne peut pas lancer le traceur de chemins : choisissez le processeur."
    );
    assert_eq!(
        render_failed(&RenderFailure::Crashed),
        "Le rendu a échoué : Le thread de rendu a planté."
    );
    space3d_i18n::set_language(Language::En);
}
