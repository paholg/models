//! Looking a drawn object over for what's easy to miss: edges left sharp,
//! and the slivers that cuts leave where they meet.
//!
//! What's looked for, in each of an object's pieces, as they sit:
//!
//! * A convex edge whose faces turn by `SHARP` degrees or more, and so has no
//!   chamfer or fillet. A chamfer's own edges turn by 45, and pass, as does
//!   the miter where two chamfers meet at a square corner, which turns by
//!   60.
//! * A face smaller than `SLIVER_AREA`, or an edge shorter than
//!   `SLIVER_EDGE`: what's left between two cuts that nearly coincide.
//!
//! An inlay's pocket is sharp on purpose, and isn't an edge of the object
//! once the inlay is in it. So a sharp edge that another piece touches
//! counts only if it's still one with that piece there: if, in a small ring
//! round it, enough is outside every piece. The pieces aren't fused to find
//! that out, which takes a kernel a minute for an inlay of many sides.
//! Slivers are each piece's own.
//!
//! And a piece that's several solids apart, unless it says it's meant to
//! be: part of it left hanging by a cut under it, say. That's looked for
//! whatever an object passes over.
//!
//! What an object leaves sharp on purpose, it lists as its `skip_audit`:
//! each a [`Skip`], which says of a finding whether to pass over it.

use std::fmt;

use glam::DVec3;

use std::f64::consts::TAU;

use crate::{Failed, Mesh, Piece, Side, Solid};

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
/// The ring round an edge that another piece touches: how far from it, and
/// how many points of it are asked about. Smaller than any chamfer.
const RING: f64 = 0.05;
const RING_POINTS: usize = 36;
/// Every this many of them are asked about first.
const COARSE: usize = 3;
/// Nearer a piece's surface than this, a point is on it: a face is found
/// among its corners, which is that far off it, if it's a short one of a
/// curve.
const ON: f64 = 1e-3;
/// Findings nearer each other than this are of one edge.
const SAME: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Sharp,
    Sliver,
    /// A piece in several solids, apart, that isn't meant to be.
    Apart,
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
        let of = |kind: Kind| self.findings.iter().filter(move |found| found.kind == kind);
        let sharp: Vec<&str> = of(Kind::Sharp).map(|found| found.said.as_str()).collect();
        let mut said = Vec::new();
        if !sharp.is_empty() {
            let shown = sharp[..sharp.len().min(4)].join(", ");
            let more = if sharp.len() > 4 { ", ..." } else { "" };
            said.push(format!("{} sharp: {shown}{more}", sharp.len()));
        }
        let slivers = of(Kind::Sliver).count();
        if slivers > 0 {
            said.push(format!("{slivers} slivers"));
        }
        said.extend(of(Kind::Apart).map(|found| found.said.clone()));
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
    /// Whether it passes over every sharp edge there is: none is looked
    /// for, then.
    pub every_sharp: bool,
    /// And whether everything: the object isn't looked at.
    pub everything: bool,
}

impl Skip {
    pub fn new(why: &str, skips: impl Fn(&Finding, &[DVec3; 2]) -> bool + 'static) -> Self {
        Self {
            why: why.into(),
            skips: Box::new(skips),
            every_sharp: false,
            everything: false,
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
        Self {
            every_sharp: true,
            ..Self::new(why, |found, _| found.kind == Kind::Sharp)
        }
    }

    /// Anything at all: the object isn't audited.
    pub fn anywhere(why: &str) -> Self {
        Self {
            every_sharp: true,
            everything: true,
            ..Self::new(why, |_, _| true)
        }
    }
}

/// A piece that's several solids apart, found at the smallest of them: by
/// its mesh, whose triangles are of one solid if they share corners. Not
/// its hollows, a magnet's sealed pocket say.
fn apart(name: &str, mesh: &Mesh) -> Option<Finding> {
    let mut of: Vec<usize> = (0..mesh.points.len()).collect();
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    for corners in &mesh.triangles {
        let [a, b, c] = corners.map(|i| root(&mut of, i as usize));
        (of[b], of[c]) = (a, a);
    }
    let mut lumps: Vec<(usize, Vec<DVec3>)> = Vec::new();
    for (i, &point) in mesh.points.iter().enumerate() {
        let lump = root(&mut of, i);
        match lumps.iter_mut().find(|(of, _)| *of == lump) {
            Some((_, points)) => points.push(point),
            None => lumps.push((lump, vec![point])),
        }
    }
    // A hollow sealed in a solid is none of its own: its triangles face
    // in, so what they enclose comes to less than nothing.
    let mut holds = vec![0.0; mesh.points.len()];
    for corners in &mesh.triangles {
        let [a, b, c] = corners.map(|i| mesh.points[i as usize]);
        holds[root(&mut of, corners[0] as usize)] += a.dot(b.cross(c));
    }
    lumps.retain(|&(lump, _)| holds[lump] > 0.0);
    if lumps.len() < 2 {
        return None;
    }
    let size = |points: &[DVec3]| {
        let low = points.iter().copied().fold(DVec3::MAX, DVec3::min);
        let high = points.iter().copied().fold(DVec3::MIN, DVec3::max);
        (low, high, (high - low).length())
    };
    let (_, least) = lumps
        .iter()
        .min_by(|a, b| size(&a.1).2.total_cmp(&size(&b.1).2))?;
    let (low, high, _) = size(least);
    Some(Finding {
        kind: Kind::Apart,
        at: (low + high) / 2.0,
        said: format!("{name} is {} solids apart", lumps.len()),
        low: low.z,
        high: high.z,
    })
}

/// How near a piece its mesh keeps, to tell its solids apart by.
const LUMPS_WITHIN: f64 = 0.1;

/// What an audit made of an object.
#[derive(Default)]
pub(crate) struct Audited {
    pub spots: Vec<Spot>,
    /// How many findings its skips passed over.
    pub skipped: usize,
}

/// A piece as it sits, and the box round it.
struct Sitting {
    solid: Solid,
    bounds: [DVec3; 2],
}

/// What an object passes over, and the box round it as it sits.
struct Passing<'a> {
    skip: &'a [Skip],
    bounds: [DVec3; 2],
    /// Whether sharp edges are looked for at all.
    sharp: bool,
    passed: usize,
}

/// Something found on a piece, which another piece may hide.
struct Found {
    piece: usize,
    finding: Finding,
    /// Which way a sharp edge runs.
    along: DVec3,
    /// The other pieces that touch it.
    touched: Vec<usize>,
}

/// A piece's findings, added to `all`: but for what the object passes over,
/// which is only counted.
fn found(
    own: usize,
    solid: &Solid,
    passing: &mut Passing,
    all: &mut Vec<Found>,
) -> Result<(), Failed> {
    let mut find = |finding: Finding, along: DVec3| {
        // Two pieces' edges where they meet are one edge of the object.
        let again =
            |f: &Found| f.finding.kind == finding.kind && f.finding.at.distance(finding.at) < SAME;
        if all.iter().any(again) {
            return;
        }
        let passes = |skip: &Skip| (skip.skips)(&finding, &passing.bounds);
        if passing.skip.iter().any(passes) {
            passing.passed += 1;
            return;
        }
        all.push(Found {
            piece: own,
            finding,
            along,
            touched: Vec::new(),
        });
    };
    for face in solid.faces()? {
        if face.area < SLIVER_AREA {
            let found = Finding {
                kind: Kind::Sliver,
                at: face.at,
                said: "face".into(),
                low: face.bounds[0].z,
                high: face.bounds[1].z,
            };
            find(found, DVec3::ZERO);
        }
    }
    for edge in solid.edges()? {
        let heights = [edge.ends[0].z, edge.ends[1].z, edge.middle.z];
        let finding = |kind, said: String| Finding {
            kind,
            at: edge.middle,
            said,
            low: heights.into_iter().fold(f64::MAX, f64::min),
            high: heights.into_iter().fold(f64::MIN, f64::max),
        };
        if edge.length < SLIVER_EDGE {
            find(finding(Kind::Sliver, "edge".into()), edge.along);
        }
        let ridge = edge.convex == Some(true) && edge.turn >= SHARP;
        if passing.sharp && ridge && edge.length >= SHARP_LENGTH {
            let said = format!("{:.1} mm", edge.length);
            find(finding(Kind::Sharp, said), edge.along);
        }
    }
    Ok(())
}

/// What of `all` shows on the object: not a sliver another piece touches,
/// which is in a joint, a short side of an inlay's curve say; nor a sharp
/// edge one touches, unless enough of a ring round it is outside every
/// piece. Each piece is asked about all its points at once.
fn showing(all: Vec<Found>, pieces: &[Sitting]) -> Result<Vec<Finding>, Failed> {
    let mut all = all;
    let reach = DVec3::splat(2.0 * RING);
    for (i, piece) in pieces.iter().enumerate() {
        let [low, high] = piece.bounds;
        let near: Vec<usize> = (0..all.len())
            .filter(|&k| {
                let at = all[k].finding.at;
                all[k].piece != i && at.cmpge(low - reach).all() && at.cmple(high + reach).all()
            })
            .collect();
        let points: Vec<DVec3> = near.iter().map(|&k| all[k].finding.at).collect();
        for (&k, side) in near.iter().zip(piece.solid.sides(&points, ON)?) {
            if side != Side::Outside {
                all[k].touched.push(i);
            }
        }
    }
    // Round each sharp edge that's touched, a ring: which of its points
    // are outside every piece that's there.
    let ringed: Vec<usize> = (0..all.len())
        .filter(|&k| all[k].finding.kind == Kind::Sharp && !all[k].touched.is_empty())
        .collect();
    let ring = |found: &Found| -> Vec<DVec3> {
        let across = found.along.any_orthonormal_vector();
        let (u, v) = (across, found.along.cross(across));
        (0..RING_POINTS)
            .map(|n| {
                let (sin, cos) = (TAU * n as f64 / RING_POINTS as f64).sin_cos();
                found.finding.at + RING * (cos * u + sin * v)
            })
            .collect()
    };
    // A ridge of `SHARP` degrees leaves that much more than half the ring
    // open; a point either way is within the ring's own grain.
    let sharp = (180.0 + SHARP) / 360.0 * RING_POINTS as f64 - 1.0;
    let mut open: Vec<Vec<bool>> = vec![vec![true; RING_POINTS]; ringed.len()];
    let mut settled: Vec<Option<bool>> = vec![None; ringed.len()];
    // Every `COARSE`th point first, which settles most: an edge another
    // piece is flush with has half its ring open, and one that stands,
    // three quarters. Then the rest, for those between.
    for coarse in [true, false] {
        let asked: Vec<usize> = (0..RING_POINTS)
            .filter(|n| (n % COARSE == 0) == coarse)
            .collect();
        for (i, piece) in pieces.iter().enumerate() {
            let there: Vec<usize> = (0..ringed.len())
                .filter(|&r| {
                    let found = &all[ringed[r]];
                    settled[r].is_none() && (found.piece == i || found.touched.contains(&i))
                })
                .collect();
            let mut points = Vec::new();
            for &r in &there {
                let ring = ring(&all[ringed[r]]);
                points.extend(asked.iter().map(|&n| ring[n]));
            }
            let sides = piece.solid.sides(&points, ON)?;
            for (at, side) in sides.into_iter().enumerate() {
                let (r, n) = (there[at / asked.len()], asked[at % asked.len()]);
                open[r][n] &= side == Side::Outside;
            }
        }
        for r in 0..ringed.len() {
            if settled[r].is_some() {
                continue;
            }
            let count = |every: usize| {
                let of = (0..RING_POINTS).filter(|n| n % every == 0);
                of.filter(|&n| open[r][n]).count() as f64
            };
            settled[r] = if coarse {
                // Each stands for `COARSE` points, give or take one of its
                // own either way.
                let grain = COARSE as f64;
                let (least, most) = ((count(COARSE) - 1.0) * grain, (count(COARSE) + 1.0) * grain);
                if most < sharp {
                    Some(false)
                } else if least >= sharp {
                    Some(true)
                } else {
                    None
                }
            } else {
                Some(count(1) >= sharp)
            };
        }
    }
    let mut hidden = vec![false; all.len()];
    for (r, &k) in ringed.iter().enumerate() {
        hidden[k] = settled[r] == Some(false);
    }
    Ok(all
        .into_iter()
        .zip(hidden)
        .filter(|(found, hidden)| match found.finding.kind {
            Kind::Sharp => !hidden,
            Kind::Sliver | Kind::Apart => found.touched.is_empty(),
        })
        .map(|(found, _)| found.finding)
        .collect())
}

/// What's wrong with an object, whose pieces these are.
pub(crate) fn audit(object: &str, pieces: &[Piece], skip: &[Skip]) -> Result<Audited, Failed> {
    let spot = |found: Finding| Spot {
        object: object.to_string(),
        at: found.at,
        findings: vec![found],
    };
    let mut spots: Vec<Spot> = Vec::new();
    for piece in pieces.iter().filter(|piece| !piece.several) {
        let sits = piece.solid.placed(&piece.at)?;
        spots.extend(apart(&piece.name, &sits.mesh(LUMPS_WITHIN)?).map(spot));
    }
    if skip.iter().any(|skip| skip.everything) {
        return Ok(Audited { spots, skipped: 0 });
    }
    let sitting: Vec<Sitting> = pieces
        .iter()
        .map(|piece| {
            let solid = piece.solid.placed(&piece.at)?;
            let bounds = solid.bounds()?;
            Ok(Sitting { solid, bounds })
        })
        .collect::<Result<_, Failed>>()?;
    let low = sitting.iter().map(|s| s.bounds[0]);
    let high = sitting.iter().map(|s| s.bounds[1]);
    let mut passing = Passing {
        skip,
        bounds: [
            low.fold(DVec3::MAX, DVec3::min),
            high.fold(DVec3::MIN, DVec3::max),
        ],
        // No sharp edge is looked for where every one would be passed
        // over.
        sharp: !skip.iter().any(|skip| skip.every_sharp),
        passed: 0,
    };
    let mut all = Vec::new();
    for (own, piece) in sitting.iter().enumerate() {
        found(own, &piece.solid, &mut passing, &mut all)?;
    }
    for found in showing(all, &sitting)? {
        match spots.iter_mut().find(|s| s.at.distance(found.at) < SPOT) {
            Some(spot) => spot.findings.push(found),
            None => spots.push(spot(found)),
        }
    }
    Ok(Audited {
        skipped: passing.passed,
        spots,
    })
}
