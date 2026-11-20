//! Typed reasons of the checks of the operators and primitives (E2.5q).
//!
//! The messages are English, for the log; an interface matches on the variants to show its own
//! text, so no sentence of the engine reaches the user untranslated.

use thiserror::Error;

/// A parameter of a primitive, an operator or a modifier that can be rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[allow(missing_docs)] // each variant is the parameter it is named after
pub enum Param {
    #[error("radius")]
    Radius,
    #[error("height")]
    Height,
    #[error("width")]
    Width,
    #[error("depth")]
    Depth,
    #[error("segments")]
    Segments,
    #[error("rings")]
    Rings,
    #[error("major_radius")]
    MajorRadius,
    #[error("minor_radius")]
    MinorRadius,
    #[error("major_segments")]
    MajorSegments,
    #[error("minor_segments")]
    MinorSegments,
    #[error("x_segments")]
    XSegments,
    #[error("z_segments")]
    ZSegments,
    #[error("size.x")]
    SizeX,
    #[error("size.y")]
    SizeY,
    #[error("size.z")]
    SizeZ,
    #[error("thickness")]
    Thickness,
    #[error("distance")]
    Distance,
    #[error("profile")]
    Profile,
    #[error("count")]
    Count,
    #[error("relative")]
    Relative,
    #[error("constant")]
    Constant,
    #[error("pivot")]
    Pivot,
    #[error("normal")]
    Normal,
    #[error("offset")]
    Offset,
    #[error("angle")]
    Angle,
    #[error("merge_distance")]
    MergeDistance,
}

/// What is wrong with a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ParamProblem {
    /// It must be a finite number greater than zero.
    #[error("must be a finite number > 0")]
    NotPositive,
    /// It must be a finite number.
    #[error("must be finite")]
    NotFinite,
    /// It must not be zero.
    #[error("must not be zero")]
    Zero,
    /// It must be finite and not negative.
    #[error("must be finite and not negative")]
    Negative,
    /// A direction must be finite and not (nearly) zero.
    #[error("must be finite and not (nearly) zero")]
    NoDirection,
    /// A count or an angle outside `min..=max`.
    #[error("must be between {min} and {max}")]
    OutOfRange {
        /// Smallest accepted value.
        min: i64,
        /// Largest accepted value.
        max: i64,
    },
    /// The minor radius of a torus is not smaller than the major radius.
    #[error("must be smaller than major_radius")]
    NotSmallerThanMajor,
    /// The amount would make a face collapse.
    #[error("too large: a face would collapse")]
    CollapsesFace,
    /// The amount would make a face collapse or flip.
    #[error("too large: a face would collapse or flip")]
    CollapsesOrFlipsFace,
    /// The width of a vertex bevel is longer than one of the edges.
    #[error("too large: it exceeds the length of an edge")]
    ExceedsEdge,
    /// The offset of an array is so large that positions overflow.
    #[error("the offset is too large")]
    OffsetTooLarge,
}

/// Why the selection given to an operator cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SelectionProblem {
    /// No face is selected.
    #[error("no face selected")]
    NoFace,
    /// A selected face does not exist.
    #[error("face does not exist")]
    FaceMissing,
    /// The same face is selected twice.
    #[error("face selected twice")]
    FaceTwice,
    /// No edge is selected.
    #[error("no edge selected")]
    NoEdge,
    /// A selected edge does not exist.
    #[error("edge does not exist")]
    EdgeMissing,
    /// A selected edge lies on the border of the mesh, where it cannot be bevelled.
    #[error("boundary edges cannot be bevelled")]
    BoundaryEdge,
    /// No vertex is selected.
    #[error("no vertex selected")]
    NoVertex,
    /// A selected vertex does not exist.
    #[error("vertex does not exist")]
    VertexMissing,
    /// The selection has no defined normal (opposite faces cancel out).
    #[error("selection has no defined normal")]
    NoNormal,
}

/// A valid configuration an operator does not handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum UnsupportedCase {
    /// A bevel reaches a boundary edge at a grazing angle.
    #[error("bevel meets a boundary edge at a grazing angle")]
    BevelGrazesBoundary,
    /// A bevel reaches a boundary vertex that no bevelled edge touches.
    #[error("no bevelled edge reaches this boundary vertex")]
    BevelMissesBoundaryVertex,
    /// A bevelled edge alone needs a vertex of valence 3 or more.
    #[error("a lone bevelled edge needs a vertex of valence 3 or more")]
    BevelLoneEdgeValence,
    /// A bevel reaches an edge at a grazing angle.
    #[error("bevel meets an edge at a grazing angle")]
    BevelGrazesEdge,
    /// The array would leave no face.
    #[error("the array would leave no face")]
    ArrayEmpty,
    /// The mirror would leave no face.
    #[error("the mirror would leave no face")]
    MirrorEmpty,
    /// A selected face has no area.
    #[error("degenerate face")]
    DegenerateFace,
    /// The edges of the selection fold back on themselves.
    #[error("edges fold back on themselves")]
    EdgesFoldBack,
}
