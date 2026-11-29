//! Béziers to lines and arcs, within a tolerance: each cubic is split at its
//! inflections, then each part fitted with a biarc (two arcs, tangent to the
//! curve at its ends and to each other where they meet), halving the part
//! until the biarc is within tolerance of it.

use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{PlineVertex, seg_closest_point};
use kurbo::{CubicBez, ParamCurve, ParamCurveDeriv, Point, Vec2};

/// Samples of a part checked against its biarc.
const SAMPLES: usize = 16;

/// Bulges under this are lines: an arc this flat is within 1e-9 of its
/// chord's length of the chord.
const FLAT: f64 = 1e-9;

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

fn vertex(p: Point, bulge: f64) -> PlineVertex<f64> {
    PlineVertex::new(p.x, p.y, bulge)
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

fn fit_part(c: &CubicBez, tolerance: f64, depth: usize, out: &mut Vec<PlineVertex<f64>>) {
    let chord = c.p3 - c.p0;
    // Nothing of a curve: fonts have them. Its start is the next one's.
    let size = [c.p1, c.p2, c.p3]
        .iter()
        .map(|&p| (p - c.p0).hypot())
        .fold(0.0, f64::max);
    if size < tolerance * 1e-3 {
        return;
    }
    // Straight, or as good as: its control points within tolerance of its
    // chord, and between its ends.
    let along = |p: Point| (p - c.p0).dot(chord) / chord.dot(chord).max(1e-300);
    let off = |p: Point| ((p - c.p0).cross(chord) / chord.hypot().max(1e-300)).abs();
    let flat = chord.hypot() > 0.0
        && [c.p1, c.p2]
            .iter()
            .all(|&p| off(p) <= tolerance * 0.5 && (-1e-9..=1.0 + 1e-9).contains(&along(p)));
    if flat || depth > 16 {
        out.push(vertex(c.p0, 0.0));
        return;
    }
    if let Some((j, b0, b1)) = biarc(c.p0, tangent(c, 0.0), c.p3, tangent(c, 1.0)) {
        let segs = [
            (vertex(c.p0, b0), vertex(j, 0.0)),
            (vertex(j, b1), vertex(c.p3, 0.0)),
        ];
        if deviation(c, &segs) <= tolerance {
            for (a, _) in segs {
                out.push(if a.bulge.abs() < FLAT {
                    a.with_bulge(0.0)
                } else {
                    a
                });
            }
            return;
        }
    }
    let (a, b) = c.subdivide();
    fit_part(&a, tolerance, depth + 1, out);
    fit_part(&b, tolerance, depth + 1, out);
}

/// A cubic as vertices of lines and arcs within `tolerance` of it: all but
/// its end, which is the next segment's start.
pub(super) fn fit_cubic(c: &CubicBez, tolerance: f64, out: &mut Vec<PlineVertex<f64>>) {
    let mut ts = vec![0.0];
    ts.extend(
        c.inflections()
            .into_iter()
            .filter(|t| (1e-6..1.0 - 1e-6).contains(t)),
    );
    ts.push(1.0);
    ts.sort_by(f64::total_cmp);
    for w in ts.windows(2) {
        fit_part(&c.subsegment(w[0]..w[1]), tolerance, 0, out);
    }
}
