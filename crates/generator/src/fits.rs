//! How an object's pieces go together, and how they print: what's measured,
//! for whoever designed it to read. Nothing here is right or wrong.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::OnceLock;

use glam::DVec3;
use rayon::prelude::*;

use crate::{Draw, Failed, Piece, Side, Solid};

/// Pieces further apart than this aren't each other's fit.
const REACH: f64 = 1.0;
/// Nearer than this, two pieces touch.
const TOUCH: f64 = 1e-6;
/// Further into another than this, a point of a piece is in it.
const IN: f64 = 1e-4;
/// How near a piece its mesh keeps, to tell how it prints by.
const MESHED_WITHIN: f64 = 0.02;
/// What faces down is asked about in bits no bigger than this, in mm²:
/// whether another piece is under each.
const BIT: f64 = 0.05;
/// A face that leans further from upright than this, in degrees, overhangs.
const OVERHANG: f64 = 45.0;
/// How much further a face leans before it's taken to: a chamfer of 45
/// degrees round a curve is meshed in flats that lean a little either way
/// of it.
const SLACK: f64 = 2.0;

/// Two pieces of a view that nearly meet, or that are in each other.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub view: String,
    /// The pieces' names.
    pub pieces: [String; 2],
    /// How far apart they are at their nearest: nothing, if they overlap.
    pub gap: f64,
    /// Whether one is in the other: where crush ribs bite, say.
    pub overlap: bool,
    /// Where they're nearest.
    pub at: DVec3,
}

/// How a piece prints, as it's placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Printed {
    pub object: String,
    pub piece: String,
    /// How much of it is on the bed, in mm².
    pub bed: f64,
    /// How much of it faces down, leaning by more than 45 degrees, off the
    /// bed and over nothing of the object's: in mm².
    pub overhang: f64,
}

/// The fits between a view's pieces, as they sit: each pair within a
/// millimeter of each other that doesn't just touch.
///
/// Each pair is measured on a thread of its own, as far as there are
/// threads, in a kernel of that thread's from `fresh`, which the two are
/// read into.
pub(crate) fn fits(
    view: &str,
    pieces: &[Piece],
    fresh: &(dyn Fn() -> Draw + Sync),
) -> Result<Vec<Fit>, Failed> {
    let sitting: Vec<Solid> = pieces
        .iter()
        .map(|piece| piece.solid.placed(&piece.at))
        .collect::<Result<_, _>>()?;
    let bounds: Vec<[DVec3; 2]> = sitting
        .iter()
        .map(Solid::bounds)
        .collect::<Result<_, _>>()?;
    // Those near enough to look at.
    let reach = DVec3::splat(REACH);
    let near = |&(i, j): &(usize, usize)| {
        let ([alo, ahi], [blo, bhi]) = (bounds[j], bounds[i]);
        !((alo - reach).cmpgt(bhi).any() || (blo - reach).cmpgt(ahi).any())
    };
    let pairs: Vec<(usize, usize)> = (0..sitting.len())
        .flat_map(|i| (0..i).map(move |j| (i, j)))
        .filter(near)
        .collect();
    // Each of them as another kernel reads it, dumped once, when first
    // wanted.
    let dumps: Vec<OnceLock<Result<Vec<u8>, Failed>>> =
        sitting.iter().map(|_| OnceLock::new()).collect();
    // A thread's kernel, and what's in it so far: each with its edges'
    // ends and middles.
    type Read = HashMap<usize, (Solid, Vec<DVec3>)>;
    let read = |(draw, had): &mut (Draw, Read), i: usize| -> Result<(), Failed> {
        if let Entry::Vacant(slot) = had.entry(i) {
            let dump = dumps[i].get_or_init(|| sitting[i].dump());
            let solid = draw.load(dump.as_ref().map_err(Clone::clone)?)?;
            let edges = solid.edges()?;
            let points = edges.iter().flat_map(|e| [e.ends[0], e.middle]).collect();
            slot.insert((solid, points));
        }
        Ok(())
    };
    let fit = |own: &mut (Draw, Read), &(i, j): &(usize, usize)| -> Result<Option<Fit>, Failed> {
        read(own, i)?;
        read(own, j)?;
        let (a, b) = (&own.1[&i], &own.1[&j]);
        // Whether a piece has an edge's end or middle in another.
        let within = |a: &(Solid, Vec<DVec3>), b: &(Solid, Vec<DVec3>)| {
            Ok::<_, Failed>(b.0.sides(&a.1, IN)?.contains(&Side::Inside))
        };
        // One may be right inside the other, and so far from its faces.
        // And a point may be taken for inside a solid it's beside, where
        // what it's sighted along runs through the solid's edges, as it
        // does in one of many flats: so what's found is made sure of, by
        // what the two share.
        let overlap = (within(a, b)? || within(b, a)?)
            && match a.0.common(&b.0) {
                Err(failed) => !failed.left_nothing(),
                Ok(_) => true,
            };
        let (gap, [at, _]) = b.0.apart(&a.0)?;
        Ok((overlap || (gap > TOUCH && gap < REACH)).then(|| Fit {
            view: view.to_string(),
            pieces: [pieces[j].name.clone(), pieces[i].name.clone()],
            gap: if overlap { 0.0 } else { gap },
            overlap,
            at,
        }))
    };
    // In the pairs' order, however they're done.
    let found: Vec<Option<Fit>> = pairs
        .par_iter()
        .map_init(|| (fresh(), Read::new()), fit)
        .collect::<Result<_, _>>()?;
    Ok(found.into_iter().flatten().collect())
}

/// How each of an object's pieces prints, as they're placed.
pub(crate) fn printed(object: &str, pieces: &[Piece]) -> Result<Vec<Printed>, Failed> {
    let placed: Vec<Solid> = pieces
        .iter()
        .map(|piece| piece.solid.placed(&piece.place))
        .collect::<Result<_, _>>()?;
    let meshes = placed
        .iter()
        .map(|solid| solid.mesh(MESHED_WITHIN))
        .collect::<Result<Vec<_>, _>>()?;
    let bed = meshes
        .iter()
        .map(|mesh| mesh.bounds()[0].z)
        .fold(f64::MAX, f64::min);
    let steep = (OVERHANG - SLACK).to_radians().cos();
    let mut all = Vec::new();
    for (own, mesh) in meshes.iter().enumerate() {
        let mut on_bed = 0.0;
        // What faces down off the bed, in bits no bigger than `BIT`: each
        // one's area, and a point just under it.
        let mut over: Vec<(f64, DVec3)> = Vec::new();
        for corners in &mesh.triangles {
            let [a, b, c] = corners.map(|i| mesh.points[i as usize]);
            let normal = (b - a).cross(c - a);
            let area = normal.length() / 2.0;
            if area < 1e-12 {
                continue;
            }
            let down = -normal.z / (2.0 * area);
            let middle = (a + b + c) / 3.0;
            if down > 0.999 && middle.z - bed < 1e-3 {
                on_bed += area;
            } else if down > steep && middle.z - bed > 1e-3 {
                let mut bits = vec![[a, b, c]];
                while let Some([a, b, c]) = bits.pop() {
                    let area = (b - a).cross(c - a).length() / 2.0;
                    if area > BIT {
                        // In four, through the middles of its sides.
                        let (ab, bc, ca) = (a.midpoint(b), b.midpoint(c), c.midpoint(a));
                        bits.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
                    } else {
                        over.push((area, (a + b + c) / 3.0 - 0.01 * DVec3::Z));
                    }
                }
            }
        }
        // But for what another piece is under: an inlay, in its pocket.
        let points: Vec<DVec3> = over.iter().map(|&(_, under)| under).collect();
        let mut held = vec![false; over.len()];
        for (other, solid) in placed.iter().enumerate() {
            if other == own || points.is_empty() {
                continue;
            }
            for (held, side) in held.iter_mut().zip(solid.sides(&points, IN)?) {
                *held = *held || side != Side::Outside;
            }
        }
        let overhang = over.iter().zip(held).filter(|(_, held)| !held);
        all.push(Printed {
            object: object.to_string(),
            piece: pieces[own].name.clone(),
            bed: on_bed,
            // Nothing, as 0 and not -0, which an empty sum is.
            overhang: overhang.map(|((area, _), _)| area).sum::<f64>() + 0.0,
        });
    }
    Ok(all)
}
