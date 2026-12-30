//! Pieces as triangles and lines, for a front-end that draws them itself.
//!
//! The triangles come with what a viewer needs to look at them closely: a
//! normal for each corner, which smooth face each triangle is of, the lines
//! where the surface turns, and the exact edges, to measure.

use std::collections::HashMap;

use glam::DVec3;

use crate::shots::creases;
use crate::step::rgb;
use crate::{Draw, Edge, Failed, Kept, Mesh, Piece, Placement, Solid};

/// How near its solid a mesh is, in mm.
const MESHED_WITHIN: f64 = 0.02;
/// Two triangles that turn by more than this, in degrees, are of two faces.
const CREASE: f64 = 25.0;

/// An object or a view, to draw.
#[derive(Debug, Clone)]
pub struct Scene {
    pub name: String,
    pub shapes: Vec<Shape>,
}

/// One piece, to draw.
#[derive(Debug, Clone)]
pub struct Shape {
    pub name: String,
    /// Red, green and blue, each from 0 to 1: none for a filament's own.
    pub color: Option<[f64; 3]>,
    pub parent: String,
    /// Three numbers a corner, three corners a triangle: no corner is shared.
    pub positions: Vec<f32>,
    /// The surface's normal at each of those corners.
    pub normals: Vec<f32>,
    /// Which smooth face each triangle is of.
    pub faces: Vec<u32>,
    /// The ends of each line where the surface turns sharply.
    pub creases: Vec<f32>,
    /// The kernel's own edges.
    pub edges: Vec<Edge>,
    /// From where the piece is drawn to where it sits when assembled, and to
    /// where it is printed. The rest of a shape is where it is drawn.
    pub at: Placement,
    pub place: Placement,
}

/// Finds the group that `i` is in, and shortens the way there.
fn group(of: &mut [u32], mut i: u32) -> u32 {
    while of[i as usize] != i {
        of[i as usize] = of[of[i as usize] as usize];
        i = of[i as usize];
    }
    i
}

/// Each triangle's smooth face, and the normal at each of its corners: the
/// mean of the triangles of its own face that meet there, by their areas.
fn smooth(mesh: &Mesh) -> (Vec<u32>, Vec<DVec3>) {
    let at = |i: u32| mesh.points[i as usize];
    let crossed: Vec<DVec3> = mesh
        .triangles
        .iter()
        .map(|&[a, b, c]| (at(b) - at(a)).cross(at(c) - at(a)))
        .collect();
    // Corners at one place are one, whatever the mesh calls them.
    let mut places: HashMap<[i64; 3], u32> = HashMap::new();
    let welded: Vec<u32> = mesh
        .points
        .iter()
        .map(|p| {
            let next = places.len() as u32;
            let key = (*p * 1e4).round().to_array().map(|v| v as i64);
            *places.entry(key).or_insert(next)
        })
        .collect();
    let turn = CREASE.to_radians().cos();
    let mut of: Vec<u32> = (0..mesh.triangles.len() as u32).collect();
    let mut sides: HashMap<(u32, u32), u32> = HashMap::new();
    for (i, &[a, b, c]) in mesh.triangles.iter().enumerate() {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let (p, q) = (welded[from as usize], welded[to as usize]);
            let Some(&other) = sides.get(&(p.min(q), p.max(q))) else {
                sides.insert((p.min(q), p.max(q)), i as u32);
                continue;
            };
            let (m, n) = (
                crossed[i].normalize_or_zero(),
                crossed[other as usize].normalize_or_zero(),
            );
            if m.dot(n) >= turn {
                let (x, y) = (group(&mut of, i as u32), group(&mut of, other));
                of[x.max(y) as usize] = x.min(y);
            }
        }
    }
    let faces: Vec<u32> = (0..of.len() as u32).map(|i| group(&mut of, i)).collect();
    let mut sums: HashMap<(u32, u32), DVec3> = HashMap::new();
    for (i, triangle) in mesh.triangles.iter().enumerate() {
        for &corner in triangle {
            *sums.entry((faces[i], welded[corner as usize])).or_default() += crossed[i];
        }
    }
    let normals = mesh.triangles.iter().enumerate().flat_map(|(i, triangle)| {
        let sums = &sums;
        let face = faces[i];
        triangle
            .map(|corner| sums[&(face, welded[corner as usize])].normalize_or_zero())
            .into_iter()
    });
    let normals = normals.collect();
    (faces, normals)
}

fn flat(points: impl IntoIterator<Item = DVec3>) -> Vec<f32> {
    points
        .into_iter()
        .flat_map(|p| p.to_array().map(|v| v as f32))
        .collect()
}

fn shape(solid: &Solid, name: &str, color: &str, parent: &str) -> Result<Shape, Failed> {
    let mesh = solid.mesh(MESHED_WITHIN)?;
    let (faces, normals) = smooth(&mesh);
    Ok(Shape {
        name: name.to_string(),
        color: rgb(color),
        parent: parent.to_string(),
        positions: flat(
            mesh.triangles
                .iter()
                .flatten()
                .map(|&i| mesh.points[i as usize]),
        ),
        normals: flat(normals),
        faces,
        creases: flat(creases(&mesh).into_iter().flatten()),
        edges: solid.edges()?,
        at: Placement::IDENTITY,
        place: Placement::IDENTITY,
    })
}

impl Scene {
    pub(crate) fn of(name: &str, pieces: &[Piece]) -> Result<Self, Failed> {
        let shapes = pieces.iter().map(|piece| {
            Ok(Shape {
                at: piece.at,
                place: piece.place,
                ..shape(&piece.solid, &piece.name, &piece.color, &piece.parent)?
            })
        });
        Ok(Self {
            name: name.to_string(),
            shapes: shapes.collect::<Result<_, _>>()?,
        })
    }
}

/// What a kept solid looks like: where it sits, as it was kept.
pub fn kept_shape(draw: &Draw, kept: &Kept) -> Result<Shape, Failed> {
    shape(
        &draw.load(&kept.dump)?,
        &kept.name,
        &kept.color,
        &kept.parent,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit cube of eight shared corners.
    fn cube() -> Mesh {
        let points = (0..8)
            .map(|i| DVec3::new((i & 1) as f64, (i >> 1 & 1) as f64, (i >> 2) as f64))
            .collect();
        let quads = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let triangles = quads
            .iter()
            .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
            .collect();
        Mesh { points, triangles }
    }

    #[test]
    fn a_cube_has_six_flat_faces() {
        let mesh = cube();
        assert!((mesh.volume() - 1.0).abs() < 1e-12);
        let (faces, normals) = smooth(&mesh);
        let mut each = faces.clone();
        each.sort_unstable();
        each.dedup();
        assert_eq!(each.len(), 6);
        assert_eq!(normals.len(), 36);
        // Each normal is along one axis: none is rounded over an edge.
        assert!(
            normals
                .iter()
                .all(|n| (n.abs().max_element() - 1.0).abs() < 1e-12)
        );
    }
}
