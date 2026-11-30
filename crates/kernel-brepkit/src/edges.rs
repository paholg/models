//! A solid's edges, as projects pick them.

use std::collections::HashMap;

use brepkit_math::vec::{Point3, Vec3};
use brepkit_operations::measure::{edge_length, face_area};
use brepkit_topology::edge::EdgeCurve;
use brepkit_topology::explorer::{solid_edges, solid_faces};
use brepkit_topology::face::FaceSurface;
use brepkit_topology::{FaceId, SolidId, Topology};
use generator::{Edge, EdgeId, EdgeKind, Face};
use glam::DVec3;

/// Faces whose normals are this near parallel meet smoothly: the sine of
/// about a tenth of a degree.
const SMOOTH: f64 = 2e-3;

/// A face's use of an edge: whether its wire runs the edge's own way.
type Use = (FaceId, bool);

pub fn of(topo: &Topology, solid: SolidId) -> Result<Vec<Edge>, String> {
    let mut uses: HashMap<usize, Vec<Use>> = HashMap::new();
    for face in solid_faces(topo, solid).map_err(|e| e.to_string())? {
        let data = topo.face(face).map_err(|e| e.to_string())?;
        for &wire in std::iter::once(&data.outer_wire()).chain(data.inner_wires()) {
            for edge in topo.wire(wire).map_err(|e| e.to_string())?.edges() {
                let used = (face, edge.is_forward());
                uses.entry(edge.edge().index()).or_default().push(used);
            }
        }
    }
    let mut edges = Vec::new();
    for id in solid_edges(topo, solid).map_err(|e| e.to_string())? {
        let edge = topo.edge(id).map_err(|e| e.to_string())?;
        let start = topo.vertex(edge.start()).map_err(|e| e.to_string())?;
        let end = topo.vertex(edge.end()).map_err(|e| e.to_string())?;
        let (start, end) = (start.point(), end.point());
        let curve = edge.curve();
        let kind = match curve {
            EdgeCurve::Circle(_) => EdgeKind::Arc,
            _ if curve.is_straight_between(start, end, 1e-9) => EdgeKind::Line,
            _ => EdgeKind::Other,
        };
        // Halfway along, and which way it runs there.
        let (from, to) = curve.domain_with_endpoints(start, end);
        let middle = f64::midpoint(from, to);
        let at = curve.evaluate_with_endpoints(middle, start, end);
        let mut along = curve.tangent_with_endpoints(middle, start, end);
        if to < from {
            along = -along;
        }
        let (convex, turn) = match uses.get(&id.index()).map(Vec::as_slice) {
            Some(&[a, b]) => convex(topo, at, along, a, b)?,
            _ => return Err(format!("edge {} isn't between two faces", id.index())),
        };
        edges.push(Edge {
            id: EdgeId(id.index() as u64),
            kind,
            ends: [start, end].map(|p| DVec3::new(p.x(), p.y(), p.z())),
            middle: DVec3::new(at.x(), at.y(), at.z()),
            along: DVec3::new(along.x(), along.y(), along.z()).normalize_or_zero(),
            length: edge_length(topo, id).map_err(|e| e.to_string())?,
            convex,
            turn,
        });
    }
    Ok(edges)
}

/// A face's normal at a point of it, out of the solid, and whether that's
/// its surface's own.
fn outward(topo: &Topology, face: FaceId, at: Point3) -> Result<(Vec3, bool), String> {
    let face = topo.face(face).map_err(|e| e.to_string())?;
    let surface = face.surface();
    let normal = match surface {
        FaceSurface::Plane { normal, .. } => *normal,
        _ => {
            let (u, v) = surface
                .project_point(at)
                .ok_or("an edge's point isn't found on its face")?;
            surface.normal(u, v)
        }
    };
    let own = !face.is_reversed();
    Ok((if own { normal } else { -normal }, own))
}

/// Whether two faces meet in a ridge at a point of the edge between them,
/// which runs `along` there. A face's wire keeps the face on its left, seen
/// from where its surface's own normal points: so the first face lies to one
/// side of the edge, and it's a ridge if the second's normal leans away from
/// there. Both faces are asked, and must agree. And how far their normals
/// turn across it, in degrees.
fn convex(
    topo: &Topology,
    at: Point3,
    along: Vec3,
    a: Use,
    b: Use,
) -> Result<(Option<bool>, f64), String> {
    let (normal_a, own_a) = outward(topo, a.0, at)?;
    let (normal_b, own_b) = outward(topo, b.0, at)?;
    let turn = normal_a.dot(normal_b).clamp(-1.0, 1.0).acos().to_degrees();
    if normal_a.cross(normal_b).length() < SMOOTH {
        return Ok((None, turn));
    }
    let ridge = |(_, forward): Use, normal: Vec3, own: bool, other: Vec3| {
        let runs = if forward == own { along } else { -along };
        normal.cross(runs).dot(other) < 0.0
    };
    let by_a = ridge(a, normal_a, own_a, normal_b);
    let by_b = ridge(b, normal_b, own_b, normal_a);
    if by_a != by_b {
        return Err("an edge's faces don't agree on which way it bends".into());
    }
    Ok((Some(by_a), turn))
}

/// The area of a wall: a face between two straight lines and two curves,
/// as an extruded curve's is, or a chamfered arc's. Across times along,
/// where measuring it takes brepkit up to a fifth of a second, and text has
/// a thousand. That's so of a cone's between two of its circles, and of any
/// surface's whose lines are alike and square to its curves: none for any
/// other face.
fn wall(topo: &Topology, face: FaceId) -> Result<Option<f64>, String> {
    let data = topo.face(face).map_err(|e| e.to_string())?;
    let wire = topo.wire(data.outer_wire()).map_err(|e| e.to_string())?;
    let flat = matches!(data.surface(), FaceSurface::Plane { .. });
    if flat || !data.inner_wires().is_empty() || wire.edges().len() != 4 {
        return Ok(None);
    }
    let cone = matches!(data.surface(), FaceSurface::Cone(_));
    // Each side: whether it's straight, its length, from end to end, and
    // from its start to halfway along.
    let mut sides = Vec::new();
    for edge in wire.edges() {
        let id = edge.edge();
        let edge = topo.edge(id).map_err(|e| e.to_string())?;
        let start = topo.vertex(edge.start()).map_err(|e| e.to_string())?;
        let end = topo.vertex(edge.end()).map_err(|e| e.to_string())?;
        let (start, end) = (start.point(), end.point());
        let curve = edge.curve();
        let straight = curve.is_straight_between(start, end, 1e-9);
        if cone && !straight && !matches!(curve, EdgeCurve::Circle(_)) {
            return Ok(None);
        }
        let (from, to) = curve.domain_with_endpoints(start, end);
        let middle = curve.evaluate_with_endpoints(f64::midpoint(from, to), start, end);
        let length = edge_length(topo, id).map_err(|e| e.to_string())?;
        sides.push((straight, length, end - start, middle - start));
    }
    let lines = match sides.iter().map(|s| s.0).collect::<Vec<_>>()[..] {
        [true, false, true, false] => [0, 2],
        [false, true, false, true] => [1, 3],
        _ => return Ok(None),
    };
    let curves = lines.map(|i| (i + 1) % 4);
    let across = |of: [usize; 2]| f64::midpoint(sides[of[0]].1, sides[of[1]].1);
    if !cone {
        // Its lines the same, whichever way each runs; and its curves
        // square to them, end to end and halfway.
        let (a, b) = (sides[lines[0]].2, sides[lines[1]].2);
        let high = a.length();
        let near = |d: f64| d.abs() < 1e-9 * high.max(1.0);
        let square = |i: usize| near(sides[i].2.dot(a) / high) && near(sides[i].3.dot(a) / high);
        let alike = near((a + b).length()) || near((a - b).length());
        if !alike || !curves.into_iter().all(square) {
            return Ok(None);
        }
    }
    Ok(Some(across(lines) * across(curves)))
}

/// A solid's faces, as an audit looks them over.
pub fn faces(topo: &Topology, solid: SolidId, within: f64) -> Result<Vec<Face>, String> {
    let mut faces = Vec::new();
    for face in solid_faces(topo, solid).map_err(|e| e.to_string())? {
        let data = topo.face(face).map_err(|e| e.to_string())?;
        let mut corners = Vec::new();
        for edge in topo
            .wire(data.outer_wire())
            .map_err(|e| e.to_string())?
            .edges()
        {
            let edge = topo.edge(edge.edge()).map_err(|e| e.to_string())?;
            let p = topo
                .vertex(edge.start())
                .map_err(|e| e.to_string())?
                .point();
            corners.push(DVec3::new(p.x(), p.y(), p.z()));
        }
        let Some(low) = corners.iter().copied().reduce(DVec3::min) else {
            return Err("a face has no edges".into());
        };
        let high = corners.iter().copied().fold(low, DVec3::max);
        let area = match wall(topo, face)? {
            Some(area) => area,
            None => face_area(topo, face, within).map_err(|e| e.to_string())?,
        };
        faces.push(Face {
            area,
            at: corners.iter().sum::<DVec3>() / corners.len() as f64,
            bounds: [low, high],
        });
    }
    Ok(faces)
}
