//! Profiles from closed curves, by a fill rule: what SVG paths and a font's
//! glyphs both are.

use glam::{DVec2, dvec2};
use kurbo::{BezPath, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Point, Shape};

use crate::{Outline, Profile, Region, Segment};

/// Subpaths shorter around than this, in their own units, are dropped.
const SPECK: f64 = 1e-6;

/// Paths that share less area than this, in their units squared, are apart.
const OVER: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rule {
    NonZero,
    EvenOdd,
}

/// What paths fill, each by its rule: a path is its subpaths, which are
/// taken not to cross each other.
///
/// What's apart is kept as it is; what's over something else is made one
/// with it, their Béziers arcs. None for paths that fill nothing.
pub(crate) fn filled(paths: &[(BezPath, Rule)]) -> Result<Option<Profile>, String> {
    let mut each: Vec<Profile> = Vec::new();
    for (whole, rule) in paths {
        let of = subpaths(whole);
        let flat: Vec<Vec<Point>> = of.iter().map(flattened).collect();
        let fills = |at: Point| {
            let winding: i32 = flat.iter().map(|path| winding(path, at)).sum();
            match rule {
                Rule::NonZero => winding != 0,
                Rule::EvenOdd => winding % 2 != 0,
            }
        };
        // A subpath with fill on one side only is an edge of it: an outline
        // with the fill inside, a hole with it outside.
        let mut outlines: Vec<usize> = Vec::new();
        let mut holes: Vec<usize> = Vec::new();
        for (i, path) in of.iter().enumerate() {
            let Some((left, right)) = beside(path) else {
                continue;
            };
            let (inside, outside) = if path.area() > 0.0 {
                (left, right)
            } else {
                (right, left)
            };
            match (fills(inside), fills(outside)) {
                (true, false) => outlines.push(i),
                (false, true) => holes.push(i),
                _ => {}
            }
        }
        // Each hole is in the smallest outline around it.
        let mut regions: Vec<Region> = outlines
            .iter()
            .map(|&i| Region {
                outline: outline(&of[i]),
                holes: Vec::new(),
            })
            .collect();
        for hole in holes {
            let at = start(&of[hole]);
            let around = (0..outlines.len())
                .filter(|&k| winding(&flat[outlines[k]], at) != 0)
                .min_by(|&a, &b| {
                    let area = |k: usize| of[outlines[k]].area().abs();
                    area(a).total_cmp(&area(b))
                })
                .ok_or("a hole is in no outline")?;
            regions[around].holes.push(outline(&of[hole]));
        }
        // Each on its own: a path's subpaths may cross after all, as the
        // strokes of a glyph's x do.
        each.extend(regions.into_iter().map(|region| Profile {
            regions: vec![region],
        }));
    }
    if each.is_empty() {
        return Ok(None);
    }
    let over = |a: &Profile, b: &Profile| -> Result<bool, String> {
        let ([alo, ahi], [blo, bhi]) = (a.bounds(), b.bounds());
        if alo.cmpgt(bhi).any() || blo.cmpgt(ahi).any() {
            return Ok(false);
        }
        let shared = a.intersection(b).and_then(|both| both.area());
        Ok(shared.map_err(|e| e.to_string())? > OVER)
    };
    // Those over each other are made one, and one with whatever that is
    // over, until none is.
    let mut apart: Vec<Profile> = Vec::new();
    for mut next in each {
        loop {
            let mut found = None;
            for (i, other) in apart.iter().enumerate() {
                if over(&next, other)? {
                    found = Some(i);
                    break;
                }
            }
            let Some(i) = found else { break };
            let other = apart.swap_remove(i);
            next = next.union(&other).map_err(|e| e.to_string())?;
        }
        apart.push(next);
    }
    Ok(Some(Profile {
        regions: apart.into_iter().flat_map(|p| p.regions).collect(),
    }))
}

/// How near a subpath its flattening keeps: far nearer than the points
/// beside it that are asked about.
const FLAT: f64 = 1e-9;

/// A closed subpath as the corners of a polygon.
fn flattened(path: &BezPath) -> Vec<Point> {
    let mut points = Vec::new();
    kurbo::flatten(path.iter(), FLAT, |el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => points.push(p),
        _ => {}
    });
    points
}

/// How many times a closed polygon goes round a point, counter-clockwise.
/// kurbo's own count misses for points near a curve.
fn winding(polygon: &[Point], at: Point) -> i32 {
    let mut turns = 0;
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let side = (b - a).cross(at - a);
        if a.y <= at.y && b.y > at.y && side > 0.0 {
            turns += 1;
        } else if a.y > at.y && b.y <= at.y && side < 0.0 {
            turns -= 1;
        }
    }
    turns
}

/// A path's subpaths, each closed, as fills take them.
fn subpaths(whole: &BezPath) -> Vec<BezPath> {
    let mut all: Vec<BezPath> = Vec::new();
    for &el in whole.elements() {
        match el {
            PathEl::MoveTo(_) => all.push(BezPath::from_vec(vec![el])),
            PathEl::ClosePath => {}
            _ => {
                if let Some(last) = all.last_mut() {
                    last.push(el);
                }
            }
        }
    }
    for path in &mut all {
        path.close_path();
    }
    all.retain(|path| path.segments().map(|s| s.arclen(1e-9)).sum::<f64>() > SPECK);
    all
}

fn start(path: &BezPath) -> Point {
    match path.elements()[0] {
        PathEl::MoveTo(p) => p,
        _ => unreachable!("a subpath starts with a move"),
    }
}

/// Points just left and just right of a subpath's longest segment, at its
/// middle: none for one with no length.
fn beside(path: &BezPath) -> Option<(Point, Point)> {
    let longest = path
        .segments()
        .max_by(|a, b| a.arclen(1e-9).total_cmp(&b.arclen(1e-9)))?;
    let (at, near) = (longest.eval(0.5), longest.eval(0.5 + 1e-3));
    let along = (near - at).normalize();
    let step = 1e-6 * longest.arclen(1e-9).max(SPECK);
    let left = kurbo::Vec2::new(-along.y, along.x) * step;
    Some((at + left, at - left))
}

/// A subpath as an outline, counter-clockwise.
fn outline(path: &BezPath) -> Outline {
    let path = if path.area() < 0.0 {
        path.reverse_subpaths()
    } else {
        path.clone()
    };
    let v = |p: Point| dvec2(p.x, p.y);
    let from: DVec2 = v(start(&path));
    let mut segments: Vec<Segment> = path
        .segments()
        .filter(|s| s.arclen(1e-9) > 0.0)
        .map(|s| match s {
            PathSeg::Line(l) => Segment::Line { to: v(l.p1) },
            PathSeg::Quad(q) => Segment::Quadratic {
                control: v(q.p1),
                to: v(q.p2),
            },
            PathSeg::Cubic(c) => Segment::Cubic {
                control: [v(c.p1), v(c.p2)],
                to: v(c.p3),
            },
        })
        .collect();
    // Ended where it began, to the last bit.
    if let Some(Segment::Line { to } | Segment::Quadratic { to, .. } | Segment::Cubic { to, .. }) =
        segments.last_mut()
    {
        *to = from;
    }
    Outline {
        start: from,
        segments,
    }
}
