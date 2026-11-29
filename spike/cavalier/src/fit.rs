//! Béziers to lines and arcs, within a tolerance: each cubic is split at its
//! inflections, then each part fitted with a biarc (two arcs, tangent to the
//! curve at its ends and to each other where they meet), halving the part
//! until the biarc is within tolerance of it.

use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{
    seg_arc_radius_and_center, seg_closest_point, PlineSource, PlineSourceMut, PlineVertex,
    Polyline,
};
use kurbo::{
    BezPath, CubicBez, ParamCurve, ParamCurveDeriv, ParamCurveNearest, PathSeg, Point, Vec2,
};

use crate::region::Pl;

#[derive(Default, Debug, Clone, Copy)]
pub struct Fit {
    /// Béziers in the path.
    pub curves: usize,
    /// Lines in the path, kept as they are.
    pub lines: usize,
    /// Arcs the curves became.
    pub arcs: usize,
    /// Lines the curves became, where they were straight.
    pub flats: usize,
}

/// Samples of a part checked against its biarc.
const SAMPLES: usize = 16;

fn tangent(c: &CubicBez, t: f64) -> Vec2 {
    let d = c.deriv().eval(t).to_vec2();
    if d.hypot() > 1e-12 * (c.p3 - c.p0).hypot().max(1e-12) {
        return d.normalize();
    }
    // A control point on its end: the curve leaves toward the next.
    let h = if t < 0.5 { 1e-4 } else { -1e-4 };
    let d = (c.eval(t + h) - c.eval(t)) * h.signum();
    d.normalize()
}

fn bulge(from: Vec2, to: Vec2) -> f64 {
    (from.cross(to).atan2(from.dot(to)) / 2.0).tan()
}

/// The biarc from p0, leaving along t0, to p1, arriving along t1: where its
/// arcs meet, and their bulges. None where there isn't one of two arcs each
/// under half a circle.
fn biarc(p0: Point, t0: Vec2, p1: Point, t1: Vec2) -> Option<(Point, f64, f64)> {
    let v = p1 - p0;
    let t = t0 + t1;
    let k = 2.0 * (1.0 - t0.dot(t1));
    let d = if k < 1e-12 {
        v.dot(v) / (2.0 * v.dot(t))
    } else {
        (-v.dot(t) + (v.dot(t).powi(2) + k * v.dot(v)).sqrt()) / k
    };
    if !(d.is_finite() && d > 0.0) {
        return None;
    }
    let j = (p0 + t0 * d).midpoint(p1 - t1 * d);
    let (b0, b1) = (bulge(t0, j - p0), bulge(p1 - j, t1));
    (b0.abs() < 0.9 && b1.abs() < 0.9).then_some((j, b0, b1))
}

fn v(p: Point, b: f64) -> PlineVertex<f64> {
    PlineVertex::new(p.x, p.y, b)
}

fn deviation(c: &CubicBez, segs: &[(PlineVertex<f64>, PlineVertex<f64>)]) -> f64 {
    (1..SAMPLES)
        .map(|i| {
            let p = c.eval(i as f64 / SAMPLES as f64);
            let p = Vector2::new(p.x, p.y);
            segs.iter()
                .map(|&(a, b)| (seg_closest_point(a, b, p, 1e-12) - p).length())
                .fold(f64::MAX, f64::min)
        })
        .fold(0.0, f64::max)
}

/// Bulges under this are lines: an arc this flat is within 1e-9 of its
/// chord's length of the chord.
const FLAT: f64 = 1e-9;

fn fit_part(c: &CubicBez, tol: f64, depth: usize, out: &mut Vec<PlineVertex<f64>>, fit: &mut Fit) {
    let chord = c.p3 - c.p0;
    // Nothing of a curve: fonts have them. Its start is the next one's.
    let size = [c.p1, c.p2, c.p3]
        .iter()
        .map(|&p| (p - c.p0).hypot())
        .fold(0.0, f64::max);
    if size < tol * 1e-3 {
        return;
    }
    // Straight, or as good as: its control points within tolerance of its
    // chord, and between its ends.
    let along = |p: Point| (p - c.p0).dot(chord) / chord.dot(chord).max(1e-300);
    let off = |p: Point| ((p - c.p0).cross(chord) / chord.hypot().max(1e-300)).abs();
    let flat = chord.hypot() > 0.0
        && [c.p1, c.p2]
            .iter()
            .all(|&p| off(p) <= tol * 0.5 && (-1e-9..=1.0 + 1e-9).contains(&along(p)));
    if flat || depth > 16 {
        out.push(v(c.p0, 0.0));
        fit.flats += 1;
        return;
    }
    if let Some((j, b0, b1)) = biarc(c.p0, tangent(c, 0.0), c.p3, tangent(c, 1.0)) {
        let segs = [(v(c.p0, b0), v(j, 0.0)), (v(j, b1), v(c.p3, 0.0))];
        if deviation(c, &segs) <= tol {
            for (a, _) in segs {
                out.push(if a.bulge.abs() < FLAT {
                    a.with_bulge(0.0)
                } else {
                    a
                });
                if a.bulge.abs() < FLAT {
                    fit.flats += 1;
                } else {
                    fit.arcs += 1;
                }
            }
            return;
        }
    }
    let (a, b) = c.subdivide();
    fit_part(&a, tol, depth + 1, out, fit);
    fit_part(&b, tol, depth + 1, out, fit);
}

fn fit_cubic(c: &CubicBez, tol: f64, out: &mut Vec<PlineVertex<f64>>, fit: &mut Fit) {
    let mut ts = vec![0.0];
    ts.extend(
        c.inflections()
            .into_iter()
            .filter(|t| (1e-6..1.0 - 1e-6).contains(t)),
    );
    ts.push(1.0);
    ts.sort_by(f64::total_cmp);
    for w in ts.windows(2) {
        fit_part(&c.subsegment(w[0]..w[1]), tol, 0, out, fit);
    }
}

/// A path's closed subpaths as polylines of lines and arcs, within `tol` of
/// it. Open subpaths are closed.
pub fn fit_path(path: &BezPath, tol: f64) -> (Vec<Pl>, Fit) {
    let mut fit = Fit::default();
    let mut plines = Vec::new();
    let mut cur: Vec<PlineVertex<f64>> = Vec::new();
    let mut flush = |cur: &mut Vec<PlineVertex<f64>>| {
        if cur.len() >= 2 {
            let mut p = Polyline::new_closed();
            for &x in cur.iter() {
                p.add_vertex(x);
            }
            // The last segment's end is the first's start.
            plines.push(p.remove_repeat_pos(1e-9).unwrap_or(p));
        }
        cur.clear();
    };
    let mut last: Option<Point> = None;
    for seg in path.segments() {
        if last.is_some_and(|l| (l - seg.start()).hypot() > 1e-9) {
            flush(&mut cur);
        }
        last = Some(seg.end());
        match seg {
            PathSeg::Line(l) => {
                if (l.p1 - l.p0).hypot() > 1e-9 {
                    cur.push(v(l.p0, 0.0));
                    fit.lines += 1;
                }
            }
            PathSeg::Quad(q) => {
                fit.curves += 1;
                fit_cubic(&q.raise(), tol, &mut cur, &mut fit);
            }
            PathSeg::Cubic(c) => {
                fit.curves += 1;
                fit_cubic(&c, tol, &mut cur, &mut fit);
            }
        }
    }
    flush(&mut cur);
    (plines, fit)
}

fn point_on(a: PlineVertex<f64>, b: PlineVertex<f64>, f: f64) -> Point {
    if a.bulge_is_zero() {
        return Point::new(a.x, a.y).lerp(Point::new(b.x, b.y), f);
    }
    let (r, c) = seg_arc_radius_and_center(a, b);
    let start = (a.y - c.y).atan2(a.x - c.x);
    let at = start + 4.0 * a.bulge.atan() * f;
    Point::new(c.x + r * at.cos(), c.y + r * at.sin())
}

/// How far the polylines are from the path, measured apart from the
/// fitting: the furthest of points along the path from the polylines, and of
/// points along the polylines from the path.
pub fn measure(path: &BezPath, plines: &[Pl]) -> f64 {
    let mut worst = 0.0f64;
    for seg in path.segments() {
        for i in 0..=64 {
            let p = seg.eval(i as f64 / 64.0);
            let d = plines
                .iter()
                .filter_map(|pl| pl.closest_point(Vector2::new(p.x, p.y), 1e-12))
                .map(|r| r.distance)
                .fold(f64::MAX, f64::min);
            worst = worst.max(d);
        }
    }
    let segs: Vec<PathSeg> = path.segments().collect();
    for pl in plines {
        for (a, b) in pl.iter_segments() {
            for i in 0..=8 {
                let p = point_on(a, b, i as f64 / 8.0);
                let d = segs
                    .iter()
                    .map(|s| s.nearest(p, 1e-9).distance_sq)
                    .fold(f64::MAX, f64::min)
                    .sqrt();
                worst = worst.max(d);
            }
        }
    }
    worst
}
