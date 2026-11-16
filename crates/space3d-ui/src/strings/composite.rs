//! Texts of the compositing panels.

use space3d_compositor::{BlendMode, NodeKind};
use space3d_i18n::t;

/// A fixed text of the compositing panels in the current language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositeText {
    Empty,
    Busy,
    Reset,
    ResetHint,
    Stops,
    Amount,
    Mode,
    Factor,
    SourceName,
    Add,
    Delete,
    Cycle,
}

/// The text for `text`.
pub fn composite(text: CompositeText) -> String {
    t(match text {
        CompositeText::Empty => "composite-empty",
        CompositeText::Busy => "composite-busy",
        CompositeText::Reset => "composite-reset",
        CompositeText::ResetHint => "composite-reset-hint",
        CompositeText::Stops => "composite-stops",
        CompositeText::Amount => "composite-amount",
        CompositeText::Mode => "composite-mode",
        CompositeText::Factor => "composite-factor",
        CompositeText::SourceName => "composite-source-name",
        CompositeText::Add => "composite-add",
        CompositeText::Delete => "composite-delete",
        CompositeText::Cycle => "composite-cycle",
    })
}

/// Title of a node.
pub fn composite_node(kind: &NodeKind) -> String {
    t(match kind {
        NodeKind::Source { .. } => "composite-node-source",
        NodeKind::Exposure { .. } => "composite-node-exposure",
        NodeKind::Saturation { .. } => "composite-node-saturation",
        NodeKind::Mix { .. } => "composite-node-mix",
        NodeKind::Output => "composite-node-output",
    })
}

/// Name of a blend mode in the list.
pub fn blend_mode(mode: BlendMode) -> String {
    t(match mode {
        BlendMode::Mix => "composite-blend-mix",
        BlendMode::Add => "composite-blend-add",
        BlendMode::Multiply => "composite-blend-multiply",
        BlendMode::Screen => "composite-blend-screen",
    })
}
