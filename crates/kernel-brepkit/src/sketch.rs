//! Profiles into brepkit's faces: lines as lines, arcs as circles, Béziers as
//! NURBS curves, none of them sampled.

use brepkit_math::curves::Circle3D;
use brepkit_math::nurbs::curve::NurbsCurve;
use brepkit_math::vec::{Point3, Vec3};
use brepkit_topology::builder::make_planar_face_from_wire;
use brepkit_topology::edge::{Edge, EdgeCurve};
use brepkit_topology::vertex::Vertex;
use brepkit_topology::wire::{OrientedEdge, Wire};
use brepkit_topology::{FaceId, Topology, WireId};
use generator::{Outline, Plane, Region, Segment};
use std::f64::consts::TAU;

use glam::{DVec2, DVec3};

/// Closer than this, two points of a profile are one.
pub const NEAR: f64 = 1e-7;

pub fn point(p: DVec3) -> Point3 {
    Point3::new(p.x, p.y, p.z)
}

pub fn vector(v: DVec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// A plane's normal, or why it has none: an arc is a circle, and a profile
/// its own size, only on axes of length one at right angles.
pub fn normal(plane: &Plane) -> Result<DVec3, String> {
    let square = plane.x.dot(plane.y).abs() < 1e-9;
    let unit = |v: DVec3| (v.length() - 1.0).abs() < 1e-9;
    if square && unit(plane.x) && unit(plane.y) {
        Ok(plane.normal())
    } else {
        Err("its plane's x and y aren't unit vectors at right angles".into())
    }
}

/// A region's face on a plane.
pub fn face(topo: &mut Topology, region: &Region, plane: &Plane) -> Result<FaceId, String> {
    let outer = wire(topo, &region.outline, plane, false)?;
    let face = make_planar_face_from_wire(topo, outer).map_err(|e| e.to_string())?;
    for hole in &region.holes {
        // Clockwise, the way a face runs round its holes.
        let hole = wire(topo, hole, plane, true)?;
        let face = topo.face_mut(face).map_err(|e| e.to_string())?;
        face.inner_wires_mut().push(hole);
    }
    Ok(face)
}

/// An outline's corners on a plane, or why it has others than corners.
pub fn corners(outline: &Outline, plane: &Plane) -> Result<Vec<Point3>, String> {
    let mut points = vec![outline.start];
    for segment in &outline.segments {
        let Segment::Line { to } = *segment else {
            return Err("a section has a side that isn't straight".into());
        };
        points.push(to);
    }
    let closes = points.pop().is_some_and(|end| near(end, outline.start));
    if !closes {
        return Err("an outline doesn't end where it starts".into());
    }
    Ok(points.into_iter().map(|p| point(plane.at(p))).collect())
}

/// Which of an outline's sides are arcs, in order, as its wire has them; or
/// why it has others than lines and arcs.
pub fn arcs(outline: &Outline) -> Result<Vec<bool>, String> {
    tidied(outline)
        .iter()
        .map(|(_, segment)| match segment {
            Segment::Line { .. } => Ok(false),
            Segment::Arc { .. } => Ok(true),
            _ => Err("a section has a side that's neither straight nor an arc".to_string()),
        })
        .collect()
}

/// Whether two regions of a profile, which don't overlap, may touch: by
/// their corners and the middles of their sides, each against the other's
/// sides. Regions with a Bézier are taken to, if their boxes do.
pub fn touching(a: &Region, b: &Region) -> bool {
    let outlines = |region: &'_ Region| -> Vec<(DVec2, Segment)> {
        let all = std::iter::once(&region.outline).chain(&region.holes);
        all.flat_map(tidied).collect()
    };
    let (a, b) = (outlines(a), outlines(b));
    let bounds = |sides: &[(DVec2, Segment)]| {
        // A side reaches no further than its ends, or, an arc, than its
        // circle.
        let mut lo = DVec2::splat(f64::MAX);
        let mut hi = DVec2::splat(f64::MIN);
        for &(from, segment) in sides {
            let (low, high) = match segment {
                Segment::Arc { center, .. } => {
                    let r = DVec2::splat(from.distance(center));
                    (center - r, center + r)
                }
                Segment::Quadratic { control, to } => {
                    (from.min(control).min(to), from.max(control).max(to))
                }
                Segment::Cubic { control, to } => (
                    from.min(control[0]).min(control[1]).min(to),
                    from.max(control[0]).max(control[1]).max(to),
                ),
                Segment::Line { to } => (from.min(to), from.max(to)),
            };
            lo = lo.min(low);
            hi = hi.max(high);
        }
        (lo, hi)
    };
    let ((alo, ahi), (blo, bhi)) = (bounds(&a), bounds(&b));
    let reach = DVec2::splat(TOUCH);
    if (alo - reach).cmpgt(bhi).any() || (blo - reach).cmpgt(ahi).any() {
        return false;
    }
    let curved = |sides: &[(DVec2, Segment)]| {
        let bezier = |s: &Segment| matches!(s, Segment::Quadratic { .. } | Segment::Cubic { .. });
        sides.iter().any(|(_, s)| bezier(s))
    };
    if curved(&a) || curved(&b) {
        return true;
    }
    // How far a point is from a line or an arc.
    let from_side = |p: DVec2, (from, segment): (DVec2, Segment)| match segment {
        Segment::Arc {
            to,
            center,
            clockwise,
        } => {
            let (start, until) = if clockwise { (to, from) } else { (from, to) };
            let (s, u, v) = (start - center, until - center, p - center);
            let turn = |a: DVec2, b: DVec2| a.perp_dot(b).atan2(a.dot(b)).rem_euclid(TAU);
            let whole = near(from, to);
            if whole || turn(s, v) <= turn(s, u) {
                (v.length() - s.length()).abs()
            } else {
                p.distance(from).min(p.distance(to))
            }
        }
        _ => {
            let to = end(&segment);
            let along = to - from;
            let t = ((p - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            p.distance(from + t * along)
        }
    };
    // A side's start and its middle.
    let samples = |&(from, segment): &(DVec2, Segment)| -> [DVec2; 2] {
        let middle = match segment {
            Segment::Arc {
                to,
                center,
                clockwise,
            } => {
                let (s, u) = (from - center, to - center);
                let mut sweep = s.perp_dot(u).atan2(s.dot(u)).rem_euclid(TAU);
                if near(from, to) {
                    sweep = TAU;
                }
                if clockwise {
                    sweep -= TAU;
                }
                center + DVec2::from_angle(sweep / 2.0).rotate(s)
            }
            _ => from.midpoint(end(&segment)),
        };
        [from, middle]
    };
    let meets = |points: &[(DVec2, Segment)], sides: &[(DVec2, Segment)]| {
        points
            .iter()
            .flat_map(samples)
            .any(|p| sides.iter().any(|&side| from_side(p, side) < TOUCH))
    };
    meets(&a, &b) || meets(&b, &a)
}

/// Nearer than this, two regions touch.
const TOUCH: f64 = 1e-6;

fn near(a: DVec2, b: DVec2) -> bool {
    a.distance(b) < NEAR
}

/// Arcs that run on from each other round one circle, as one arc, and no
/// lines without length: so that a circle drawn as several arcs has one
/// edge, and extrudes to one face.
fn tidied(outline: &Outline) -> Vec<(DVec2, Segment)> {
    let mut tidy: Vec<(DVec2, Segment)> = Vec::new();
    let mut from = outline.start;
    for &segment in &outline.segments {
        let to = end(&segment);
        if let Segment::Line { .. } = segment
            && near(from, to)
        {
            continue;
        }
        let last = tidy.last_mut();
        if let (
            Some((
                start,
                Segment::Arc {
                    to,
                    center,
                    clockwise,
                },
            )),
            Segment::Arc {
                to: next,
                center: c,
                clockwise: cw,
            },
        ) = (last, segment)
            && near(*center, c)
            && *clockwise == cw
            && !near(*start, *to)
        {
            *to = next;
        } else {
            tidy.push((from, segment));
        }
        from = to;
    }
    tidy
}

fn end(segment: &Segment) -> DVec2 {
    match *segment {
        Segment::Line { to }
        | Segment::Arc { to, .. }
        | Segment::Quadratic { to, .. }
        | Segment::Cubic { to, .. } => to,
    }
}

/// An outline as a closed wire, counter-clockwise about the plane's normal,
/// or clockwise if `reversed`.
fn wire(
    topo: &mut Topology,
    outline: &Outline,
    plane: &Plane,
    reversed: bool,
) -> Result<WireId, String> {
    let segments = tidied(outline);
    let (Some(first), Some(last)) = (segments.first(), segments.last()) else {
        return Err("an outline has no length".into());
    };
    if !near(first.0, outline.start) || !near(end(&last.1), outline.start) {
        return Err("an outline doesn't end where it starts".into());
    }
    let normal = normal(plane)?;
    let vertices: Vec<_> = segments
        .iter()
        .map(|&(from, _)| topo.add_vertex(Vertex::new(point(plane.at(from)), NEAR)))
        .collect();
    let mut edges = Vec::new();
    for (i, &(from, segment)) in segments.iter().enumerate() {
        let at = |p: DVec2| point(plane.at(p));
        let curve = match segment {
            Segment::Line { .. } => EdgeCurve::Line,
            Segment::Arc {
                to,
                center,
                clockwise,
            } => {
                let radius = from.distance(center);
                if (to.distance(center) - radius).abs() > NEAR {
                    return Err("an arc's ends aren't as far from its center".into());
                }
                // Circles run counter-clockwise about their normals, from
                // where the reference direction points when they're whole.
                let about = if clockwise { -normal } else { normal };
                let toward = plane.at(from) - plane.at(center);
                Circle3D::new_with_ref(at(center), vector(about), radius, vector(toward))
                    .map(EdgeCurve::Circle)
                    .map_err(|e| e.to_string())?
            }
            Segment::Quadratic { control, to } => bezier(&[from, control, to].map(at))?,
            Segment::Cubic { control, to } => bezier(&[from, control[0], control[1], to].map(at))?,
        };
        let next = vertices[(i + 1) % vertices.len()];
        let edge = topo.add_edge(Edge::new(vertices[i], next, curve));
        edges.push(OrientedEdge::new(edge, !reversed));
    }
    if reversed {
        edges.reverse();
    }
    let wire = Wire::new(edges, true).map_err(|e| e.to_string())?;
    Ok(topo.add_wire(wire))
}

/// A Bézier curve through these control points, as the NURBS curve it is.
fn bezier(points: &[Point3]) -> Result<EdgeCurve, String> {
    let n = points.len();
    let knots = [vec![0.0; n], vec![1.0; n]].concat();
    NurbsCurve::new(n - 1, knots, points.to_vec(), vec![1.0; n])
        .map(EdgeCurve::NurbsCurve)
        .map_err(|e| e.to_string())
}
