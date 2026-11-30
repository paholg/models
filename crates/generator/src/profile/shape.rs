//! Where a profile is, and the same one elsewhere or another size.

use std::f64::consts::TAU;

use glam::{DVec2, dvec2};
use kurbo::{Arc, BezPath, PathEl, Point, Shape};

use super::{Outline, Profile, Segment};

/// How near a stretched arc's Béziers keep to it.
const ARC_WITHIN: f64 = 1e-7;

fn point(p: DVec2) -> Point {
    Point::new(p.x, p.y)
}

/// An arc from `at`, as kurbo has it.
fn arc(at: DVec2, to: DVec2, center: DVec2, clockwise: bool) -> Arc {
    let (from, until) = (at - center, to - center);
    // Counter-clockwise, in (0, a turn]: an arc back to where it began is a
    // circle.
    let mut sweep = from.perp_dot(until).atan2(from.dot(until));
    if sweep <= 0.0 || (to - at).length() < 1e-9 {
        sweep += TAU;
    }
    if clockwise {
        sweep -= TAU;
        if sweep == 0.0 {
            sweep = -TAU;
        }
    }
    let radius = from.length();
    Arc::new(point(center), (radius, radius), from.to_angle(), sweep, 0.0)
}

pub(super) fn path(outline: &Outline) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(point(outline.start));
    let mut at = outline.start;
    for segment in &outline.segments {
        at = match *segment {
            Segment::Line { to } => {
                path.line_to(point(to));
                to
            }
            Segment::Arc {
                to,
                center,
                clockwise,
            } => {
                path.extend(arc(at, to, center, clockwise).append_iter(ARC_WITHIN));
                to
            }
            Segment::Quadratic { control, to } => {
                path.quad_to(point(control), point(to));
                to
            }
            Segment::Cubic { control, to } => {
                path.curve_to(point(control[0]), point(control[1]), point(to));
                to
            }
        };
    }
    path.close_path();
    path
}

impl Outline {
    /// Each point put through `f`, which only moves, or scales the same both
    /// ways: arcs stay arcs.
    fn mapped(&self, f: impl Fn(DVec2) -> DVec2) -> Outline {
        Outline {
            start: f(self.start),
            segments: self
                .segments
                .iter()
                .map(|segment| match *segment {
                    Segment::Line { to } => Segment::Line { to: f(to) },
                    Segment::Arc {
                        to,
                        center,
                        clockwise,
                    } => Segment::Arc {
                        to: f(to),
                        center: f(center),
                        clockwise,
                    },
                    Segment::Quadratic { control, to } => Segment::Quadratic {
                        control: f(control),
                        to: f(to),
                    },
                    Segment::Cubic { control, to } => Segment::Cubic {
                        control: control.map(&f),
                        to: f(to),
                    },
                })
                .collect(),
        }
    }

    /// The same curve, begun at the corner nearest `near`.
    pub(crate) fn begun_near(&self, near: DVec2) -> Outline {
        let end = |segment: &Segment| match *segment {
            Segment::Line { to }
            | Segment::Arc { to, .. }
            | Segment::Quadratic { to, .. }
            | Segment::Cubic { to, .. } => to,
        };
        // Corner i is where segment i starts.
        let mut corners = vec![self.start];
        corners.extend(self.segments.iter().map(end));
        corners.pop();
        let first = (0..corners.len())
            .min_by(|&a, &b| {
                let far = |i: usize| corners[i].distance_squared(near);
                far(a).total_cmp(&far(b))
            })
            .unwrap_or(0);
        let mut segments = self.segments.clone();
        segments.rotate_left(first);
        Outline {
            start: corners.get(first).copied().unwrap_or(self.start),
            segments,
        }
    }

    /// With its arcs as Béziers, which a stretch can take.
    fn without_arcs(&self) -> Outline {
        let mut segments = Vec::new();
        let mut at = self.start;
        for segment in &self.segments {
            let Segment::Arc {
                to,
                center,
                clockwise,
            } = *segment
            else {
                segments.push(*segment);
                at = match *segment {
                    Segment::Line { to }
                    | Segment::Quadratic { to, .. }
                    | Segment::Cubic { to, .. } => to,
                    Segment::Arc { to, .. } => to,
                };
                continue;
            };
            let from = segments.len();
            for el in arc(at, to, center, clockwise).append_iter(ARC_WITHIN) {
                if let PathEl::CurveTo(a, b, p) = el {
                    segments.push(Segment::Cubic {
                        control: [dvec2(a.x, a.y), dvec2(b.x, b.y)],
                        to: dvec2(p.x, p.y),
                    });
                }
            }
            // Ended on its end, to the last bit.
            if let Some(Segment::Cubic { to: last, .. }) = segments[from..].last_mut() {
                *last = to;
            }
            at = to;
        }
        Outline {
            start: self.start,
            segments,
        }
    }
}

impl Profile {
    fn outlines(&self) -> impl Iterator<Item = &Outline> {
        self.regions.iter().map(|r| &r.outline)
    }

    pub(super) fn each(&self, f: impl Fn(&Outline) -> Outline) -> Profile {
        let mut out = self.clone();
        for region in &mut out.regions {
            region.outline = f(&region.outline);
            for hole in &mut region.holes {
                *hole = f(hole);
            }
        }
        out
    }

    /// Its lowest corner and its highest: of the curves, not their control
    /// points. Nothing's are both at the origin.
    pub fn bounds(&self) -> [DVec2; 2] {
        let boxes: Vec<kurbo::Rect> = self.outlines().map(|o| path(o).bounding_box()).collect();
        let Some(all) = boxes.into_iter().reduce(|a, b| a.union(b)) else {
            return [DVec2::ZERO; 2];
        };
        [dvec2(all.x0, all.y0), dvec2(all.x1, all.y1)]
    }

    pub fn moved(&self, by: DVec2) -> Profile {
        self.each(|outline| outline.mapped(|p| p + by))
    }

    /// Turned about the origin, counter-clockwise.
    pub fn turned(&self, degrees: f64) -> Profile {
        let by = DVec2::from_angle(degrees.to_radians());
        self.each(|outline| outline.mapped(|p| by.rotate(p)))
    }

    /// Scaled about the origin, by this much along x and along y, both above
    /// zero. Stretched, its arcs become Béziers.
    pub fn scaled(&self, by: DVec2) -> Profile {
        assert!(
            by.x > 0.0 && by.y > 0.0,
            "a profile is scaled, not mirrored"
        );
        if by.x == by.y {
            self.each(|outline| outline.mapped(|p| p * by))
        } else {
            self.each(|outline| outline.without_arcs().mapped(|p| p * by))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circles_bounds_are_its_own() {
        let circle = Profile::circle(dvec2(3.0, 1.0), 2.0);
        let [lo, hi] = circle.bounds();
        assert!((lo - dvec2(1.0, -1.0)).length() < 1e-6, "{lo}");
        assert!((hi - dvec2(5.0, 3.0)).length() < 1e-6, "{hi}");
    }

    #[test]
    fn scaling_keeps_arcs_and_stretching_doesnt() {
        let circle = Profile::circle(DVec2::ZERO, 1.0);
        let bigger = circle.scaled(DVec2::splat(2.0)).moved(dvec2(1.0, 0.0));
        assert_eq!(bigger, Profile::circle(dvec2(1.0, 0.0), 2.0));
        let oval = circle.scaled(dvec2(2.0, 1.0));
        let arcs = |p: &Profile| {
            let segments = &p.regions[0].outline.segments;
            segments.iter().any(|s| matches!(s, Segment::Arc { .. }))
        };
        assert!(!arcs(&oval));
        let [lo, hi] = oval.bounds();
        assert!((hi - lo - dvec2(4.0, 2.0)).length() < 1e-6);
        assert!((oval.area().unwrap() - TAU).abs() < 1e-3);
    }
}
