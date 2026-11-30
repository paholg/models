//! Looking a drawn object over for what's easy to miss: edges left sharp,
//! and the slivers that cuts leave where they meet.
//!
//! What's looked for, in an object's pieces together, as they sit:
//!
//! * A convex edge whose faces turn by `SHARP` degrees or more, and so has no
//!   chamfer or fillet. A chamfer's own edges turn by 45, and pass, as does
//!   the miter where two chamfers meet at a square corner, which turns by
//!   60.
//! * A face smaller than `SLIVER_AREA`, or an edge shorter than
//!   `SLIVER_EDGE`: what's left between two cuts that nearly coincide.
//!
//! Pieces are taken together because an inlay's pocket is sharp on purpose,
//! and isn't an edge of the object once the inlay is in it.
//!
//! What an object leaves sharp on purpose, it lists as its `skip_audit`:
//! each a [`Skip`], which says of a finding whether to pass over it.

use std::fmt;

use glam::DVec3;

use crate::{Draw, Failed, Piece, Solid};

/// A convex edge is sharp from this many degrees between its faces' normals.
const SHARP: f64 = 65.0;
/// Shorter than this, a sharp edge is a corner of something else that's
/// found.
const SHARP_LENGTH: f64 = 0.3;
/// In mm², and mm.
const SLIVER_AREA: f64 = 0.01;
const SLIVER_EDGE: f64 = 0.05;
/// Findings this near each other are one spot.
const SPOT: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sharp,
    Sliver,
}

/// One thing found.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub kind: Kind,
    pub at: DVec3,
    /// What it is: a sharp edge's length, or which a sliver is.
    pub said: String,
    /// How high it reaches, from and to.
    pub low: f64,
    pub high: f64,
}

/// Findings near each other: where, and what.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    /// The object it's on.
    pub object: String,
    pub at: DVec3,
    pub findings: Vec<Finding>,
}

impl fmt::Display for Spot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sharp: Vec<&str> = self
            .findings
            .iter()
            .filter(|found| found.kind == Kind::Sharp)
            .map(|found| found.said.as_str())
            .collect();
        let slivers = self.findings.len() - sharp.len();
        let mut said = Vec::new();
        if !sharp.is_empty() {
            let shown = sharp[..sharp.len().min(4)].join(", ");
            let more = if sharp.len() > 4 { ", ..." } else { "" };
            said.push(format!("{} sharp: {shown}{more}", sharp.len()));
        }
        if slivers > 0 {
            said.push(format!("{slivers} slivers"));
        }
        let DVec3 { x, y, z } = self.at;
        write!(f, "({x:.1}, {y:.1}, {z:.1}): {}", said.join("; "))
    }
}

/// Whether to pass over a finding, given the corners of the box round the
/// object, as it sits.
pub type Skips = dyn Fn(&Finding, &[DVec3; 2]) -> bool;

/// What an object leaves as it is on purpose.
pub struct Skip {
    /// Why it's meant.
    pub why: String,
    pub skips: Box<Skips>,
}

impl Skip {
    pub fn new(why: &str, skips: impl Fn(&Finding, &[DVec3; 2]) -> bool + 'static) -> Self {
        Self {
            why: why.into(),
            skips: Box::new(skips),
        }
    }

    /// What lies in the object's top: the rim of a hole through it, say.
    pub fn on_top(why: &str) -> Self {
        Self::new(why, |found, bounds| found.low > bounds[1].z - 1e-3)
    }

    /// What lies in the object's bottom.
    pub fn on_bottom(why: &str) -> Self {
        Self::new(why, |found, bounds| found.high < bounds[0].z + 1e-3)
    }

    /// Any sharp edge, leaving slivers: for what's all joints, whose edges
    /// are to meet square.
    pub fn any_sharp(why: &str) -> Self {
        Self::new(why, |found, _| found.kind == Kind::Sharp)
    }

    /// Anything at all: the object isn't audited.
    pub fn anywhere(why: &str) -> Self {
        Self::new(why, |_, _| true)
    }
}

/// What an audit made of an object.
pub(crate) struct Audited {
    pub spots: Vec<Spot>,
    /// How many findings its skips passed over.
    pub skipped: usize,
    /// Why its pieces were looked over one by one, if they were, as they
    /// wouldn't go together: the faces between them are then edges too.
    pub apart: Option<String>,
}

fn found(solid: &Solid, all: &mut Vec<Finding>) -> Result<(), Failed> {
    for face in solid.faces()? {
        if face.area < SLIVER_AREA {
            all.push(Finding {
                kind: Kind::Sliver,
                at: face.at,
                said: "face".into(),
                low: face.bounds[0].z,
                high: face.bounds[1].z,
            });
        }
    }
    for edge in solid.edges()? {
        let heights = [edge.ends[0].z, edge.ends[1].z, edge.middle.z];
        let low = heights.into_iter().fold(f64::MAX, f64::min);
        let high = heights.into_iter().fold(f64::MIN, f64::max);
        let mut find = |kind, said: String| {
            all.push(Finding {
                kind,
                at: edge.middle,
                said,
                low,
                high,
            });
        };
        if edge.length < SLIVER_EDGE {
            find(Kind::Sliver, "edge".into());
        }
        if edge.convex == Some(true) && edge.turn >= SHARP && edge.length >= SHARP_LENGTH {
            find(Kind::Sharp, format!("{:.1} mm", edge.length));
        }
    }
    Ok(())
}

/// What's wrong with an object, whose pieces these are.
pub(crate) fn audit(
    draw: &Draw,
    object: &str,
    pieces: &[Piece],
    skip: &[Skip],
) -> Result<Audited, Failed> {
    let sitting: Vec<Solid> = pieces
        .iter()
        .map(|piece| piece.solid.placed(&piece.at))
        .collect::<Result<_, _>>()?;
    // As one, where they touch; or each alone, where they don't make one.
    let (solids, apart) = match draw.fuse(&sitting) {
        Ok(whole) => (vec![whole], None),
        Err(failed) => (sitting, (pieces.len() > 1).then_some(failed.why)),
    };
    let mut all = Vec::new();
    let (mut low, mut high) = (DVec3::MAX, DVec3::MIN);
    for solid in &solids {
        found(solid, &mut all)?;
        let [a, b] = solid.measure()?.bounds;
        (low, high) = (low.min(a), high.max(b));
    }
    let count = all.len();
    let bounds = [low, high];
    all.retain(|found| !skip.iter().any(|skip| (skip.skips)(found, &bounds)));
    let mut spots: Vec<Spot> = Vec::new();
    for found in all {
        match spots.iter_mut().find(|s| s.at.distance(found.at) < SPOT) {
            Some(spot) => spot.findings.push(found),
            None => spots.push(Spot {
                object: object.to_string(),
                at: found.at,
                findings: vec![found],
            }),
        }
    }
    Ok(Audited {
        skipped: count - spots.iter().map(|s| s.findings.len()).sum::<usize>(),
        spots,
        apart,
    })
}
