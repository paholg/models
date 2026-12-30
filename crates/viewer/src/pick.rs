//! What is at a pixel.

use glam::{DVec2, DVec3, Vec3};

use crate::{Pick, PickKind, Piece, Viewer};

/// How near the pointer a corner or an edge has to be to be picked, in
/// pixels.
const NEAR: f64 = 9.0;

/// What a line from the eye meets first.
pub struct Hit {
    pub piece: usize,
    at: DVec3,
    /// The surface's there, facing out of the piece.
    normal: DVec3,
    /// Which triangle it is, or none where it is the section's cut.
    triangle: Option<usize>,
}

fn triangles(piece: &Piece) -> &[[f32; 9]] {
    piece.shape.positions.as_chunks().0
}

/// A triangle's corners.
fn corners(triangle: &[f32; 9]) -> [DVec3; 3] {
    [0, 3, 6].map(|i| Vec3::from_slice(&triangle[i..]).as_dvec3())
}

/// How far along a line from `from` it meets a triangle.
fn meets(from: DVec3, along: DVec3, [a, b, c]: [DVec3; 3]) -> Option<f64> {
    let (u, v) = (b - a, c - a);
    let across = along.cross(v);
    let det = u.dot(across);
    if det.abs() < 1e-14 {
        return None;
    }
    let off = from - a;
    let s = off.dot(across) / det;
    let turned = off.cross(u);
    let t = along.dot(turned) / det;
    let inside = s >= 0.0 && t >= 0.0 && s + t <= 1.0;
    inside.then(|| v.dot(turned) / det)
}

/// Whether a line comes through a box.
fn through(from: DVec3, along: DVec3, [low, high]: [DVec3; 2]) -> bool {
    let (mut enters, mut leaves) = (f64::MIN, f64::MAX);
    for i in 0..3 {
        if along[i].abs() < 1e-12 {
            if from[i] < low[i] || from[i] > high[i] {
                return false;
            }
            continue;
        }
        let ends = [low[i], high[i]].map(|side| (side - from[i]) / along[i]);
        enters = enters.max(ends[0].min(ends[1]));
        leaves = leaves.min(ends[0].max(ends[1]));
    }
    enters <= leaves + 1e-9
}

impl Viewer {
    /// The piece at a pixel, and where on it.
    pub(crate) fn under(&self, pixel: DVec2) -> Option<Hit> {
        let along = -self.camera.back();
        let from = self.camera.at(pixel, self.size) - along * self.far();
        let plane = self.plane();
        let kept = |at: DVec3| plane.is_none_or(|(normal, by)| normal.dot(at) + by >= 0.0);
        let mut nearest: Option<(f64, usize, usize)> = None;
        for (i, piece) in self.shown() {
            if !through(from, along, piece.seen()) {
                continue;
            }
            let back = piece.world().inverse();
            let (start, way) = (back.transform_point3(from), back.transform_vector3(along));
            for (j, triangle) in triangles(piece).iter().enumerate() {
                let Some(far) = meets(start, way, corners(triangle)) else {
                    continue;
                };
                if nearest.is_none_or(|(best, ..)| far < best) && kept(from + along * far) {
                    nearest = Some((far, i, j));
                }
            }
        }
        let (far, piece, triangle) = nearest?;
        let [a, b, c] = corners(&triangles(&self.pieces[piece])[triangle]);
        let normal = self.pieces[piece]
            .world()
            .transform_vector3((b - a).cross(c - a));
        let normal = normal.normalize_or_zero();
        // A back is only seen through the section: the cut is in front of it.
        if let Some((cut, by)) = plane
            && normal.dot(along) > 0.0
            && cut.dot(along).abs() > 1e-9
        {
            let far = -(cut.dot(from) + by) / cut.dot(along);
            return Some(Hit {
                piece,
                at: from + along * far,
                normal: -cut,
                triangle: None,
            });
        }
        Some(Hit {
            piece,
            at: from + along * far,
            normal,
            triangle: Some(triangle),
        })
    }

    /// A corner, an edge or a face at a pixel, to measure: the smallest that
    /// is near.
    pub(crate) fn pick_at(&self, pixel: DVec2) -> Option<Pick> {
        let hit = self.under(pixel)?;
        let point = |at| Pick {
            at,
            kind: PickKind::Point,
        };
        let Some(triangle) = hit.triangle else {
            return Some(point(hit.at));
        };
        let piece = &self.pieces[hit.piece];
        let world = piece.world();
        let p = world.inverse().transform_point3(hit.at);
        let near = NEAR * self.camera.pixel(self.size);
        let edges = piece.shape.edges.iter().map(|edge| {
            let at = edge.nearest(p);
            (edge, at, at.distance(p))
        });
        let edge = edges
            .filter(|(.., far)| *far < near)
            .min_by(|(.., a), (.., b)| a.total_cmp(b));
        let Some((edge, at, _)) = edge else {
            return Some(self.face(&hit, triangle));
        };
        let edge = edge.moved(&world);
        let corner = edge.ends.iter().find(|end| end.distance(hit.at) < near);
        Some(match corner {
            Some(&corner) => point(corner),
            None => Pick {
                at: world.transform_point3(at),
                kind: PickKind::Edge(edge),
            },
        })
    }

    /// The whole smooth face that a triangle is of.
    fn face(&self, hit: &Hit, triangle: usize) -> Pick {
        let piece = &self.pieces[hit.piece];
        let world = piece.world();
        let face = piece.shape.faces[triangle];
        let (mut area, mut flat) = (0.0, true);
        let mut all = Vec::new();
        for (triangle, _) in triangles(piece)
            .iter()
            .zip(&piece.shape.faces)
            .filter(|(_, f)| **f == face)
        {
            let [a, b, c] = corners(triangle).map(|corner| world.transform_point3(corner));
            let crossed = (b - a).cross(c - a);
            let twice = crossed.length();
            area += twice / 2.0;
            if twice > 1e-9 && crossed.dot(hit.normal) / twice < 1.0 - 1e-7 {
                flat = false;
            }
            all.extend([a, b, c]);
        }
        Pick {
            at: hit.at,
            kind: PickKind::Face {
                normal: hit.normal,
                area,
                flat,
                corners: all,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DAffine3;

    use crate::{Edge, ISO, PickKind, Section, Shape, Tool};

    use super::*;

    /// A cube, its low corner at the origin of where it is drawn.
    fn cube(name: &str, side: f32, at: DVec3) -> Shape {
        let corner = |i: usize| [i & 1, i >> 1 & 1, i >> 2 & 1].map(|bit| bit as f32 * side);
        // Each face's corners, around it as seen from outside.
        let faces = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let mut shape = Shape {
            name: name.into(),
            parent: String::new(),
            color: None,
            opacity: 1.0,
            positions: Vec::new(),
            normals: vec![0.0; 6 * 2 * 9],
            faces: Vec::new(),
            creases: Vec::new(),
            edges: Vec::new(),
            at: DAffine3::from_translation(at),
        };
        for (i, [a, b, c, d]) in faces.into_iter().enumerate() {
            for corners in [[a, b, c], [a, c, d]] {
                shape.positions.extend(corners.into_iter().flat_map(corner));
                shape.faces.push(i as u32);
            }
            for (a, b) in [(a, b), (b, c), (c, d), (d, a)] {
                let end = |i| Vec3::from_array(corner(i)).as_dvec3();
                shape.edges.push(Edge::line([end(a), end(b)]));
            }
        }
        shape
    }

    /// Two cubes with 10 mm between them along x.
    fn cubes() -> Viewer {
        let mut viewer = Viewer::default();
        viewer.size = DVec2::new(800.0, 600.0);
        let cubes = vec![
            cube("left", 10.0, DVec3::ZERO),
            cube("right", 10.0, DVec3::new(20.0, 0.0, 0.0)),
        ];
        viewer.show(cubes, false);
        viewer
    }

    fn click(viewer: &mut Viewer, at: DVec3) {
        let pixel = viewer.camera.pixel_of(at, viewer.size);
        viewer.press(1, pixel, false);
        viewer.release(1, false, true);
    }

    #[test]
    fn a_click_selects_what_is_there() {
        let mut viewer = cubes();
        click(&mut viewer, DVec3::new(25.0, 5.0, 10.0));
        assert!(viewer.is_selected(1) && !viewer.is_selected(0));
        click(&mut viewer, DVec3::new(15.0, 5.0, 40.0));
        assert!(!viewer.has_selected());
    }

    #[test]
    fn two_faces_are_measured() {
        let mut viewer = cubes();
        viewer.use_tool(Tool::Measure);
        viewer.fit(Some(DVec3::X), false);
        click(&mut viewer, DVec3::new(30.0, 5.0, 5.0));
        assert_eq!(viewer.measured()[1], ("Area", "100 mm²".into()));
        viewer.fit(Some(DVec3::NEG_X), false);
        click(&mut viewer, DVec3::new(0.0, 5.0, 5.0));
        assert_eq!(viewer.measured()[0], ("Distance", "30 mm".into()));
    }

    #[test]
    fn corners_come_before_edges_and_edges_before_faces() {
        let viewer = cubes();
        let pick = |at: DVec3| {
            let pixel = viewer.camera.pixel_of(at, viewer.size);
            viewer.pick_at(pixel).unwrap().kind
        };
        // From the iso view, the left, front and top faces are seen.
        assert_eq!(pick(DVec3::new(0.05, 0.05, 9.95)), PickKind::Point);
        assert!(matches!(
            pick(DVec3::new(5.0, 0.05, 10.0)),
            PickKind::Edge(_)
        ));
        assert!(matches!(
            pick(DVec3::new(5.0, 5.0, 10.0)),
            PickKind::Face { .. }
        ));
    }

    #[test]
    fn what_the_section_takes_away_is_not_there() {
        let mut viewer = cubes();
        viewer.fit(Some(DVec3::X), false);
        let middle = viewer.size / 2.0;
        assert_eq!(viewer.under(middle).unwrap().piece, 1);
        viewer.set_section(Section {
            on: true,
            axis: 0,
            at: 5.0 / 30.0,
            flip: false,
        });
        // Its nearer side went, and its cut is there rather than its inside.
        let hit = viewer.under(middle).unwrap();
        assert_eq!(hit.piece, 0);
        assert!(hit.triangle.is_none());
        assert!((hit.at.x - 5.0).abs() < 1e-3, "{}", hit.at);
        assert!(hit.normal.abs_diff_eq(DVec3::X, 1e-9));
    }

    #[test]
    fn a_piece_that_is_moved_stays_so_when_it_is_drawn_again() {
        let mut viewer = cubes();
        viewer.fit(Some(ISO), false);
        viewer.select(&[1], false);
        viewer.use_tool(Tool::Move);
        // Up by the handle over the pieces' middle.
        let middle = viewer.handles_at().unwrap();
        let handle = (10..120)
            .map(|up| middle - DVec2::new(0.0, f64::from(up)))
            .find(|&at| {
                viewer.motion(1, at);
                viewer.press(1, at, false);
                let on = viewer.held_handles();
                viewer.release(1, false, false);
                on
            })
            .expect("there is a handle over the middle");
        viewer.press(1, handle, false);
        viewer.motion(1, handle - DVec2::new(0.0, 60.0));
        viewer.release(1, false, true);
        let (name, by, turned) = viewer.moved().unwrap();
        assert_eq!(name, "right");
        assert!(by.z > 1.0 && by.x.abs() < 1e-6 && by.y.abs() < 1e-6, "{by}");
        assert!(turned.abs() < 1e-6);
        assert!(viewer.pieces()[0].is_home());
        let other = vec![
            cube("left", 10.0, DVec3::ZERO),
            cube("right", 14.0, DVec3::new(20.0, 0.0, 0.0)),
        ];
        viewer.show(other, true);
        assert!(viewer.moved().unwrap().1.abs_diff_eq(by, 1e-9));
        viewer.reset();
        assert!(viewer.moved().is_none());
    }

    #[test]
    fn exploding_moves_pieces_apart_and_back() {
        let mut viewer = cubes();
        viewer.explode(1.0);
        assert_eq!(viewer.pieces()[1].seen()[0].x, 30.0);
        assert_eq!(viewer.pieces()[0].seen()[0].x, -10.0);
        viewer.explode(0.0);
        assert_eq!(viewer.pieces()[1].seen(), viewer.pieces()[1].bounds);
    }
}
