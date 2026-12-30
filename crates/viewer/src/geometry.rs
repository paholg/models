//! The exact edges of a piece, and what two picks of a piece measure.

use glam::{DAffine3, DQuat, DVec3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EdgeKind {
    Line,
    Arc {
        center: DVec3,
        radius: f64,
        axis: DVec3,
    },
    Curve,
}

/// An edge between two faces, as the kernel has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub kind: EdgeKind,
    pub ends: [DVec3; 2],
    /// Halfway along it.
    pub middle: DVec3,
    /// Which way it runs there: of length one.
    pub along: DVec3,
    pub length: f64,
}

impl Edge {
    pub fn line(ends: [DVec3; 2]) -> Self {
        let [from, to] = ends;
        Self {
            kind: EdgeKind::Line,
            ends,
            middle: from.midpoint(to),
            along: (to - from).normalize_or_zero(),
            length: from.distance(to),
        }
    }

    pub fn curve(ends: [DVec3; 2], middle: DVec3, along: DVec3, length: f64) -> Self {
        Self {
            kind: EdgeKind::Curve,
            ends,
            middle,
            along,
            length,
        }
    }

    /// An arc's center is square to the way it runs at its middle, and as far
    /// from its middle as from its ends.
    pub fn arc(ends: [DVec3; 2], middle: DVec3, along: DVec3, length: f64) -> Self {
        let curve = Self::curve(ends, middle, along, length);
        let chord = ends[0] - middle;
        let out = chord - along * chord.dot(along);
        let height = out.length();
        if height < 1e-9 {
            return curve;
        }
        let radius = chord.length_squared() / (2.0 * height);
        let out = out / height;
        Self {
            kind: EdgeKind::Arc {
                center: middle + out * radius,
                radius,
                axis: out.cross(along).normalize(),
            },
            ..curve
        }
    }

    /// The point of it nearest to `p`. For a curve that isn't an arc, only
    /// its ends and its middle count.
    pub fn nearest(&self, p: DVec3) -> DVec3 {
        let [from, to] = self.ends;
        match self.kind {
            EdgeKind::Line => {
                let way = to - from;
                let along = (p - from).dot(way) / way.length_squared().max(f64::MIN_POSITIVE);
                return from + way * along.clamp(0.0, 1.0);
            }
            EdgeKind::Arc {
                center,
                radius,
                axis,
            } => {
                let off = p - center;
                let flat = off - axis * off.dot(axis);
                if flat.length() > 1e-9 {
                    let half = self.length / radius / 2.0;
                    if flat.angle_between(self.middle - center) <= half + 1e-6 {
                        return center + flat.normalize() * radius;
                    }
                }
            }
            EdgeKind::Curve => {}
        }
        [from, to, self.middle]
            .into_iter()
            .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
            .unwrap_or(from)
    }

    /// Points along it, to draw it by.
    pub fn points(&self) -> Vec<DVec3> {
        let [from, to] = self.ends;
        let EdgeKind::Arc {
            center,
            radius,
            axis,
        } = self.kind
        else {
            return vec![from, self.middle, to];
        };
        let angle = self.length / radius;
        let steps = (angle / 0.1).ceil().max(8.0) as u32;
        (0..=steps)
            .map(|i| {
                let turn = angle * (f64::from(i) / f64::from(steps) - 0.5);
                center + DQuat::from_axis_angle(axis, turn) * (self.middle - center)
            })
            .collect()
    }

    /// It, moved in a way that keeps lengths.
    pub fn moved(&self, by: &DAffine3) -> Self {
        let kind = match self.kind {
            EdgeKind::Arc {
                center,
                radius,
                axis,
            } => EdgeKind::Arc {
                center: by.transform_point3(center),
                radius,
                axis: by.transform_vector3(axis),
            },
            other => other,
        };
        Self {
            kind,
            ends: self.ends.map(|end| by.transform_point3(end)),
            middle: by.transform_point3(self.middle),
            along: by.transform_vector3(self.along),
            length: self.length,
        }
    }
}

/// What a person pointed at.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub at: DVec3,
    pub kind: PickKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PickKind {
    Point,
    Edge(Edge),
    Face {
        normal: DVec3,
        area: f64,
        flat: bool,
        /// Its triangles' corners, to draw it by.
        corners: Vec<DVec3>,
    },
}

/// A name and a value, to show.
pub type Row = (&'static str, String);

/// A number with at most this many decimals, and no zeros at its end.
fn short(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let text = match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.'),
        false => &text,
    };
    match text {
        "-0" => "0".into(),
        text => text.into(),
    }
}

/// A length.
pub fn mm(value: f64) -> String {
    format!("{} mm", short(value, 3))
}

fn point(p: DVec3) -> String {
    p.to_array().map(|v| short(v, 3)).join(", ")
}

impl Pick {
    /// What it is.
    pub fn rows(&self) -> Vec<Row> {
        match &self.kind {
            PickKind::Point => vec![("Point", point(self.at))],
            PickKind::Face {
                normal, area, flat, ..
            } => {
                let shape = if *flat { "flat" } else { "curved" };
                let mut rows = vec![
                    ("Face", shape.into()),
                    ("Area", format!("{} mm²", short(*area, 2))),
                ];
                if *flat {
                    rows.push(("Normal", point(*normal)));
                }
                rows
            }
            PickKind::Edge(edge) => match edge.kind {
                EdgeKind::Line => vec![("Line", mm(edge.length))],
                EdgeKind::Curve => vec![("Curve", mm(edge.length))],
                EdgeKind::Arc { center, radius, .. } => vec![
                    ("Arc", mm(edge.length)),
                    ("Radius", mm(radius)),
                    ("Diameter", mm(2.0 * radius)),
                    ("Center", point(center)),
                ],
            },
        }
    }

    /// The direction it has, if it has one: a flat face's normal, or a
    /// line's.
    fn direction(&self) -> Option<DVec3> {
        match &self.kind {
            PickKind::Face { normal, flat, .. } => flat.then_some(*normal),
            PickKind::Edge(edge) if edge.kind == EdgeKind::Line => Some(edge.along),
            _ => None,
        }
    }

    /// The point it is measured from: an arc's is its center.
    pub fn place(&self) -> DVec3 {
        match &self.kind {
            PickKind::Edge(Edge {
                kind: EdgeKind::Arc { center, .. },
                ..
            }) => *center,
            _ => self.at,
        }
    }

    fn is_edge(&self) -> bool {
        matches!(self.kind, PickKind::Edge(_))
    }
}

/// What lies between two picks.
#[derive(Debug, Clone, PartialEq)]
pub struct Between {
    /// The distance comes first.
    pub rows: Vec<Row>,
    /// The ends of the line that was measured.
    pub ends: [DVec3; 2],
}

pub fn between(a: &Pick, b: &Pick) -> Between {
    /// Below this, two directions are parallel, in degrees.
    const PARALLEL: f64 = 1e-3;
    let (mut from, mut to) = (a.place(), b.place());
    let mut angle = None;
    if let (Some(u), Some(v)) = (a.direction(), b.direction()) {
        let mut turned = u.dot(v).abs().min(1.0).acos().to_degrees();
        // A face's normal is square to it and a line is along itself, so a
        // line in a plane is at a right angle to the plane's normal.
        if a.is_edge() != b.is_edge() {
            turned = 90.0 - turned;
        }
        angle = Some(turned);
        if turned < PARALLEL && a.is_edge() && b.is_edge() {
            let across = to - from;
            to = from + across - u * across.dot(u);
        }
    }
    if angle.is_none_or(|angle| angle < PARALLEL) {
        let normal = |pick: &Pick| (!pick.is_edge()).then(|| pick.direction()).flatten();
        let face = normal(a)
            .map(|normal| (normal, a.at, to))
            .or_else(|| normal(b).map(|normal| (normal, b.at, from)));
        if let Some((normal, on, other)) = face {
            from = other;
            to = other - normal * (other - on).dot(normal);
        }
    }
    let across = to - from;
    let mut rows = vec![("Distance", mm(across.length()))];
    if let Some(angle) = angle {
        rows.push(("Angle", format!("{}°", short(angle, 3))));
    }
    rows.push(("Δ x, y, z", point(across.abs())));
    Between {
        rows,
        ends: [from, to],
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;

    fn face(at: DVec3, normal: DVec3) -> Pick {
        Pick {
            at,
            kind: PickKind::Face {
                normal,
                area: 1.0,
                flat: true,
                corners: Vec::new(),
            },
        }
    }

    fn line(from: DVec3, to: DVec3) -> Pick {
        let edge = Edge::line([from, to]);
        Pick {
            at: from,
            kind: PickKind::Edge(edge),
        }
    }

    /// Half a circle of radius 2 around (1, 0, 0), over the x axis.
    fn half() -> Edge {
        Edge::arc(
            [DVec3::new(3.0, 0.0, 0.0), DVec3::new(-1.0, 0.0, 0.0)],
            DVec3::new(1.0, 2.0, 0.0),
            DVec3::NEG_X,
            2.0 * PI,
        )
    }

    #[test]
    fn an_arc_has_its_center() {
        let EdgeKind::Arc { center, radius, .. } = half().kind else {
            panic!("it isn't an arc");
        };
        assert!(center.abs_diff_eq(DVec3::X, 1e-9));
        assert!((radius - 2.0).abs() < 1e-9);
        let points = half().points();
        assert!(
            points
                .iter()
                .all(|p| (p.distance(center) - 2.0).abs() < 1e-9)
        );
        let ends = [points[0], points[points.len() - 1]];
        assert!(
            half()
                .ends
                .iter()
                .all(|end| { ends.iter().any(|point| point.abs_diff_eq(*end, 1e-9)) })
        );
    }

    #[test]
    fn the_nearest_point_of_an_arc_is_on_it() {
        let near = half().nearest(DVec3::new(1.0, 5.0, 3.0));
        assert!(near.abs_diff_eq(DVec3::new(1.0, 2.0, 0.0), 1e-9));
        // Under the arc, where it has no points, its end is the nearest.
        let near = half().nearest(DVec3::new(3.5, -1.0, 0.0));
        assert_eq!(near, DVec3::new(3.0, 0.0, 0.0));
    }

    #[test]
    fn parallel_faces_are_measured_square_to_them() {
        let found = between(
            &face(DVec3::ZERO, DVec3::Z),
            &face(DVec3::new(5.0, 6.0, 7.5), DVec3::NEG_Z),
        );
        assert_eq!(found.rows[0], ("Distance", "7.5 mm".into()));
        assert_eq!(found.rows[1], ("Angle", "0°".into()));
    }

    #[test]
    fn faces_that_meet_are_measured_by_their_angle() {
        let found = between(
            &face(DVec3::ZERO, DVec3::Z),
            &face(DVec3::X, DVec3::new(1.0, 0.0, 1.0).normalize()),
        );
        assert_eq!(found.rows[1], ("Angle", "45°".into()));
    }

    #[test]
    fn a_line_over_a_face_is_parallel_to_it() {
        let found = between(
            &line(DVec3::new(0.0, 0.0, 3.0), DVec3::new(9.0, 0.0, 3.0)),
            &face(DVec3::new(20.0, 20.0, 0.0), DVec3::Z),
        );
        assert_eq!(found.rows[0], ("Distance", "3 mm".into()));
        assert_eq!(found.rows[1], ("Angle", "0°".into()));
    }

    #[test]
    fn parallel_lines_are_measured_across() {
        let found = between(
            &line(DVec3::ZERO, DVec3::X),
            &line(DVec3::new(8.0, 4.0, 0.0), DVec3::new(9.0, 4.0, 0.0)),
        );
        assert_eq!(found.rows[0], ("Distance", "4 mm".into()));
    }
}
