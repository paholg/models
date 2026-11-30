//! A profile grown side by side, and its other hand.

use std::f64::consts::TAU;

use glam::{DVec2, dvec2};
use kurbo::Shape;

use super::shape::path;
use super::{Outline, Profile, Segment};
use crate::Failed;

/// Sides nearer parallel than this where they meet are taken to run on, one
/// into the next.
const SMOOTH: f64 = 1e-9;

/// A side's line or circle, moved out.
#[derive(Clone, Copy)]
enum Curve {
    Line { through: DVec2, along: DVec2 },
    Circle { center: DVec2, radius: f64 },
}

fn end(segment: &Segment) -> DVec2 {
    match *segment {
        Segment::Line { to }
        | Segment::Arc { to, .. }
        | Segment::Quadratic { to, .. }
        | Segment::Cubic { to, .. } => to,
    }
}

/// Where two curves cross, nearest `near`: none where they don't, or only
/// touch.
fn crossing(a: Curve, b: Curve, near: DVec2) -> Option<DVec2> {
    let nearest = |points: [DVec2; 2]| {
        let [p, q] = points;
        if p.distance_squared(near) <= q.distance_squared(near) {
            p
        } else {
            q
        }
    };
    // A line's with a circle.
    let through = |at: DVec2, along: DVec2, center: DVec2, radius: f64| {
        let foot = at + along * (center - at).dot(along);
        let reach = radius * radius - foot.distance_squared(center);
        (reach > SMOOTH).then(|| {
            let half = reach.sqrt() * along;
            nearest([foot - half, foot + half])
        })
    };
    match (a, b) {
        (
            Curve::Line {
                through: p,
                along: d,
            },
            Curve::Line {
                through: q,
                along: e,
            },
        ) => {
            let across = d.perp_dot(e);
            (across.abs() > SMOOTH).then(|| p + d * (q - p).perp_dot(e) / across)
        }
        (Curve::Line { through: p, along }, Curve::Circle { center, radius })
        | (Curve::Circle { center, radius }, Curve::Line { through: p, along }) => {
            through(p, along, center, radius)
        }
        (
            Curve::Circle { center, radius },
            Curve::Circle {
                center: other,
                radius: its,
            },
        ) => {
            let apart = center.distance(other);
            if apart < SMOOTH {
                return None;
            }
            // The line through where they cross.
            let along = (other - center) / apart;
            let out = (apart * apart + radius * radius - its * its) / (2.0 * apart);
            through(center + out * along, along.perp(), center, radius)
        }
    }
}

/// An outline with each side `by` to its right, or its left for less than
/// nothing.
fn spread(outline: &Outline, by: f64) -> Result<Outline, String> {
    let n = outline.segments.len();
    let mut corners = vec![outline.start];
    corners.extend(outline.segments.iter().map(end));
    // Each side's curve moved, and which way is out of it at each end.
    let mut curves = Vec::new();
    for (i, segment) in outline.segments.iter().enumerate() {
        let (from, to) = (corners[i], corners[i + 1]);
        curves.push(match *segment {
            Segment::Line { .. } => {
                let along = (to - from).try_normalize().ok_or("a side has no length")?;
                let right = -along.perp();
                (
                    Curve::Line {
                        through: from + by * right,
                        along,
                    },
                    [right, right],
                )
            }
            Segment::Arc {
                center, clockwise, ..
            } => {
                let turn = if clockwise { -1.0 } else { 1.0 };
                let radius = from.distance(center) + turn * by;
                if radius <= SMOOTH {
                    return Err("an arc shrinks to nothing".into());
                }
                let out = |at: DVec2| turn * (at - center).normalize();
                (Curve::Circle { center, radius }, [out(from), out(to)])
            }
            Segment::Quadratic { .. } | Segment::Cubic { .. } => {
                return Err("only lines and arcs keep their sides".into());
            }
        });
    }
    // Each corner: where its two sides now cross, or straight out from it
    // where one runs on into the next.
    let mut moved = Vec::new();
    for i in 0..n {
        let (before, after) = (curves[(i + n - 1) % n], curves[i]);
        let (was, out) = (corners[i], before.1[1]);
        let straight = was + by * out;
        if out.perp_dot(after.1[0]).abs() < 1e-6 {
            moved.push(straight);
            continue;
        }
        let crossed = crossing(before.0, after.0, straight);
        moved.push(crossed.ok_or_else(|| format!("the sides at {was} no longer meet"))?);
    }
    let corner = |i: usize| moved[i % n];
    let segments = outline
        .segments
        .iter()
        .enumerate()
        .map(|(i, segment)| match *segment {
            Segment::Arc {
                center, clockwise, ..
            } => Segment::Arc {
                to: corner(i + 1),
                center,
                clockwise,
            },
            _ => Segment::Line { to: corner(i + 1) },
        })
        .collect();
    let spread = Outline {
        start: corner(0),
        segments,
    };
    // A side its neighbors have closed over comes out backwards.
    let mut from = [outline.start, spread.start];
    for (was, now) in outline.segments.iter().zip(&spread.segments) {
        let to = [end(was), end(now)];
        let gone = match *was {
            Segment::Arc {
                center, clockwise, ..
            } => {
                let swept = |from: DVec2, to: DVec2| {
                    let (a, b) = (from - center, to - center);
                    let turn = if clockwise { -1.0 } else { 1.0 };
                    (turn * a.perp_dot(b)).atan2(a.dot(b)).rem_euclid(TAU)
                };
                (swept(from[0], to[0]) - swept(from[1], to[1])).abs() > TAU / 2.0
            }
            _ => (to[0] - from[0]).dot(to[1] - from[1]) <= 0.0,
        };
        if gone {
            return Err(format!("the side to {} shrinks to nothing", to[0]));
        }
        from = to;
    }
    Ok(spread)
}

impl Outline {
    /// Mirrored in the y axis, and gone round the other way: so wound as it
    /// was, and its arcs turning as they did.
    fn flipped(&self) -> Outline {
        let over = |p: DVec2| dvec2(-p.x, p.y);
        let mut corners = vec![self.start];
        corners.extend(self.segments.iter().map(end));
        let segments = (0..self.segments.len())
            .rev()
            .map(|i| {
                let to = over(corners[i]);
                match self.segments[i] {
                    Segment::Line { .. } => Segment::Line { to },
                    Segment::Arc {
                        center, clockwise, ..
                    } => Segment::Arc {
                        to,
                        center: over(center),
                        clockwise,
                    },
                    Segment::Quadratic { control, .. } => Segment::Quadratic {
                        control: over(control),
                        to,
                    },
                    Segment::Cubic { control, .. } => Segment::Cubic {
                        control: [over(control[1]), over(control[0])],
                        to,
                    },
                }
            })
            .collect();
        Outline {
            start: over(self.start),
            segments,
        }
    }
}

impl Profile {
    /// Its other hand: mirrored in the y axis. A shape may be, where a piece
    /// may not.
    pub fn flipped(&self) -> Profile {
        self.each(Outline::flipped)
    }

    /// The same, in parts that overlap by `over`, each all in one and with
    /// no hole: a region with holes is cut across through each one's
    /// middle. To cut with, a part at a time, where a kernel won't take a
    /// tool in several parts, or with many holes. `over` is less than half
    /// as far as any hole is high.
    pub fn strips(&self, over: f64) -> Result<Vec<Profile>, Failed> {
        let alone = |region: &super::Region| Profile {
            regions: vec![region.clone()],
        };
        let mut parts = Vec::new();
        for region in &self.regions {
            if region.holes.is_empty() {
                parts.push(alone(region));
                continue;
            }
            let whole = alone(region);
            let [low, high] = whole.bounds();
            let mut cuts: Vec<f64> = region
                .holes
                .iter()
                .map(|hole| {
                    let ends = path(hole).bounding_box();
                    f64::midpoint(ends.y0, ends.y1)
                })
                .collect();
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            cuts.insert(0, low.y - 1.0 - over);
            cuts.push(high.y + 1.0 + over);
            for span in cuts.windows(2) {
                let strip = Profile::polygon(&[
                    dvec2(low.x - 1.0, span[0] - over),
                    dvec2(high.x + 1.0, span[0] - over),
                    dvec2(high.x + 1.0, span[1] + over),
                    dvec2(low.x - 1.0, span[1] + over),
                ]);
                let within = whole.intersection(&strip)?;
                parts.extend(within.regions.iter().map(alone));
            }
        }
        Ok(parts)
    }

    /// Grown by `by`, or shrunk by a negative one, each side moved and
    /// every corner kept, sharp ones sharp: the same sides, for a loft from
    /// one to the other. Of lines and arcs, by no more than leaves each
    /// side some length, and its neighbors still meeting.
    pub fn spread(&self, by: f64) -> Result<Profile, Failed> {
        let failed = |why: String| Failed {
            doing: "spread",
            why,
        };
        // Out of a region is to the right of its outline, and the left of
        // its holes', all wound counter-clockwise.
        let wound = |outline: &Outline| path(outline).area().signum();
        let mut out = self.clone();
        for region in &mut out.regions {
            let turn = wound(&region.outline);
            region.outline = spread(&region.outline, turn * by).map_err(failed)?;
            for hole in &mut region.holes {
                *hole = spread(hole, -wound(hole) * by).map_err(failed)?;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_spreads_to_a_square_and_a_ring_thickens() {
        let square = Profile::polygon(&[
            dvec2(0.0, 0.0),
            dvec2(4.0, 0.0),
            dvec2(4.0, 4.0),
            dvec2(0.0, 4.0),
        ]);
        let grown = square.spread(1.0).unwrap();
        assert_eq!(grown.regions[0].outline.segments.len(), 4);
        assert!((grown.area().unwrap() - 36.0).abs() < 1e-9);
        assert!((square.spread(-1.0).unwrap().area().unwrap() - 4.0).abs() < 1e-9);
        let ring = Profile::circle(DVec2::ZERO, 3.0)
            .difference(&Profile::circle(DVec2::ZERO, 2.0))
            .unwrap();
        // Its hole closes at 2.
        assert!(ring.spread(2.5).is_err());
        let thick = ring.spread(0.5).unwrap().area().unwrap();
        let expect = std::f64::consts::PI * (3.5 * 3.5 - 1.5 * 1.5);
        assert!((thick - expect).abs() < 1e-6, "{thick}");
    }

    #[test]
    fn a_notch_keeps_its_corners_where_an_offset_rounds_them() {
        // A square with a round bite out of a side.
        let bitten = Profile::polygon(&[
            dvec2(0.0, 0.0),
            dvec2(10.0, 0.0),
            dvec2(10.0, 10.0),
            dvec2(0.0, 10.0),
        ])
        .difference(&Profile::circle(dvec2(5.0, 0.0), 2.0))
        .unwrap();
        let sides = bitten.regions[0].outline.segments.len();
        for by in [-0.4, 0.4] {
            // The bite's sides close over the bottom's ends.
            assert!(bitten.spread(-3.5).is_err());
            let spread = bitten.spread(by).unwrap();
            assert_eq!(spread.regions[0].outline.segments.len(), sides);
            // The square's, less half the bite's.
            let (side, bite) = (10.0 + 2.0 * by, 2.0 - by);
            let across = (bite * bite - by * by).sqrt();
            let half = bite * bite * (across / by.abs()).atan() - by.abs() * across;
            let left = if by > 0.0 {
                std::f64::consts::PI * bite * bite - half
            } else {
                half
            };
            let expect = side * side - left;
            let got = spread.area().unwrap();
            assert!((got - expect).abs() < 1e-6, "{by}: {got} isn't {expect}");
        }
    }

    #[test]
    fn strips_are_the_same_shape_with_no_holes() {
        // A slab with two rows of three holes, and a disc beside it.
        let mut slab = Profile::polygon(&[
            dvec2(0.0, 0.0),
            dvec2(13.0, 0.0),
            dvec2(13.0, 9.0),
            dvec2(0.0, 9.0),
        ]);
        for (x, y) in [
            (1.0, 1.0),
            (5.0, 1.0),
            (9.0, 1.0),
            (1.0, 5.0),
            (5.0, 5.0),
            (9.0, 5.0),
        ] {
            let hole = Profile::polygon(&[
                dvec2(x, y),
                dvec2(x + 3.0, y),
                dvec2(x + 3.0, y + 3.0),
                dvec2(x, y + 3.0),
            ]);
            slab = slab.difference(&hole).unwrap();
        }
        let disc = Profile::circle(dvec2(20.0, 4.0), 2.0);
        let both = Profile {
            regions: [slab.regions.clone(), disc.regions.clone()].concat(),
        };
        let strips = both.strips(0.1).unwrap();
        assert!(
            strips
                .iter()
                .all(|s| s.regions.len() == 1 && s.regions[0].holes.is_empty())
        );
        // Three strips of the slab, and the disc.
        assert_eq!(strips.len(), 4);
        let mut all = Profile::default();
        for strip in &strips {
            all = all.union(strip).unwrap();
        }
        assert!((all.area().unwrap() - both.area().unwrap()).abs() < 1e-9);
        assert_eq!(all.regions.iter().map(|r| r.holes.len()).sum::<usize>(), 6);
    }

    #[test]
    fn flipped_is_the_other_hand_wound_the_same() {
        let shape = Profile::rounded_rectangle(dvec2(3.0, 1.0), dvec2(4.0, 2.0), 0.5);
        let flipped = shape.flipped();
        assert!((flipped.area().unwrap() - shape.area().unwrap()).abs() < 1e-9);
        let [lo, hi] = flipped.bounds();
        assert!((lo - dvec2(-5.0, 0.0)).length() < 1e-6 && (hi - dvec2(-1.0, 2.0)).length() < 1e-6);
        assert!(path(&flipped.regions[0].outline).area() > 0.0);
    }
}
