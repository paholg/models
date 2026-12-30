//! What a project asks of the slicer.
//!
//! [`OrcaSettings`] are what the model needs to come out right, whatever
//! prints it: `generate` applies them. A [`Tuning`] is what one setup wants
//! on top, which is only passed on, for a front-end to show.

use bon::Builder;
use serde::{Deserialize, Serialize};

/// Settings the model needs. Each is unset unless a project sets it, with a
/// comment saying why; fields are added as projects need them.
#[derive(Builder, Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OrcaSettings {
    pub layer_height: Option<f64>,
    pub initial_layer_print_height: Option<f64>,
    pub bottom_surface_pattern: Option<SurfacePattern>,
    pub top_surface_pattern: Option<SurfacePattern>,
    pub wall_generator: Option<WallGenerator>,
    /// Which of a layer's walls are drawn first.
    pub wall_sequence: Option<WallSequence>,
    /// The angle of the first layer's lines on the bed, in degrees
    /// counter-clockwise from +x.
    pub solid_infill_direction: Option<f64>,
    /// The same, of the bottom layer alone.
    pub bottom_layer_direction: Option<f64>,
    /// And of the top one.
    pub top_layer_direction: Option<f64>,
    /// Whether those lines turn with a part, when it's turned on the bed.
    pub align_infill_direction_to_model: Option<bool>,
    /// Whether to travel across infill without retracting.
    pub reduce_infill_retraction: Option<bool>,
    /// How wide the outside wall's line is, in mm.
    pub outer_wall_line_width: Option<f64>,
    /// How far the first layer is taken in, in mm.
    pub elefant_foot_compensation: Option<f64>,
    /// Whether a bridge is a thread as thick as the nozzle is wide, not a
    /// layer high: over air, and inside the part.
    pub thick_bridges: Option<bool>,
    pub thick_internal_bridges: Option<bool>,
    /// Heights to pause at, to put something in.
    #[builder(default)]
    pub pauses: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurfacePattern {
    Concentric,
    Monotonic,
    MonotonicLine,
    OctagramSpiral,
    ArchimedeanChords,
    HilbertCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallSequence {
    InnerOuter,
    OuterInner,
    InnerOuterInner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallGenerator {
    Classic,
    Arachne,
}

/// A setting one setup wants, which nothing here applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tuning {
    /// As its slicer calls it.
    pub name: String,
    pub value: String,
    pub why: String,
}
