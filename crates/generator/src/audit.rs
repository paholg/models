//! Looking an object over for what shouldn't be printed as it is.

use glam::DVec3;

/// Something found: an edge left sharp, or a sliver where cuts meet.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    /// The object it's on.
    pub object: String,
    pub at: DVec3,
    pub what: String,
}

/// What an object leaves as it is on purpose.
pub struct Skip {
    /// Shown where a spot is skipped: why it's meant.
    pub why: String,
    pub skips: Box<dyn Fn(&Spot) -> bool>,
}
