//! The slot in a ghost's mouth for its vote, the black lining it, and the
//! pocket above it for the magnets that hold the vote.
//!
//! Points are in the slot's own frame, (along, across, up): along runs out
//! of the mouth from the slot's end, across is across the vote, and up is
//! up through it, from the slot's floor.

use std::f64::consts::PI;

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::face::Mouth;
use super::sheet::{D, H, profile};
use super::wand::{VOTE_H, VOTE_T, VOTE_W};
use crate::{Draw, Failed, Placement, Plane, Profile, Solid};

/// From the face to the slot's end, along its middle.
const SLOT_DEPTH: f64 = 12.0;
/// Around the vote: on its faces, and at its sides.
pub const SLOT_C: f64 = 0.4;
const SLOT_SIDE_C: f64 = 0.5;
const SLOT_CORNER: f64 = 0.4;
/// Where the slot meets the face, its edges round over into it: its sides
/// a long way, to lead in a vote coming at an angle, its top and bottom a
/// little, and its corners round between.
const SLOT_SIDE_ROUND: f64 = 3.25;
const SLOT_LIP: f64 = 0.8;
const SLOT_OPENING_CORNER: f64 = 2.8;
/// The black lining the slot, inside the white.
pub const LINING: f64 = 0.6;
pub const SLOT_T: f64 = VOTE_T + 2.0 * SLOT_C;
const SLOT_H: f64 = VOTE_H + 2.0 * SLOT_SIDE_C;

// Magnets

/// Discs in the ghost, stacked: one, as wide as fits. Wider holds better
/// than taller, across the gap to the steel.
const MAG_D: f64 = 12.0;
const MAG_H: f64 = 3.0;
const MAG_N: f64 = 1.0;
const MAG_C: f64 = 0.1;
/// From the slot's end to the magnets' axis. As far out as left 1 of wall
/// between their pocket and the mouth when it was sunk 2 into the face, in
/// front of the pocket's lower edge, so a third of them is off the steel,
/// back past the slot's end.
const MAG_X: f64 = 3.5;
/// Between the slot and the ghost's magnet: thin, to keep them near the
/// vote's steel, but each layer of it, sloping with the slot, is 0.8 wide:
/// two of a 0.4 nozzle's lines. Less than the slot's lining, so the
/// magnets' pocket starts within it, not on its face.
const MAG_SKIN: f64 = 0.4;
/// Open above the magnets, under what bridges them. Their pocket is open
/// straight up to the pause, so whatever the layers, the first to cover it
/// is this far above them or more.
pub const MAG_OVER: f64 = 0.2;
const MAG_R: f64 = MAG_D / 2.0 + MAG_C;
const MAG_DEPTH: f64 = MAG_N * MAG_H + 2.0 * MAG_C;

const _: () = assert!(
    MAG_SKIN < LINING,
    "the magnets' pocket starts on the lining's face"
);

/// Where a slot is (see `Mouth`), on a ghost `taller` than the plain one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotAt {
    x: f64,
    z: f64,
    angle: f64,
    roll: f64,
    taller: f64,
}

impl SlotAt {
    pub fn new(mouth: &Mouth, taller: f64) -> Self {
        Self {
            x: mouth.slot_x,
            z: mouth.slot_z,
            angle: mouth.slot_angle,
            roll: mouth.slot_roll,
            taller,
        }
    }

    /// Out of the slot along it, across the vote, and up through it.
    pub fn axes(&self) -> [DVec3; 3] {
        let (n, c) = self.angle.to_radians().sin_cos();
        let (out, level_up) = (dvec3(0.0, -c, n), dvec3(0.0, n, c));
        let (sin, cos) = self.roll.to_radians().sin_cos();
        [
            out,
            DVec3::X * cos + level_up * sin,
            level_up * cos - DVec3::X * sin,
        ]
    }

    /// The face's radius where the slot leaves it: the sheet's, which has
    /// no folds there, in the mouth.
    pub fn face_r(&self) -> f64 {
        profile(self.z, self.taller)
    }

    /// The slot's end at its floor, in the middle.
    pub fn origin(&self) -> DVec3 {
        let [out, _, up] = self.axes();
        let q = self.face_r();
        let leave = dvec3(self.x, -(q * q - self.x * self.x).sqrt(), self.z);
        leave - SLOT_DEPTH * out - SLOT_T / 2.0 * up
    }

    /// A point in the slot's frame, in the ghost's.
    pub fn at(&self, along: f64, across: f64, up: f64) -> DVec3 {
        let [x, y, z] = self.axes();
        self.origin() + x * along + y * across + z * up
    }

    /// How far p is behind the face, across from the axis: less than 0 in
    /// front of it.
    fn behind_face(&self, p: DVec3) -> f64 {
        let across = p.truncate().length();
        if !(p.z > 0.0 && p.z < H + self.taller) {
            return -across;
        }
        profile(p.z, self.taller) - across
    }

    /// How far along the slot its line w across and v up leaves the face:
    /// by false position, which the face's smoothness makes quick. From
    /// the slot's end to `D` along, which is out of the ghost and still
    /// below its crown.
    fn face_along(&self, w: f64, v: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, D);
        let mut flo = self.behind_face(self.at(lo, w, v));
        let mut fhi = self.behind_face(self.at(hi, w, v));
        let mut side = 0;
        let mut m = lo;
        for _ in 0..60 {
            m = (lo * fhi - hi * flo) / (fhi - flo);
            let fm = self.behind_face(self.at(m, w, v));
            if fm.abs() < 1e-7 {
                break;
            }
            if fm > 0.0 {
                (lo, flo) = (m, fm);
                if side == 1 {
                    fhi /= 2.0;
                }
                side = 1;
            } else {
                (hi, fhi) = (m, fm);
                if side == -1 {
                    flo /= 2.0;
                }
                side = -1;
            }
        }
        m
    }

    /// Round the slot's edge, at t of the way, from 0 on its walls to 90°
    /// on the face: the slot's section, grown in a quarter circle by its
    /// rounds, each of its points that far behind the face, and at the end
    /// `past` it, to cross it, not to end on it. Its sides, top and bottom,
    /// and corners, in one ring of points (across, up, along), counter-
    /// clockwise from the right side.
    ///
    /// At the face its corners are rounder than the slot is thick, and
    /// build123d's ring folds over itself there: `folded` or not, these
    /// are its points, or, to draw the slot through, a ring with corners
    /// no rounder than leaves its sides some length.
    fn opening_ring(&self, t: f64, past: f64, folded: bool) -> Vec<DVec3> {
        const N: usize = 6;
        let grow = |q: f64| q * (1.0 - t.cos());
        let (a, b) = (
            SLOT_H / 2.0 + grow(SLOT_SIDE_ROUND),
            SLOT_T / 2.0 + grow(SLOT_LIP),
        );
        let k = SLOT_CORNER + (SLOT_OPENING_CORNER - SLOT_CORNER) * (1.0 - t.cos());
        let k = if folded { k } else { k.min(b - 0.05) };
        let point = |w: f64, v: f64, side: f64| {
            let rounds = SLOT_SIDE_ROUND * side + SLOT_LIP * (1.0 - side);
            let behind = (rounds + past) * (1.0 - t.sin()) - past;
            dvec3(w, v, self.face_along(w, v) - behind)
        };
        let mut ring = Vec::new();
        for j in 0..4 {
            // Each corner after its side: and each ends on the next's first
            // point, which is left to it.
            let turn = PI / 2.0 * j as f64;
            let (s, c) = turn.sin_cos();
            let (half_along, half_from) = if j % 2 == 0 { (b - k, a) } else { (a - k, b) };
            let side = if j % 2 == 0 { 1.0 } else { 0.0 };
            for i in 0..N {
                let (f, g) = (half_from, half_along * (2.0 * i as f64 / N as f64 - 1.0));
                ring.push(point(f * c - g * s, SLOT_T / 2.0 + f * s + g * c, side));
            }
            for i in 0..N {
                let q = PI / 2.0 * (j as f64 + i as f64 / N as f64);
                let cx = (a - k) * if j == 0 || j == 3 { 1.0 } else { -1.0 };
                let cy = (b - k) * if j < 2 { 1.0 } else { -1.0 };
                let blend = if j % 2 == 0 {
                    (q - turn).cos().powi(2)
                } else {
                    (q - turn).sin().powi(2)
                };
                ring.push(point(
                    cx + k * q.cos(),
                    SLOT_T / 2.0 + cy + k * q.sin(),
                    blend,
                ));
            }
        }
        ring
    }

    /// What of the slot the mouth must take in, seen from in front, as
    /// points across and up the face: its opening on the face, and where
    /// its lining meets the face, round its walls.
    pub fn opening(&self) -> Vec<DVec2> {
        let seen = |p: DVec3| dvec2(p.x, p.z);
        let mut points: Vec<DVec2> = self
            .opening_ring(PI / 2.0, 0.0, true)
            .into_iter()
            .map(|p| seen(self.at(p.z, p.x, p.y)))
            .collect();
        let (a, b) = (SLOT_H / 2.0 + LINING, SLOT_T + LINING);
        for w in [-a, a] {
            for v in [-LINING, b] {
                points.push(seen(self.at(self.face_along(w, v), w, v)));
            }
        }
        points
    }

    /// The slot, from its end out along its walls, which round over into
    /// the face, and on out of it: through rings round its edge, from and
    /// to flat ends.
    ///
    /// The rounds cross the face, not meet it face on face: by `past`.
    pub fn slot(&self, draw: &Draw, past: f64) -> Result<Solid, Failed> {
        let rings: Vec<Vec<DVec3>> = (0..=90)
            .step_by(15)
            .map(|t| self.opening_ring(f64::from(t).to_radians(), past, false))
            .collect();
        let (first, last) = (&rings[0], &rings[rings.len() - 1]);
        let start = first.iter().map(|p| p.z).fold(f64::MAX, f64::min) - 0.3;
        let end = last.iter().map(|p| p.z).fold(f64::MIN, f64::max) + 1.0;
        let flat = |ring: &[DVec3], along: f64| -> Vec<DVec3> {
            ring.iter().map(|p| dvec3(p.x, p.y, along)).collect()
        };
        // Back to the slot's end, from the rings' own first.
        let mut all = vec![flat(first, 0.0), flat(first, start)];
        all.extend(rings.iter().cloned());
        all.push(flat(last, end));
        let round = all[0].len();
        let mut points: Vec<DVec3> = all
            .iter()
            .flatten()
            .map(|p| self.at(p.z, p.x, p.y))
            .collect();
        let at = |ring: usize, j: usize| (ring * round + j % round) as u32;
        let (back, front) = (points.len() as u32, points.len() as u32 + 1);
        points.push(self.at(0.0, 0.0, SLOT_T / 2.0));
        points.push(self.at(end, 0.0, SLOT_T / 2.0));
        let mut triangles = Vec::new();
        for j in 0..round {
            for ring in 0..all.len() - 1 {
                let (a, b) = (at(ring, j), at(ring, j + 1));
                let (c, d) = (at(ring + 1, j + 1), at(ring + 1, j));
                triangles.extend([[a, b, c], [a, c, d]]);
            }
            triangles.push([at(0, j + 1), at(0, j), back]);
            triangles.push([at(all.len() - 1, j), at(all.len() - 1, j + 1), front]);
        }
        closed(draw, &points, triangles)
    }

    /// Black round the slot, from its end out through the face: so that
    /// the slot is lined wherever the mouth's black doesn't reach round it,
    /// as it goes lower further in.
    pub fn lining_tube(&self, draw: &Draw) -> Result<Solid, Failed> {
        let outline = Profile::rounded_rectangle(
            DVec2::ZERO,
            dvec2(SLOT_H + 2.0 * LINING, SLOT_T + 2.0 * LINING),
            SLOT_CORNER + LINING,
        );
        let [_, across, up] = self.axes();
        let plane = Plane {
            origin: self.at(-LINING, 0.0, SLOT_T / 2.0),
            x: across,
            y: up,
        };
        draw.extrude(&outline.on(plane), SLOT_DEPTH + D / 2.0)
    }

    /// The middle of the magnets' bottom, nearest the slot, and their
    /// axis, which is up through the slot.
    fn magnet_axis(&self) -> (DVec3, DVec3) {
        (self.at(MAG_X, 0.0, SLOT_T + MAG_SKIN), self.axes()[2])
    }

    /// What cuts the magnets' pocket. The ghost's magnets lie along the
    /// slot, above it, their pocket open straight up to the pause, to drop
    /// them in: their cylinder, and all that's above it.
    ///
    /// build123d's is the cylinder, and what's above its two ends and above
    /// its section through its axis. This is the same, as one solid cut
    /// from what's over the cylinder's shadow by flat planes: its lower
    /// end's, and one touching it at each of so many places round its
    /// underside. So its round is in flats, a hair outside the circle.
    /// brepkit won't cut with the parts one after another, which lie face
    /// on face.
    pub fn magnet_pocket(&self, draw: &Draw, pause: f64) -> Result<Solid, Failed> {
        const ROUND: usize = 64;
        let (base, axis) = self.magnet_axis();
        let level = axis.cross(DVec3::Z).normalize();
        let other = axis.cross(level);
        let top = base + axis * MAG_DEPTH;
        // Out from the axis, at each place round it.
        let out = |j: usize| {
            let (s, c) = (2.0 * PI * j as f64 / ROUND as f64).sin_cos();
            c * level + s * other
        };
        // Its shadow: round both ends', seen from above.
        let reach = MAG_R / (PI / ROUND as f64).cos();
        let mut shadow: Vec<DVec2> = (0..ROUND)
            .flat_map(|j| [base, top].map(|end| (end + reach * out(j)).truncate()))
            .collect();
        let hull = hull(&mut shadow);
        let low = base.z.min(top.z) - MAG_R - 1.0;
        let mut pocket = draw.prism(&hull, low, pause)?;
        // What's beyond a plane, the way it faces.
        let beyond = |at: DVec3, facing: DVec3| {
            let x = facing.any_orthonormal_vector();
            let plane = Plane {
                origin: at,
                x,
                y: facing.cross(x),
            };
            let far = 4.0 * D;
            let all = Profile::polygon(&[
                dvec2(-far, -far),
                dvec2(far, -far),
                dvec2(far, far),
                dvec2(-far, far),
            ]);
            draw.extrude(&all.on(plane), far)
        };
        pocket = pocket.cut(&beyond(base, -axis)?)?;
        for j in (0..ROUND).filter(|&j| out(j).z < -1e-9) {
            pocket = pocket.cut(&beyond(base + MAG_R * out(j), out(j))?)?;
        }
        Ok(pocket)
    }

    /// The highest point of the magnets' cylinder.
    pub fn magnet_top(&self) -> f64 {
        let (base, axis) = self.magnet_axis();
        let top = base + axis * MAG_DEPTH;
        base.z.max(top.z) + MAG_R * (1.0 - axis.z * axis.z).max(0.0).sqrt()
    }

    /// The slot's own frame: x runs out of the mouth from the slot's end, y
    /// across the vote, and z up through it, from the slot's floor.
    fn frame(&self) -> Placement {
        let [out, _, _] = self.axes();
        Placement::moved(self.origin())
            * Placement::turned(out, self.roll)
            * Placement::turned(DVec3::X, -self.angle)
            * Placement::turned(DVec3::Z, -90.0)
    }

    /// Where the vote goes in the slot, face up, from where it's drawn.
    pub fn holds(&self) -> Placement {
        self.frame()
            * Placement::moved(dvec3(SLOT_C + VOTE_W / 2.0, 0.0, SLOT_T - SLOT_C))
            * Placement::turned(DVec3::X, 180.0)
    }
}

/// The corners of what's round these points, counter-clockwise.
fn hull(points: &mut [DVec2]) -> Vec<DVec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut round: Vec<DVec2> = Vec::new();
    let turn_left = |round: &[DVec2], p: DVec2| {
        let n = round.len();
        (round[n - 1] - round[n - 2]).perp_dot(p - round[n - 1]) > 1e-12
    };
    for pass in 0..2 {
        let start = round.len();
        let order: Vec<DVec2> = if pass == 0 {
            points.to_vec()
        } else {
            points.iter().rev().copied().collect()
        };
        for p in order {
            while round.len() >= start + 2 && !turn_left(&round, p) {
                round.pop();
            }
            round.push(p);
        }
        round.pop();
    }
    round
}

/// A solid of triangles that close, whichever way round they all go.
pub fn closed(
    draw: &Draw,
    points: &[DVec3],
    mut triangles: Vec<[u32; 3]>,
) -> Result<Solid, Failed> {
    let holds: f64 = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| points[i as usize]);
            a.dot(b.cross(c))
        })
        .sum();
    if holds < 0.0 {
        for triangle in &mut triangles {
            triangle.swap(1, 2);
        }
    }
    draw.facets(points, &triangles)
}

#[cfg(test)]
mod tests {
    use super::super::face::mouth;
    use super::*;

    /// build123d's, for a grin on a ghost that much taller.
    #[test]
    fn the_slot_is_where_build123d_has_it() {
        let at = SlotAt::new(&mouth("grin").unwrap(), 0.42355940752375076);
        assert!((at.face_r() - 14.294831131553666).abs() < 1e-9);
        assert!((at.origin() - dvec3(0.0, -4.77753, 11.9845)).length() < 1e-4);
    }

    /// Its frame is its axes'.
    #[test]
    fn the_slots_frame_is_its_axes() {
        let mut smirk = mouth("smirk").unwrap();
        smirk.slot_angle = 25.0;
        let at = SlotAt::new(&smirk, 2.7);
        let frame = at.frame();
        for (axis, way) in [DVec3::X, DVec3::Y, DVec3::Z].into_iter().zip(at.axes()) {
            assert!((frame.turns(axis) - way).length() < 1e-12, "{axis}");
        }
        assert!((frame.of(dvec3(1.0, 2.0, 3.0)) - at.at(1.0, 2.0, 3.0)).length() < 1e-12);
    }

    /// The magnets go in at one height for every mouth: build123d's.
    #[test]
    fn the_pause_is_build123ds() {
        let mut high: f64 = 0.0;
        for name in super::super::face::MOUTHS {
            let taller = super::super::sheet::lift(name).unwrap();
            high = high.max(SlotAt::new(&mouth(name).unwrap(), taller).magnet_top());
        }
        assert!(
            (high + MAG_OVER - 25.633235910246743).abs() < 1e-6,
            "{high}"
        );
    }
}
