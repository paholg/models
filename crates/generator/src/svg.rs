//! Profiles from SVG: what its paths fill, by each one's fill rule.

use glam::{DVec2, dvec2};
use kurbo::{BezPath, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Point, Shape};
use usvg::tiny_skia_path::PathSegment;
use usvg::{FillRule, Group, Node, Options, Tree};

use crate::{Outline, Profile, Region, Segment};

/// Subpaths shorter around than this, in the SVG's units, are dropped.
const SPECK: f64 = 1e-6;

/// Paths that share less area than this, in its units squared, are apart.
const OVER: f64 = 1e-9;

/// One closed subpath, and the rule its path fills by.
struct Loop {
    path: BezPath,
    path_index: usize,
}

/// What an SVG's paths fill, as it reads: x to the right and y up, in its own
/// units.
///
/// A path's subpaths are taken not to cross each other. Strokes, clips and
/// text aren't read.
pub fn svg(text: &str) -> Result<Profile, String> {
    let tree = Tree::from_str(text, &Options::default()).map_err(|e| e.to_string())?;
    let mut loops = Vec::new();
    let mut rules = Vec::new();
    gather(tree.root(), &mut loops, &mut rules);
    let mut paths: Vec<Profile> = Vec::new();
    for (index, &rule) in rules.iter().enumerate() {
        let of: Vec<&BezPath> = loops
            .iter()
            .filter(|l| l.path_index == index)
            .map(|l| &l.path)
            .collect();
        let filled = |at: Point| {
            let winding: i32 = of.iter().map(|path| path.winding(at)).sum();
            match rule {
                FillRule::NonZero => winding != 0,
                FillRule::EvenOdd => winding % 2 != 0,
            }
        };
        // A subpath with fill on one side only is an edge of it: an outline
        // with the fill inside, a hole with it outside.
        let mut outlines: Vec<&BezPath> = Vec::new();
        let mut holes: Vec<&BezPath> = Vec::new();
        for &path in &of {
            let Some((left, right)) = beside(path) else {
                continue;
            };
            let (inside, outside) = if path.area() > 0.0 {
                (left, right)
            } else {
                (right, left)
            };
            match (filled(inside), filled(outside)) {
                (true, false) => outlines.push(path),
                (false, true) => holes.push(path),
                _ => {}
            }
        }
        // Each hole is in the smallest outline around it.
        let mut regions: Vec<Region> = outlines
            .iter()
            .map(|path| Region {
                outline: outline(path),
                holes: Vec::new(),
            })
            .collect();
        for hole in holes {
            let at = start(hole);
            let around = (0..outlines.len())
                .filter(|&i| outlines[i].winding(at) != 0)
                .min_by(|&a, &b| {
                    let area = |i: usize| outlines[i].area().abs();
                    area(a).total_cmp(&area(b))
                })
                .ok_or("a hole is in no outline")?;
            regions[around].holes.push(outline(hole));
        }
        if !regions.is_empty() {
            paths.push(Profile { regions });
        }
    }
    if paths.is_empty() {
        return Err("it has no filled paths".into());
    }
    // Paths apart are kept as they are; any over another, and they're all
    // made one, their Béziers arcs.
    let over = |a: &Profile, b: &Profile| -> Result<bool, String> {
        let ([alo, ahi], [blo, bhi]) = (a.bounds(), b.bounds());
        if alo.cmpgt(bhi).any() || blo.cmpgt(ahi).any() {
            return Ok(false);
        }
        let shared = a.intersection(b).and_then(|both| both.area());
        Ok(shared.map_err(|e| e.to_string())? > OVER)
    };
    let mut overlap = false;
    for (i, a) in paths.iter().enumerate() {
        for b in &paths[..i] {
            overlap = overlap || over(a, b)?;
        }
    }
    if overlap {
        let mut all = Profile::default();
        for path in &paths {
            all = all.union(path).map_err(|e| e.to_string())?;
        }
        return Ok(all);
    }
    Ok(Profile {
        regions: paths.into_iter().flat_map(|p| p.regions).collect(),
    })
}

/// Every filled path's closed subpaths, y up, and each path's rule.
fn gather(group: &Group, loops: &mut Vec<Loop>, rules: &mut Vec<FillRule>) {
    for node in group.children() {
        match node {
            Node::Group(inner) => gather(inner, loops, rules),
            Node::Path(path) => {
                let Some(fill) = path.fill() else { continue };
                if !path.is_visible() {
                    continue;
                }
                let by = path.abs_transform();
                let at = |p: usvg::tiny_skia_path::Point| {
                    let (x, y) = (f64::from(p.x), f64::from(p.y));
                    let (sx, kx, tx) = (f64::from(by.sx), f64::from(by.kx), f64::from(by.tx));
                    let (ky, sy, ty) = (f64::from(by.ky), f64::from(by.sy), f64::from(by.ty));
                    Point::new(sx * x + kx * y + tx, -(ky * x + sy * y + ty))
                };
                let mut whole = BezPath::new();
                for segment in path.data().segments() {
                    match segment {
                        PathSegment::MoveTo(p) => whole.move_to(at(p)),
                        PathSegment::LineTo(p) => whole.line_to(at(p)),
                        PathSegment::QuadTo(c, p) => whole.quad_to(at(c), at(p)),
                        PathSegment::CubicTo(a, b, p) => whole.curve_to(at(a), at(b), at(p)),
                        PathSegment::Close => whole.close_path(),
                    }
                }
                let index = rules.len();
                rules.push(fill.rule());
                loops.extend(subpaths(&whole).into_iter().map(|path| Loop {
                    path,
                    path_index: index,
                }));
            }
            _ => {}
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(body: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">{body}</svg>"#)
    }

    #[test]
    fn a_square_with_a_hole_is_one_region() {
        // The hole wound the same way, which only even-odd leaves open.
        let d = "M0 0H10V10H0Z M2 2H8V8H2Z";
        let both = svg(&wrap(&format!(r#"<path fill-rule="evenodd" d="{d}"/>"#))).unwrap();
        assert_eq!(both.regions.len(), 1);
        assert_eq!(both.regions[0].holes.len(), 1);
        assert!((both.area().unwrap() - 64.0).abs() < 1e-9);
        let solid = svg(&wrap(&format!(r#"<path d="{d}"/>"#))).unwrap();
        assert_eq!(solid.regions[0].holes.len(), 0);
        assert!((solid.area().unwrap() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn it_reads_y_up_through_transforms() {
        let body = r#"<g transform="translate(10 20)"><path d="M0 0h4v2h-4z"/></g>"#;
        let [lo, hi] = svg(&wrap(body)).unwrap().bounds();
        assert_eq!((lo, hi), (dvec2(10.0, -22.0), dvec2(14.0, -20.0)));
    }

    #[test]
    fn an_island_in_a_hole_is_a_region_of_its_own() {
        let d = "M0 0H10V10H0Z M2 2V8H8V2Z M4 4H6V6H4Z";
        let got = svg(&wrap(&format!(r#"<path d="{d}"/>"#))).unwrap();
        assert_eq!(got.regions.len(), 2);
        assert!((got.area().unwrap() - 68.0).abs() < 1e-9);
    }

    #[test]
    fn what_fills_nothing_fails() {
        assert!(svg(&wrap(r#"<path fill="none" d="M0 0h4v2h-4z"/>"#)).is_err());
    }

    #[test]
    fn paths_over_each_other_are_made_one() {
        let over = r#"<path d="M0 0h4v4h-4z"/><path d="M1 1h4v4h-4z"/>"#;
        let got = svg(&wrap(over)).unwrap();
        assert_eq!(got.regions.len(), 1);
        assert!((got.area().unwrap() - 23.0).abs() < 1e-6);
        let apart = r#"<path d="M0 0h4v4h-4z"/><path d="M4 0h4v4h-4z"/>"#;
        assert_eq!(svg(&wrap(apart)).unwrap().regions.len(), 2);
    }
}
