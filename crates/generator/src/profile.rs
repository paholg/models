//! Shapes in 2D, to extrude: plain data, which no kernel has seen.

use glam::DVec2;

use crate::Plane;

mod fit;
mod ops;
mod region;
mod shape;
mod sides;
#[cfg(test)]
mod tests;

/// Regions of a plane, none overlapping another.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    pub regions: Vec<Region>,
}

/// An outline, less its holes.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub outline: Outline,
    pub holes: Vec<Outline>,
}

/// A closed curve: from `start`, through each segment, and back.
/// Counter-clockwise, as are a region's holes: which is which is the
/// region's to say.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub start: DVec2,
    pub segments: Vec<Segment>,
}

/// From where the last one ended. Lines and arcs stay what they are through
/// 2D operations; the Béziers, which text and SVG bring, are made arcs of by
/// the first one that touches them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    Line {
        to: DVec2,
    },
    Arc {
        to: DVec2,
        center: DVec2,
        clockwise: bool,
    },
    Quadratic {
        control: DVec2,
        to: DVec2,
    },
    Cubic {
        control: [DVec2; 2],
        to: DVec2,
    },
}

/// A profile on a plane: what a kernel extrudes.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub profile: Profile,
    pub plane: Plane,
}

impl Profile {
    /// Straight sides through these points, counter-clockwise.
    pub fn polygon(points: &[DVec2]) -> Self {
        let outline = Outline {
            start: points[0],
            segments: points[1..]
                .iter()
                .chain(&points[..1])
                .map(|&to| Segment::Line { to })
                .collect(),
        };
        Self {
            regions: vec![Region {
                outline,
                holes: Vec::new(),
            }],
        }
    }

    /// Straight sides through these points, wound either way; and whether
    /// they were clockwise, and so are turned about here.
    pub fn polygon_wound(points: &[DVec2]) -> (Self, bool) {
        let next = points.iter().cycle().skip(1);
        let area: f64 = points.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum();
        if area < 0.0 {
            let turned: Vec<DVec2> = points.iter().rev().copied().collect();
            (Self::polygon(&turned), true)
        } else {
            (Self::polygon(points), false)
        }
    }

    /// A rectangle about `center`, its corners rounded to `radius`.
    pub fn rounded_rectangle(center: DVec2, size: DVec2, radius: f64) -> Self {
        let half = size / 2.0 - DVec2::splat(radius);
        // Each corner's arc, from the bottom right round: its center, and
        // which ways it's entered and left.
        let corners = [
            (DVec2::new(1.0, -1.0), -DVec2::Y, DVec2::X),
            (DVec2::new(1.0, 1.0), DVec2::X, DVec2::Y),
            (DVec2::new(-1.0, 1.0), DVec2::Y, -DVec2::X),
            (DVec2::new(-1.0, -1.0), -DVec2::X, -DVec2::Y),
        ];
        let at = |(corner, from, to): (DVec2, DVec2, DVec2)| {
            let middle = center + corner * half;
            (middle, middle + radius * from, middle + radius * to)
        };
        let start = at(corners[0]).1;
        let mut segments = Vec::new();
        for (i, corner) in corners.into_iter().enumerate() {
            let (middle, _, to) = at(corner);
            segments.push(Segment::Arc {
                to,
                center: middle,
                clockwise: false,
            });
            segments.push(Segment::Line {
                to: at(corners[(i + 1) % 4]).1,
            });
        }
        Self {
            regions: vec![Region {
                outline: Outline { start, segments },
                holes: Vec::new(),
            }],
        }
    }

    /// Round, as two arcs.
    pub fn circle(center: DVec2, radius: f64) -> Self {
        let (start, across) = (center + radius * DVec2::X, center - radius * DVec2::X);
        let arc = |to| Segment::Arc {
            to,
            center,
            clockwise: false,
        };
        Self {
            regions: vec![Region {
                outline: Outline {
                    start,
                    segments: vec![arc(across), arc(start)],
                },
                holes: Vec::new(),
            }],
        }
    }

    pub fn on(self, plane: Plane) -> Placed {
        Placed {
            profile: self,
            plane,
        }
    }
}
