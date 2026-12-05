//! The printer a design is for, as far as a model depends on one.

use glam::DVec3;

/// What a front-end knows of its printer.
#[derive(Debug, Clone, PartialEq)]
pub struct Printer {
    /// How many filaments it prints at once.
    pub toolheads: u8,
    /// What it can print: x, y and z.
    pub bed: DVec3,
    /// Its nozzles' diameter.
    pub nozzle: f64,
    /// How many extruder variants its slicer keeps a setting for: a tool
    /// head for each kind of nozzle it takes.
    pub variants: u8,
}

#[cfg(test)]
impl Printer {
    /// A U1, for a test to design for.
    pub(crate) fn u1() -> Self {
        Self {
            toolheads: 4,
            bed: DVec3::splat(270.0),
            nozzle: 0.4,
            variants: 8,
        }
    }
}
