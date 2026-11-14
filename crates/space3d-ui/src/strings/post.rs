//! Texts of the Post-processing section of the Properties panel.

use space3d_i18n::t;

/// A text of the Post-processing section in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostText {
    Title,
    Hint,
    Bloom,
    BloomHint,
    Threshold,
    ThresholdHint,
    Intensity,
    IntensityHint,
    Radius,
    RadiusHint,
    Taa,
    TaaHint,
    Feedback,
    FeedbackHint,
    Reset,
}

/// The text for `text`.
pub fn post(text: PostText) -> String {
    t(match text {
        PostText::Title => "post-title",
        PostText::Hint => "post-hint",
        PostText::Bloom => "post-bloom",
        PostText::BloomHint => "post-bloom-hint",
        PostText::Threshold => "post-threshold",
        PostText::ThresholdHint => "post-threshold-hint",
        PostText::Intensity => "post-intensity",
        PostText::IntensityHint => "post-intensity-hint",
        PostText::Radius => "post-radius",
        PostText::RadiusHint => "post-radius-hint",
        PostText::Taa => "post-taa",
        PostText::TaaHint => "post-taa-hint",
        PostText::Feedback => "post-feedback",
        PostText::FeedbackHint => "post-feedback-hint",
        PostText::Reset => "post-reset",
    })
}
