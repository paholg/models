//! Booleans and offsets of profiles, each checked.
//!
//! cavalier_contours, which does them, is at times grossly wrong where two
//! outlines come within about 1e-5 of each other: a whole loop gone, or one
//! that shouldn't be there. It doesn't say so, and neither would the solid
//! extruded of it. So nothing is taken from it on one telling:
//!
//! * a boolean is done at two of its tolerances, and at a third where those
//!   differ: two that agree in area are right, as what trips one tolerance
//!   doesn't trip the next;
//! * an offset is done two ways, loop by loop and all at once, and each is
//!   held to what an offset is: every point of its outline is as far from
//!   the outline it's of as it was offset by, and on the right side of it.
//!   A loop that is nowhere so is dropped, and one that is so only in
//!   places fails.
//!   That can't tell that a loop is missing, so the two must agree in area
//!   too, or one have every loop the other has; and where neither way
//!   holds up, both are done again at a second tolerance.
//!
//! Where no two agree, the operation fails, rather than draw what's wrong.

use std::f64::consts::{PI, TAU};

use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{
    PlineSource, PlineVertex, seg_arc_radius_and_center, seg_midpoint,
};
use glam::DVec2;
use kurbo::{CubicBez, Point, QuadBez};

use super::fit::fit_cubic;
use super::region::{Island, Pl, R, Region, bbox, ccw, pline, tidy};
use super::{Outline, Profile, Segment};
use crate::Failed;

/// How near its Béziers a profile's arcs are, once an operation has made
/// arcs of them.
const FIT: f64 = 1e-3;

/// cavalier's `pos_equal_eps`, for booleans: the two first tried, and the
/// one that settles it between them. 1e-5 is its default.
const BOOLEANS: [f64; 3] = [1e-6, 1e-7, 1e-5];

/// And for offsets.
const OFFSETS: [f64; 2] = [1e-5, 1e-6];

/// Areas agree within this times the length of the outlines they're of:
/// cavalier takes points 1e-5 apart for one, so an area is out by as much
/// along its outline.
const SLACK: f64 = 2e-5;

/// How far from where it should be an offset's outline may be.
const NEAR: f64 = 1e-4;

#[derive(Debug, Clone, Copy)]
pub(super) enum Op {
    Union,
    Difference,
    Intersection,
}

impl Op {
    fn name(self) -> &'static str {
        match self {
            Op::Union => "union",
            Op::Difference => "difference",
            Op::Intersection => "intersection",
        }
    }
}

fn point(p: DVec2) -> Point {
    Point::new(p.x, p.y)
}

/// An outline as a polyline of lines and arcs, counter-clockwise, its
/// Béziers fitted.
fn polyline(outline: &Outline) -> R<Pl> {
    let mut vertices: Vec<PlineVertex<f64>> = Vec::new();
    let mut at = outline.start;
    for segment in &outline.segments {
        let to = match *segment {
            Segment::Line { to } => {
                vertices.push(PlineVertex::new(at.x, at.y, 0.0));
                to
            }
            Segment::Arc {
                to,
                center,
                clockwise,
            } => {
                let (from, until) = (at - center, to - center);
                if (from.length() - until.length()).abs() > 1e-6 || from.length() < 1e-9 {
                    return Err(format!(
                        "an arc from {at} to {to} whose center, {center}, is nearer one than the other"
                    ));
                }
                // Counter-clockwise, in (0, a turn]: an arc back to where it
                // began is a circle.
                let mut sweep = from.perp_dot(until).atan2(from.dot(until));
                if (to - at).length() < 1e-9 {
                    sweep = TAU;
                } else if sweep <= 0.0 {
                    sweep += TAU;
                }
                if clockwise {
                    sweep = if sweep == TAU { -TAU } else { sweep - TAU };
                }
                // In two where it's over half a turn: a bulge is the tangent
                // of a quarter of the sweep.
                let parts = if sweep.abs() > PI + 1e-9 { 2 } else { 1 };
                let bulge = (sweep / parts as f64 / 4.0).tan();
                vertices.push(PlineVertex::new(at.x, at.y, bulge));
                if parts == 2 {
                    let mid = center + DVec2::from_angle(sweep / 2.0).rotate(from);
                    vertices.push(PlineVertex::new(mid.x, mid.y, bulge));
                }
                to
            }
            Segment::Quadratic { control, to } => {
                let curve = QuadBez::new(point(at), point(control), point(to)).raise();
                fit_cubic(&curve, FIT, &mut vertices);
                to
            }
            Segment::Cubic { control, to } => {
                let curve =
                    CubicBez::new(point(at), point(control[0]), point(control[1]), point(to));
                fit_cubic(&curve, FIT, &mut vertices);
                to
            }
        };
        at = to;
    }
    if (at - outline.start).length() > 1e-9 {
        return Err(format!(
            "an outline that starts at {} and ends at {at}",
            outline.start
        ));
    }
    let p = ccw(tidy(pline(&vertices)));
    if p.vertex_count() < 2 || p.area() <= 0.0 {
        return Err(format!("an outline of no area, at {}", outline.start));
    }
    Ok(p)
}

pub(super) fn region(profile: &Profile) -> R<Region> {
    let mut islands = Vec::with_capacity(profile.regions.len());
    for region in &profile.regions {
        islands.push(Island {
            outer: polyline(&region.outline)?,
            holes: region.holes.iter().map(polyline).collect::<R<_>>()?,
        });
    }
    Ok(Region { islands })
}

fn outline(p: &Pl) -> Outline {
    let at = |v: Vector2<f64>| DVec2::new(v.x, v.y);
    Outline {
        start: at(p.at(0).pos()),
        segments: p
            .iter_segments()
            .map(|(a, b)| {
                if a.bulge_is_zero() {
                    Segment::Line { to: at(b.pos()) }
                } else {
                    let (_, center) = seg_arc_radius_and_center(a, b);
                    Segment::Arc {
                        to: at(b.pos()),
                        center: at(center),
                        clockwise: a.bulge < 0.0,
                    }
                }
            })
            .collect(),
    }
}

pub(super) fn profile(region: &Region) -> Profile {
    Profile {
        regions: region
            .islands
            .iter()
            .map(|island| super::Region {
                outline: outline(&island.outer),
                holes: island.holes.iter().map(outline).collect(),
            })
            .collect(),
    }
}

/// The first of these that another agrees with in area. They're made one at
/// a time, so only as many as it takes.
fn settle(tries: impl Iterator<Item = R<Region>>, slack: f64) -> R<Region> {
    let mut seen: Vec<Region> = Vec::new();
    let mut failed = Vec::new();
    for tried in tries {
        match tried {
            Ok(new) => {
                let area = new.area();
                if let Some(same) = seen.iter().find(|old| (old.area() - area).abs() <= slack) {
                    return Ok(same.clone());
                }
                seen.push(new);
            }
            Err(why) => failed.push(why),
        }
    }
    let areas: Vec<String> = seen.iter().map(|r| format!("{:.6}", r.area())).collect();
    Err(format!(
        "cavalier_contours gave no two answers alike: areas of {}{}{}",
        if areas.is_empty() {
            "none".to_string()
        } else {
            areas.join(", ")
        },
        if failed.is_empty() { "" } else { "; " },
        failed.join("; "),
    ))
}

pub(super) fn apply(a: &Region, b: &Region, op: Op, eps: f64) -> R<Region> {
    match op {
        Op::Union => a.union(b, eps),
        Op::Difference => a.difference(b, eps),
        Op::Intersection => a.intersection(b, eps),
    }
}

pub(super) fn boolean(a: &Region, b: &Region, op: Op) -> R<Region> {
    let slack = SLACK * (a.perimeter() + b.perimeter());
    settle(BOOLEANS.iter().map(|&eps| apply(a, b, op, eps)), slack)
}

/// An island's loops with the boxes around them, to tell what's far from a
/// point without measuring.
struct Boxed<'a> {
    outer: (&'a Pl, [f64; 4]),
    holes: Vec<(&'a Pl, [f64; 4])>,
}

fn within(b: &[f64; 4], at: Vector2<f64>, reach: f64) -> bool {
    at.x >= b[0] - reach && at.x <= b[2] + reach && at.y >= b[1] - reach && at.y <= b[3] + reach
}

/// What of `out` could be `source` offset by `d`. Each vertex of an offset's
/// outline, and the middle of each of its segments, is `d` from the source's
/// outline, and outside it if it grew, inside if it shrank. A loop that is
/// nowhere so is one cavalier made up, where what's left came to no width,
/// and is dropped; one that is so only in places fails.
pub(super) fn sound(source: &Region, out: Region, d: f64) -> R<Region> {
    let boxed: Vec<Boxed> = source
        .islands
        .iter()
        .filter_map(|island| {
            Some(Boxed {
                outer: (&island.outer, bbox(&island.outer)?),
                holes: island
                    .holes
                    .iter()
                    .filter_map(|h| Some((h, bbox(h)?)))
                    .collect(),
            })
        })
        .collect();
    let reach = d.abs() + NEAR;
    // Whether a point is where an offset's outline may be.
    let holds = |at: Vector2<f64>| {
        let mut nearest = f64::MAX;
        let mut inside = false;
        for island in &boxed {
            if !within(&island.outer.1, at, reach) {
                continue;
            }
            for (pl, bounds) in std::iter::once(&island.outer).chain(&island.holes) {
                if within(bounds, at, reach)
                    && let Some(closest) = pl.closest_point(at, 1e-12)
                {
                    nearest = nearest.min(closest.distance);
                }
            }
            inside |= within(&island.outer.1, at, 0.0)
                && island.outer.0.winding_number(at) != 0
                && island
                    .holes
                    .iter()
                    .all(|(h, bounds)| !within(bounds, at, 0.0) || h.winding_number(at) == 0);
        }
        (nearest - d.abs()).abs() <= NEAR && inside == (d < 0.0)
    };
    // Whether a loop is to be kept.
    let keep = |p: &Pl| -> R<bool> {
        let (mut good, mut bad) = (0, None);
        for (a, b) in p.iter_segments() {
            for at in [a.pos(), seg_midpoint(a, b)] {
                if holds(at) {
                    good += 1;
                } else {
                    bad = Some(at);
                }
            }
        }
        match bad {
            None => Ok(true),
            Some(_) if good == 0 => Ok(false),
            Some(at) => Err(format!(
                "an outline through ({:.5}, {:.5}), which isn't {} from what it's offset from",
                at.x,
                at.y,
                d.abs()
            )),
        }
    };
    let mut islands = Vec::with_capacity(out.islands.len());
    for mut island in out.islands {
        if !keep(&island.outer)? {
            continue;
        }
        let mut holes = Vec::with_capacity(island.holes.len());
        for hole in island.holes {
            if keep(&hole)? {
                holes.push(hole);
            }
        }
        island.holes = holes;
        islands.push(island);
    }
    Ok(Region { islands })
}

/// The vertices of a region's outlines, and the middle of each segment.
fn samples(region: &Region) -> impl Iterator<Item = Vector2<f64>> {
    region
        .loops()
        .flat_map(|p| p.iter_segments())
        .flat_map(|(a, b)| [a.pos(), seg_midpoint(a, b)])
}

/// Whether `all`'s outlines go everywhere `part`'s do. Of two offsets that
/// are both sound, the one that doesn't is missing a loop: a sound outline
/// is the offset's, wherever it is.
fn covers(all: &Region, part: &Region) -> bool {
    samples(part).all(|at| {
        all.loops()
            .filter_map(|p| p.closest_point(at, 1e-12))
            .any(|closest| closest.distance <= NEAR)
    })
}

pub(super) fn offset(a: &Region, d: f64) -> R<Region> {
    if d == 0.0 {
        return Ok(a.clone());
    }
    let slack = SLACK * (a.perimeter() + TAU * d.abs() * a.loops().count() as f64);
    // Those that are sound, and whether each was done loop by loop.
    let mut tried: Vec<(Region, bool)> = Vec::new();
    let mut failed = Vec::new();
    for eps in OFFSETS {
        for by_loops in [true, false] {
            let out = if by_loops {
                a.offset_by_loops(d, eps)
            } else {
                Ok(a.offset_by_shape(d, eps))
            };
            let out = match out.and_then(|out| sound(a, out, d)) {
                Ok(out) => out,
                Err(why) => {
                    failed.push(why);
                    continue;
                }
            };
            // The two ways go wrong in their own places: the same way at
            // another tolerance may only be wrong again.
            let area = out.area();
            if let Some((same, _)) = tried
                .iter()
                .find(|(old, way)| *way != by_loops && (old.area() - area).abs() <= slack)
            {
                return Ok(same.clone());
            }
            tried.push((out, by_loops));
        }
        // Sound both ways, but not the same: one has lost a loop the other
        // has, and all of them.
        let whole = tried.iter().find(|(out, way)| {
            tried.iter().any(|(_, other)| other != way)
                && tried.iter().all(|(other, _)| covers(out, other))
        });
        if let Some((out, _)) = whole {
            return Ok(out.clone());
        }
    }
    let areas: Vec<String> = tried
        .iter()
        .map(|(out, _)| format!("{:.6}", out.area()))
        .collect();
    Err(format!(
        "cavalier_contours gave no offset that holds up: {}; of those that might, areas of {}",
        failed.join("; "),
        if areas.is_empty() {
            "none".to_string()
        } else {
            areas.join(", ")
        },
    ))
}

fn failed(doing: &'static str) -> impl Fn(String) -> Failed {
    move |why| Failed { doing, why }
}

impl Profile {
    fn boolean(&self, other: &Profile, op: Op) -> Result<Profile, Failed> {
        let failed = failed(op.name());
        let (a, b) = (
            region(self).map_err(&failed)?,
            region(other).map_err(&failed)?,
        );
        Ok(profile(&boolean(&a, &b, op).map_err(&failed)?))
    }

    /// This and `other`, as one.
    pub fn union(&self, other: &Profile) -> Result<Profile, Failed> {
        self.boolean(other, Op::Union)
    }

    /// This, less `other`.
    pub fn difference(&self, other: &Profile) -> Result<Profile, Failed> {
        self.boolean(other, Op::Difference)
    }

    /// What of this is in `other` too.
    pub fn intersection(&self, other: &Profile) -> Result<Profile, Failed> {
        self.boolean(other, Op::Intersection)
    }

    /// Grown by `by` all round, or shrunk by a negative one. Corners that
    /// grow are rounded, and those that shrink stay sharp.
    pub fn offset(&self, by: f64) -> Result<Profile, Failed> {
        let failed = failed("offset");
        let a = region(self).map_err(&failed)?;
        Ok(profile(&offset(&a, by).map_err(&failed)?))
    }

    /// Its area, its Béziers taken for the arcs an operation would make of
    /// them.
    pub fn area(&self) -> Result<f64, Failed> {
        Ok(region(self).map_err(failed("area"))?.area())
    }
}
