//! The in-game buildings, in one tray: a stack per kind, each leaning on
//! its own ramp, like shingles, all at one angle. A stack's low edge is on
//! the floor, against a stop; its high half lies over the next stack, whose
//! ramp carries it. A ramp stops short of its stack's high edge, to get a
//! finger under and lift, and reaches a little over the low edge of the
//! stack before it; the front wall has a lip that does the same for the
//! last stack. So a building comes out up its ramp, and the stacks over it
//! stay put.
//!
//! The tray is one section from end to end, between two end walls, and
//! prints standing on one of them, with no overhangs. The other is a cap,
//! glued on. Its section is drawn in (u, v): u from the tray's front to its
//! back, v up. Drawn, it's along x: the buildings along x, u along y.

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::{BACK_Y, BUILDING, CARD_T, FLOOR_T, TIER_H, WALL};
use crate::designs::tray::{CHAMFER_CORNER, CHAMFER_OUT, RIM_C, rect};
use crate::{Draw, Failed, Outline, Plane, Profile, Region, Segment, Solid};

/// Buildings a stack, back stack first: the one with nothing under it.
const STACKS: [f64; 3] = [3.0, 3.0, 5.0];
const LAST: usize = STACKS.len() - 1;
/// How much of a covered stack shows, of a building's width. More, and the
/// tray is deeper and leans less, so it's lower: this much brings it under
/// the tier's height.
const SHOW: f64 = 0.75;
const RAMP_T: f64 = 1.2;
/// Between a stack and the ramp, or lip, over it.
const OVER: f64 = 0.6;
/// A ramp stops this short of its buildings' high edge. The back stack's
/// too: the back wall stands under its ramp's end, with the buildings'
/// overhang behind it.
const GRIP: f64 = 8.0;
/// Under that overhang, from the back wall to the tray's edge, the tray is
/// solid this far up from the floor: a face for the next tray to sit
/// against, and low enough to leave the way in under the buildings.
const LIP: f64 = 4.0;
pub const END_T: f64 = 1.2;
/// Along the buildings, in all: the tray is as long as the square stack.
const LEN_CLEAR: f64 = BACK_Y - BUILDING[0] - 2.0 * END_T;
/// The section's own edges are rounded over by this, and filleted by that
/// where its walls meet. (The end walls' outline has `CHAMFER_CORNER` for
/// both.)
const ROUND: f64 = 0.4;
const FILLET: f64 = 0.5;
/// The cap's plugs: how tall, their fit in the hollows each side, and how
/// far their crush ribs stand out.
const PLUG_H: f64 = 4.0;
const PLUG_CLEAR: f64 = 0.2;
const RIB: f64 = 0.35;
/// The hollows under the ramps are closed off just below the plugs, making
/// each a socket. A plug is glued by its end alone, to its socket's floor,
/// which it stops `GLUE_GAP` short of; what glue is pushed aside has the
/// room round the end's chamfer (`PLUG_LEAD`). The socket's floor is
/// `SOCKET_FLOOR` thick, on a roof that closes in from the hollow's walls
/// at 45 degrees: no bridge, which the slicer would run the long way.
const SOCKET_FLOOR: f64 = 1.0;
const GLUE_GAP: f64 = 0.2;
/// A plug's top edge is chamfered by this, to lead it in.
const PLUG_LEAD: f64 = 0.6;
/// The roof under a socket's floor closes to a flat this far across,
/// about, where a kernel's loft wants a section to end on: a point's worth.
const ROOF_TIP: f64 = 0.05;

const IN_X: f64 = BUILDING[0] + LEN_CLEAR;
/// The tray's length, along the buildings.
pub const LENGTH: f64 = IN_X + 2.0 * END_T;

const _: () = assert!(LEN_CLEAR >= 1.0, "the buildings don't fit the square stack");

/// The section, laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Buildings {
    /// The ramps' slope.
    a: f64,
    /// Along and square to the ramps.
    d: DVec2,
    n: DVec2,
    /// Each stack's thickness.
    t: [f64; 3],
}

impl Buildings {
    pub fn new() -> Self {
        let t = STACKS.map(|n| n * CARD_T);
        // The thickest stack with another over it sets the angle.
        let most = t[..LAST].iter().copied().fold(0.0, f64::max);
        let a = ((most + OVER + RAMP_T) / (SHOW * BUILDING[1])).atan();
        Self {
            a,
            d: dvec2(a.cos(), a.sin()),
            n: dvec2(-a.sin(), a.cos()),
            t,
        }
    }

    /// From one stack's low corner to the next's.
    fn step(&self) -> f64 {
        SHOW * BUILDING[1] / self.a.cos()
    }

    /// How far a ramp reaches over the stack under it, from that stack's
    /// low edge.
    fn reach(&self) -> f64 {
        BUILDING[1] - GRIP - self.step() * self.a.cos()
    }

    /// Where stack i's ramp leaves the floor, under its low edge.
    fn p(&self, i: usize) -> DVec2 {
        let u = WALL + self.t[LAST] * self.a.sin() + (LAST - i) as f64 * self.step();
        dvec2(u, FLOOR_T)
    }

    /// The low corner of stack i's top.
    fn low(&self, i: usize) -> DVec2 {
        self.p(i) + self.t[i] * self.n
    }

    /// The high corner of stack i's top.
    fn high(&self, i: usize) -> DVec2 {
        self.low(i) + BUILDING[1] * self.d
    }

    /// The height of stack i's top at u, and beyond.
    fn top(&self, i: usize, u: f64) -> f64 {
        self.low(i).y + (u - self.low(i).x) * self.a.tan()
    }

    /// The lip over the last stack: its top's low end.
    fn front(&self) -> DVec2 {
        self.p(LAST) + (self.t[LAST] + OVER + RAMP_T) * self.n
    }

    fn front_end(&self) -> DVec2 {
        self.front() + self.reach() * self.d
    }

    /// Where the lip's top line meets u = 0.
    fn front_h(&self) -> f64 {
        self.front().y - self.front().x * self.a.tan()
    }

    /// How far back the buildings reach; the tray runs on past them to fill
    /// the square stack, so nothing behind it can shift.
    fn depth(&self) -> f64 {
        self.p(0).x + BUILDING[1] * self.d.x
    }

    /// The back wall's outside face.
    fn back(&self) -> f64 {
        self.p(0).x + (BUILDING[1] - GRIP) * self.d.x
    }

    /// The tray: along the buildings, front to back, and up.
    pub fn size(&self) -> [f64; 3] {
        let high = (0..=LAST).map(|i| self.high(i).y).fold(0.0, f64::max);
        [LENGTH, BACK_Y, high]
    }

    /// That it fits where it goes.
    pub fn check(&self) -> Result<(), String> {
        if self.depth() > BACK_Y {
            return Err("the buildings overhang the square stack".into());
        }
        let size = self.size();
        if size[0].max(size[1]) > BACK_Y || size[2] > TIER_H {
            return Err(format!(
                "the buildings tray doesn't fit the square stack's top: {size:?}"
            ));
        }
        Ok(())
    }

    /// The end walls' outline: the tray's silhouette with its buildings in.
    /// From the front it's the lip's top, a step down to the last stack's,
    /// then each stack's top to the high corner of the next, where it steps
    /// straight up. At the back it runs on level from the back stack's high
    /// corner to the tray's edge, and straight down. Every corner is
    /// rounded.
    fn outline(&self) -> Result<Profile, Failed> {
        let high = self.top(0, self.depth());
        let mut points = vec![
            DVec2::ZERO,
            dvec2(BACK_Y, 0.0),
            dvec2(BACK_Y, high),
            dvec2(self.depth(), high),
        ];
        for i in 1..=LAST {
            let hi = self.high(i);
            points.extend([dvec2(hi.x, self.top(i - 1, hi.x)), hi]);
        }
        let end = self.front_end();
        points.extend([
            dvec2(end.x, self.top(LAST, end.x)),
            end,
            dvec2(0.0, self.front_h()),
        ]);
        rounded(&polygon(&points), CHAMFER_CORNER, CHAMFER_CORNER)
    }

    /// A slab along the ramps' slope from p: `length` long, t thick, under
    /// the line.
    fn slab(&self, p: DVec2, length: f64, t: f64) -> Profile {
        let e = p + length * self.d;
        polygon(&[p, e, e - t * self.n, p - t * self.n])
    }

    /// The section: floor, ramps, the stops at the stacks' low edges, the
    /// front wall with its lip, and the back wall with the solid behind it.
    /// It's all within the outline, which only takes its outside corners
    /// off.
    fn section(&self) -> Result<Profile, Failed> {
        let (d, n) = (self.d, self.n);
        let mut parts = vec![rect(0.0, 0.0, BACK_Y, FLOOR_T)];
        let within = rect(0.0, 0.0, self.depth(), self.size()[2]);
        for i in 0..=LAST {
            let p = self.p(i);
            let rise = self.step() * self.a.sin() - RAMP_T / 2.0;
            // Ramp: down through the floor.
            let ramp = self.slab(p - 5.0 * d, 5.0 + BUILDING[1] - GRIP, RAMP_T);
            parts.push(ramp.intersection(&within)?);
            // The stop at the stack's low edge, up into the next ramp.
            if i < LAST {
                let back = p - WALL * d;
                parts.push(polygon(&[p, p + rise * n, back + rise * n, back]));
            }
        }
        // The last stack's stop is the front wall, with its lip.
        let p = self.p(LAST);
        let under = self.front() - RAMP_T * n;
        let lip = under + self.reach() * d;
        parts.push(polygon(&[
            DVec2::ZERO,
            dvec2(p.x, 0.0),
            p,
            under,
            lip,
            self.front_end(),
            dvec2(0.0, self.front_h()),
        ]));
        // The back wall, under the end of the back stack's ramp, and the
        // solid part behind it.
        let back = self.back();
        let top = self.top(0, back) - self.t[0] / self.a.cos() - RAMP_T / 2.0;
        parts.push(rect(back - WALL, 0.0, back, top));
        parts.push(rect(back - WALL, 0.0, BACK_Y, FLOOR_T + LIP));
        let mut all = Profile::default();
        for part in parts {
            all = all.union(&part)?;
        }
        self.outline()?.intersection(&rounded(&all, ROUND, FILLET)?)
    }

    /// The hollow under ramp i: floor, ramp, and the stop (or back wall) of
    /// the stack before.
    fn hollow(&self, i: usize) -> [DVec2; 3] {
        let p = self.p(i);
        let a = dvec2(p.x + RAMP_T / self.a.sin(), FLOOR_T);
        if i == 0 {
            let x = self.back() - WALL;
            let rise = (x - p.x) * self.a.tan() - RAMP_T / self.a.cos();
            return [a, dvec2(x, FLOOR_T), dvec2(x, FLOOR_T + rise)];
        }
        let q = self.p(i - 1);
        [
            a,
            dvec2(q.x - WALL / self.a.cos(), FLOOR_T),
            q - WALL * self.d + (self.step() * self.a.sin() - RAMP_T) * self.n,
        ]
    }

    /// An end wall, `END_T` thick, its outside face at x, facing ±x. Its
    /// outside edge is chamfered all round, by `CHAMFER_OUT`. Its inside
    /// edge is chamfered, by `RIM_C`, where the wall stands clear of the
    /// section: where that meets the edge, it's left whole, to run flush.
    /// So it's the outline leaning in to both its faces, and inside that
    /// the section, filling what the lean takes off where the section meets
    /// the wall: here, running on from the inside face for `on`.
    fn end_wall(&self, draw: &Draw, x: f64, facing: f64, on: f64) -> Result<Solid, Failed> {
        let outline = self.outline()?;
        let inward = -facing;
        let inside = x + inward * END_T;
        let mut sections = [
            at(&outline.spread(-CHAMFER_OUT)?, x),
            at(&outline, x + inward * CHAMFER_OUT),
            at(&outline, inside - inward * RIM_C),
            at(&outline.spread(-RIM_C)?, inside),
        ];
        // From the lower: a loft goes along its sections' normal.
        if inward < 0.0 {
            sections.reverse();
        }
        let wall = draw.loft(&sections)?;
        let filling = along_x(
            draw,
            &self.section()?,
            inside - inward * RIM_C,
            inward * (RIM_C + on),
        )?;
        draw.fuse(&[wall, filling])
    }

    /// As it lies in the box, but along x: the buildings along x, u along
    /// y. Near the far end, the sockets' floors, and the roof under each:
    /// the hollow ends in a pyramid, its faces at 45°, its point over the
    /// middle.
    pub fn tray(&self, draw: &Draw) -> Result<Solid, Failed> {
        let mut all = vec![self.end_wall(draw, 0.0, -1.0, IN_X)?];
        let end = END_T + IN_X - PLUG_H - GLUE_GAP;
        let outline = self.outline()?;
        for i in 0..=LAST {
            let corners = self.hollow(i);
            let hollow = polygon(&corners);
            let (_, r) = incircle(corners);
            // The hollow, filled, and grown into the walls round it.
            let fill = hollow.spread(0.6)?.intersection(&outline)?;
            let x0 = end - SOCKET_FLOOR - r;
            // In to where its sides all but meet.
            let roof = draw.loft(&[
                at(&hollow, x0),
                at(&hollow.spread(ROOF_TIP - r)?, x0 + r - ROOF_TIP),
            ])?;
            // From a little under the roof's foot, in the hollow, so as not
            // to end on it.
            let block = along_x(draw, &fill, x0, r + SOCKET_FLOOR)?;
            all.push(block.cut(&roof)?);
        }
        draw.fuse(&all)
    }

    /// A plug's foot: its hollow, 1 + `PLUG_CLEAR` in from every side, its
    /// corners rounded by 1.
    fn plug_foot(&self, i: usize) -> Result<Profile, Failed> {
        polygon(&self.hollow(i))
            .spread(-1.0 - PLUG_CLEAR)?
            .offset(1.0)
    }

    /// The other end wall, on the tray's far end, with a plug into each
    /// socket, its end chamfered, and crush ribs in pairs on it: one on the
    /// floor's side and one on the ramp's, squeezing the plug between them.
    /// Two pairs, a fifth of the way in from each end of the plug, which
    /// starts where the hollow is tall enough for it: `plug_from` along
    /// either side from the hollow's point. They stand out past the
    /// clearance and taper in toward the plug's end. None on the short
    /// side: the plug needs no squeezing there.
    pub fn cap(&self, draw: &Draw) -> Result<Solid, Failed> {
        let x = LENGTH;
        let inside = x - END_T;
        let mut all = vec![self.end_wall(draw, x, 1.0, 0.0)?];
        let plug_from = (1.0 + PLUG_CLEAR) / (self.a / 2.0).tan();
        // From within the wall, to be one with it.
        let root = inside + RIM_C / 2.0;
        for i in 0..=LAST {
            let h = self.hollow(i);
            let middle = (h[0] + h[1] + h[2]) / 3.0;
            let foot = self.plug_foot(i)?;
            let straight = PLUG_H - PLUG_LEAD;
            all.push(draw.loft(&[
                at(&foot.spread(-PLUG_LEAD)?, inside - PLUG_H),
                at(&foot, inside - straight),
                at(&foot, root),
            ])?);
            let to = (h[1] - h[0]).length().min((h[2] - h[0]).length()) - 1.0 - PLUG_CLEAR;
            for k in [1, 2] {
                let e = (h[k] - h[0]).normalize();
                let mut v = e.perp();
                if v.dot(middle - h[0]) < 0.0 {
                    v = -v;
                }
                for f in [0.2, 0.8] {
                    let m = h[0] + (plug_from + f * (to - plug_from)) * e;
                    all.push(crush_rib(draw, m, v, inside, root)?);
                }
            }
        }
        draw.fuse(&all)
    }
}

/// A polygon, whichever way round its points go.
fn polygon(points: &[DVec2]) -> Profile {
    Profile::polygon_wound(points).0
}

/// Its convex corners rounded by `convex` and its concave ones by
/// `concave`.
fn rounded(face: &Profile, convex: f64, concave: f64) -> Result<Profile, Failed> {
    face.offset(concave)?
        .offset(-concave)?
        .offset(-convex)?
        .offset(convex)
}

/// The circle that fits a triangle: where its sides meet if they all come
/// in at one rate, and how far in that is.
fn incircle(h: [DVec2; 3]) -> (DVec2, f64) {
    let (a, b, c) = (
        (h[2] - h[1]).length(),
        (h[0] - h[2]).length(),
        (h[1] - h[0]).length(),
    );
    let area = (h[1] - h[0]).perp_dot(h[2] - h[0]).abs() / 2.0;
    (
        (a * h[0] + b * h[1] + c * h[2]) / (a + b + c),
        2.0 * area / (a + b + c),
    )
}

/// The section's plane, x along the tray: u along y, v up.
fn at(face: &Profile, x: f64) -> crate::Placed {
    face.clone().on(Plane {
        origin: x * DVec3::X,
        x: DVec3::Y,
        y: DVec3::Z,
    })
}

/// A face of the section drawn from x along the tray, for `length`, or back
/// for less than nothing.
fn along_x(draw: &Draw, face: &Profile, x: f64, length: f64) -> Result<Solid, Failed> {
    draw.extrude(&at(face, x), length)
}

/// A crush rib down a plug from the cap's inside face at x, at m on its
/// hollow's side, v pointing in: round, standing `RIB` past the plug's
/// face, 2 mm short of the plug's end there and tapering in toward it. It
/// starts at `root`, in the wall.
fn crush_rib(draw: &Draw, m: DVec2, v: DVec2, x: f64, root: f64) -> Result<Solid, Failed> {
    let outer = m + (PLUG_CLEAR + 0.5 - RIB) * v;
    let inner = m + (PLUG_CLEAR + 1.2) * v;
    // Round both: each circle's arc, and a line between, touching both.
    let (big, small) = (0.5, 0.3);
    let apart = (inner - outer).length();
    let lean = (big - small) / apart;
    let out = |side: f64| lean * v + side * (1.0 - lean * lean).sqrt() * v.perp();
    let outline = Outline {
        start: outer + big * out(1.0),
        segments: vec![
            Segment::Arc {
                to: outer + big * out(-1.0),
                center: outer,
                clockwise: false,
            },
            Segment::Line {
                to: inner + small * out(-1.0),
            },
            Segment::Arc {
                to: inner + small * out(1.0),
                center: inner,
                clockwise: false,
            },
            Segment::Line {
                to: outer + big * out(1.0),
            },
        ],
    };
    let hull = Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    };
    let rib = along_x(draw, &hull, root, x - (PLUG_H - 1.0) - root)?;
    // The taper: a slope through the outer circle's far edge, 2 short of
    // the plug's end, and the inner one's, 1 short. What's past it goes:
    // drawn along the tray and in along v, and through across those.
    let (a, b) = (outer - big * v, inner + small * v);
    let rise = 1.0 / (b - a).length();
    let from = x - (PLUG_H - 2.0);
    let past = polygon(&[
        dvec2(x - 10.0, -2.0),
        dvec2(from + 2.0 * rise, -2.0),
        dvec2(from - 4.0 * rise, 4.0),
        dvec2(x - 10.0, 4.0),
    ]);
    let across = dvec3(0.0, v.x, v.y);
    let slope = Plane {
        origin: dvec3(0.0, a.x, a.y) - 2.0 * DVec3::X.cross(across),
        x: DVec3::X,
        y: across,
    };
    rib.cut(&draw.extrude(&past.on(slope), 4.0)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// build123d's.
    #[test]
    fn its_section_is_build123ds() {
        let of = Buildings::new();
        assert!((of.a - 0.20620124982118312).abs() < 1e-12);
        assert!((of.size()[2] - 23.370176582821145).abs() < 1e-9);
        assert!((of.depth() - 140.36811216364964).abs() < 1e-9);
        assert!((of.back() - 132.53758621828234).abs() < 1e-9);
        assert!((of.front_h() - 13.799624872391329).abs() < 1e-9);
        let area = |shape: Result<Profile, Failed>| shape.unwrap().area().unwrap();
        assert!((area(of.outline()) - 2270.543101022704).abs() < 1e-6);
        // build123d's is 0.0065 mm² more: it grows a shape with its corners
        // kept sharp, to round its inside corners, and that closes a nick
        // where the back stack's ramp ends on the back wall. As it is with
        // its corners rounded as it grows, as they are here.
        assert!((area(of.section()) - 435.23765540246836).abs() < 1e-6);
        let hollow = of.hollow(1);
        assert!((hollow[2] - dvec2(84.3432, 8.1486)).length() < 1e-4);
        assert!((incircle(of.hollow(0)).1 - 3.605662828999557).abs() < 1e-9);
        for (i, foot) in [129.21851010203017, 97.04310360124381, 97.04310360124389]
            .into_iter()
            .enumerate()
        {
            assert!((area(of.plug_foot(i)) - foot).abs() < 1e-6);
        }
    }
}
