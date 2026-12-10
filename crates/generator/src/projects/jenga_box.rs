//! Jenga box in two three-sided halves.
//!
//! The stacker is the back and right walls plus an end cap, a little shorter
//! than the tower. Cap up, it squares the tower in its back-right corner and
//! slides off. Cap down, it holds the blocks, and the lid (front and left
//! walls plus the other end cap) slides down onto it. A lip on the lid's back
//! and right edges covers the rest of the tower. The right one is a strip of
//! its own, glued in: slide it up from below, its pointed ends in the lid's
//! notches, until it meets the cap, then run thin CA along it inside.
//!
//! The halves slide on two dovetail seams, each a 180° turn of the other: a
//! groove in one half's wall, and a tongue on the edge of the other half's. A
//! store-bought draw latch will hold the lid down, across the seam under the
//! lip; its screw holes are still to come.
//!
//! Storage orientation: x is right, y is toward the front, z is up. The
//! tower stands on the stacker's cap at z = 0.
//!
//! Print the stacker on its right side and the lid on its left, each at 45°
//! to fit the bed diagonally. Both grooves are then in a wall on the bed and
//! face up, and both tongues are the top edge of a standing wall: nothing in
//! the joint overhangs. The lip strip, which would be a bridge at the top of
//! the lid, is printed on its own, outside face down.
//!
//! "joint" is a test to print first: lengths of groove and of tongue at
//! three clearances, printed as their walls are in the box.
//!
//! The view "assembly" shows the box closed, around the tower.

use std::f64::consts::SQRT_2;
use std::rc::Rc;

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, DrawFn, Failed, Invalid, Object, OrcaSettings, Piece, Placement, Plane, Printer,
    Profile, Project, Solid, View,
};

/// The joint test's clearances, and each coupon's length.
const JOINT_CLEARANCES: [f64; 3] = [0.15, 0.2, 0.3];
const JOINT_LENGTH: f64 = 40.0;

/// What tools reach past what they cut, and parts into what they join.
const EPS: f64 = 0.01;

/// The tower, and the box around it, in millimeters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// Measure your own tower; sets vary.
    pub tower_width: f64,
    pub tower_height: f64,
    /// Around the tower, per side.
    pub tower_clearance: f64,
    /// How much shorter the stacker's walls are than the tower. The lid's
    /// lip makes up the rest.
    pub stacker_short: f64,
    pub wall: f64,
    /// The end caps' thickness.
    pub cap: f64,
    /// Each tongue rides in a dovetail groove in the other half's wall.
    pub tongue: f64,
    pub groove_depth: f64,
    /// Undercut angle on the groove's inner side, in degrees.
    pub dovetail: f64,
    /// On the outer edges, and the inner edges at each half's open end.
    pub chamfer: f64,
    /// V-groove along the outside seams between the halves.
    pub reveal: f64,
    /// Between tongue and groove.
    pub slide_clearance: f64,
    /// Chamfer on the tongue tips and groove mouths.
    pub lead_in: f64,
    /// Gap under the lid's walls, so that it's the seam under the lip that
    /// closes.
    pub seat_gap: f64,
    /// How far each pointed end of the lip strip reaches into its notch.
    pub lip_key: f64,
    /// The strip's clearance at each end.
    pub lip_clearance: f64,
    /// How far the crush ribs on its ends' flanks bite.
    pub lip_crush: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            tower_width: 75.0,
            tower_height: 270.0,
            tower_clearance: 0.5,
            stacker_short: 5.0,
            wall: 4.0,
            cap: 2.0,
            tongue: 1.6,
            groove_depth: 2.0,
            dovetail: 30.0,
            chamfer: 1.0,
            reveal: 0.5,
            slide_clearance: 0.2,
            lead_in: 0.6,
            seat_gap: 0.2,
            lip_key: 1.5,
            lip_clearance: 0.1,
            lip_crush: 0.1,
        }
    }
}

/// A convex polygon's sides each moved out by d, its corners kept sharp, in
/// the same order: to loft to from the polygon.
fn grown(points: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = points.len();
    let area: f64 = (0..n)
        .map(|i| points[i].perp_dot(points[(i + 1) % n]))
        .sum();
    let sign = area.signum();
    let normal = |a: DVec2, b: DVec2| (sign * dvec2(b.y - a.y, a.x - b.x)).normalize();
    (0..n)
        .map(|i| {
            let p = points[i];
            let before = normal(points[(i + n - 1) % n], p);
            let after = normal(p, points[(i + 1) % n]);
            p + (before + after) * (d / (1.0 + before.dot(after)))
        })
        .collect()
}

/// The box's measures, worked out from its parameters.
struct Jenga {
    p: Params,
    /// Half the inside's width, and half the outside's.
    h: f64,
    o: f64,
    /// The stacker's walls' top.
    z_s: f64,
    /// The underside of the lid's cap, and its top.
    z_a: f64,
    z_top: f64,
    /// The middle of the right wall, where the lip strip's pointed ends are.
    x_key: f64,
}

impl Jenga {
    fn new(p: &Params) -> Self {
        let h = (p.tower_width + 2.0 * p.tower_clearance) / 2.0;
        let o = h + p.wall;
        let z_a = p.tower_height + p.tower_clearance + p.slide_clearance;
        Self {
            p: p.clone(),
            h,
            o,
            z_s: p.tower_height - p.stacker_short,
            z_a,
            z_top: z_a + p.cap,
            x_key: (h - p.slide_clearance + o) / 2.0,
        }
    }

    // Seam profiles: u (x) runs into the groove from its wall's inner face,
    // s (y) across it, with the dovetail side negative. The tongue's
    // dovetail side runs from its wall's corner at u = -c; the groove's is c
    // from it.

    fn tongue_s(&self, u: f64, c: f64) -> f64 {
        -(u + c) * self.p.dovetail.to_radians().tan()
    }

    fn groove_s(&self, u: f64, c: f64) -> f64 {
        self.tongue_s(u, c) - c / self.p.dovetail.to_radians().cos()
    }

    fn groove_points(&self, c: f64) -> Vec<DVec2> {
        let (gd, tb) = (self.p.groove_depth, self.p.tongue);
        vec![
            dvec2(-EPS, self.groove_s(-EPS, c)),
            dvec2(gd, self.groove_s(gd, c)),
            dvec2(gd, tb + c),
            dvec2(-EPS, tb + c),
        ]
    }

    /// Buried in its wall behind u = -c.
    fn tongue_points(&self, c: f64) -> Vec<DVec2> {
        let (gd, tb) = (self.p.groove_depth, self.p.tongue);
        vec![
            dvec2(-c - 1.0, self.tongue_s(-c - 1.0, c)),
            dvec2(gd - c, self.tongue_s(gd - c, c)),
            dvec2(gd - c, tb),
            dvec2(-c - 1.0, tb),
        ]
    }

    /// Seam 0 is front-right: the groove in the stacker's right wall, the
    /// tongue on the lid's front wall. Seam 1 is back-left: the groove in
    /// the lid's left wall, the tongue on the stacker's back wall.
    fn at_seam(&self, i: u32) -> Placement {
        Placement::turned(DVec3::Z, 180.0 * f64::from(i))
            * Placement::moved(dvec3(self.h, self.h, 0.0))
    }
}

/// One drawing of it.
struct Drawing<'a> {
    of: &'a Jenga,
    draw: &'a Draw,
}

impl Drawing<'_> {
    fn block(&self, x: [f64; 2], y: [f64; 2], z: [f64; 2]) -> Result<Solid, Failed> {
        self.draw
            .block(dvec3(x[0], y[0], z[0]), dvec3(x[1], y[1], z[1]))
    }

    /// Through polygons of as many corners each, at their heights, corner to
    /// corner: the first's winding is the rest's.
    fn through(&self, sections: &[(&[DVec2], f64)]) -> Result<Solid, Failed> {
        let clockwise = Profile::polygon_wound(sections[0].0).1;
        let placed: Vec<_> = sections
            .iter()
            .map(|&(points, z)| {
                let mut points = points.to_vec();
                if clockwise {
                    points.reverse();
                }
                Profile::polygon(&points).on(Plane {
                    origin: z * DVec3::Z,
                    ..Plane::XY
                })
            })
            .collect();
        self.draw.loft(&placed)
    }

    /// A groove from z0 to z1, flared to a lead-in at its mouth, the top or
    /// the bottom, and on past it: to cut with.
    fn groove(&self, z0: f64, z1: f64, mouth_up: bool, c: f64) -> Result<Solid, Failed> {
        let li = self.of.p.lead_in;
        let points = self.of.groove_points(c);
        let wide = grown(&points, li);
        if mouth_up {
            self.through(&[
                (&points, z0),
                (&points, z1 - li),
                (&wide, z1),
                (&wide, z1 + 1.0),
            ])
        } else {
            self.through(&[
                (&wide, z0 - 1.0),
                (&wide, z0),
                (&points, z0 + li),
                (&points, z1),
            ])
        }
    }

    /// A tongue from z0 to z1, narrowed to a lead-in at its leading end: the
    /// top, or the bottom.
    fn tongue(&self, z0: f64, z1: f64, lead_up: bool, c: f64) -> Result<Solid, Failed> {
        let li = self.of.p.lead_in;
        let points = self.of.tongue_points(c);
        let tip = grown(&points, -li / 2.0);
        if lead_up {
            self.through(&[(&points, z0), (&points, z1 - li), (&tip, z1)])
        } else {
            self.through(&[(&tip, z0), (&points, z0 + li), (&points, z1)])
        }
    }

    /// The closed box's outside, chamfered on every edge.
    fn envelope(&self) -> Result<Solid, Failed> {
        let (o, of) = (self.of.o, self.of);
        self.block([-o, o], [-o, o], [-of.p.cap, of.z_top])?
            .chamfer(of.p.chamfer, |_| true)
    }

    /// Cuts a 45° chamfer of size r into the edges along a -> b, which runs
    /// along an axis, with pyramid ends so that cuts meeting at a corner
    /// join cleanly.
    ///
    /// Its section is a square on its corner, which is what two bars share:
    /// each as wide as the square's side, and pointed at both ends.
    fn edge_cut(&self, a: DVec3, b: DVec3, r: f64) -> Result<Solid, Failed> {
        let k = (b - a).abs().max_position();
        let (a, b) = if b[k] < a[k] { (b, a) } else { (a, b) };
        let (along, p, q) = (
            DVec3::AXES[k],
            DVec3::AXES[(k + 1) % 3],
            DVec3::AXES[(k + 2) % 3],
        );
        let length = (b - a).length();
        let w = r / SQRT_2;
        let bar = Profile::polygon(&[
            dvec2(-r, 0.0),
            dvec2(0.0, -w),
            dvec2(length, -w),
            dvec2(length + r, 0.0),
            dvec2(length, w),
            dvec2(0.0, w),
        ]);
        let bars = [(p + q) / SQRT_2, (q - p) / SQRT_2].map(|across| {
            let plane = Plane {
                origin: a,
                x: along,
                y: across,
            };
            let plane = Plane {
                origin: a - w * plane.normal(),
                ..plane
            };
            self.draw.extrude(&bar.clone().on(plane), 2.0 * w)
        });
        let [one, other] = bars;
        one?.common(&other?)
    }

    /// Along every outside seam.
    fn reveals(&self) -> Result<Vec<Solid>, Failed> {
        let (o, z_s) = (self.of.o, self.of.z_s);
        let f = self.of.h - self.of.p.slide_clearance / 2.0;
        let edges = [
            // Front: up the right wall's end, over it, and under the front
            // wall.
            ((f, o, 0.0), (f, o, z_s)),
            ((f, o, z_s), (o, o, z_s)),
            ((-o, o, 0.0), (f, o, 0.0)),
            // Right: under the lip.
            ((o, -o, z_s), (o, o, z_s)),
            // Back: up the left wall's end, under the lip, and under the
            // left wall.
            ((-f, -o, 0.0), (-f, -o, z_s)),
            ((-f, -o, z_s), (o, -o, z_s)),
            ((-o, -o, 0.0), (-f, -o, 0.0)),
            // Left: under the left wall.
            ((-o, -o, 0.0), (-o, o, 0.0)),
        ];
        edges
            .into_iter()
            .map(|(a, b)| self.edge_cut(a.into(), b.into(), self.of.p.reveal))
            .collect()
    }

    fn stacker(&self) -> Result<Solid, Failed> {
        let of = self.of;
        let (h, o, z_s) = (of.h, of.o, of.z_s);
        let (c, cap, gd) = (of.p.slide_clearance, of.p.cap, of.p.groove_depth);
        let body = self.draw.fuse(&[
            self.block([-o, o], [-o, o], [-cap, 0.0])?,
            self.block([-h + c, o], [-o, -h], [-cap, z_s])?,
            self.block([h, o], [-o, o], [-cap, z_s])?,
            self.tongue(-EPS, z_s, true, c)?.placed(&of.at_seam(1))?,
        ])?;
        let mut cuts = vec![self.groove(0.0, z_s, true, c)?.placed(&of.at_seam(0))?];
        cuts.extend(self.reveals()?);
        // Inner top edges of the right and back walls.
        cuts.push(self.edge_cut(dvec3(h, -h, z_s), dvec3(h, h, z_s), of.p.chamfer)?);
        cuts.push(self.edge_cut(dvec3(-h - gd, -h, z_s), dvec3(h, -h, z_s), of.p.chamfer)?);
        body.cut_all(&cuts)?.common(&self.envelope()?)
    }

    /// A pointed end of the lip strip, at the back (side = -1) or the front
    /// (1), from z0 up to the cap: a 45° point, so it prints in the strip
    /// and its notch in the lid.
    fn lip_point(&self, side: f64, z0: f64, shift: f64) -> Result<Solid, Failed> {
        let key = self.of.p.lip_key;
        let at = dvec2(self.of.x_key, side * self.of.h + shift);
        let points = [
            dvec2(-key - EPS, -side * EPS),
            dvec2(0.0, side * key),
            dvec2(key + EPS, -side * EPS),
        ]
        .map(|p| p + at);
        self.draw.prism(&points, z0, self.of.z_a)
    }

    fn lid(&self) -> Result<Solid, Failed> {
        let of = self.of;
        let (h, o, z_s, z_a, z_top) = (of.h, of.o, of.z_s, of.z_a, of.z_top);
        let (c, gd, z_l) = (of.p.slide_clearance, of.p.groove_depth, of.p.seat_gap);
        let body = self.draw.fuse(&[
            self.block([-o, o], [-o, o], [z_a, z_top])?,
            // Lip over the stacker's back and right walls.
            self.block([-o, o], [-o, -h], [z_s, z_top])?,
            self.block([h - c, o], [h, o], [z_s, z_top])?,
            // Front and left walls.
            self.block([-o, h - c], [h, o], [z_l, z_top])?,
            self.block([-o, -h], [-o, o], [z_l, z_top])?,
            self.tongue(z_l, z_top, false, c)?.placed(&of.at_seam(0))?,
        ])?;
        let mut cuts = vec![
            self.groove(z_l, z_s + c, false, c)?
                .placed(&of.at_seam(1))?,
            self.lip_point(-1.0, z_s - EPS, 0.0)?,
            self.lip_point(1.0, z_s - EPS, 0.0)?,
        ];
        cuts.extend(self.reveals()?);
        // Inner bottom edges of the front wall and its tongue, and of the
        // left wall.
        cuts.push(self.edge_cut(dvec3(-h, h, z_l), dvec3(h + gd - c, h, z_l), of.p.chamfer)?);
        cuts.push(self.edge_cut(dvec3(-h, -h, z_l), dvec3(-h, h, z_l), of.p.chamfer)?);
        body.cut_all(&cuts)?.common(&self.envelope()?)
    }

    /// The lip over the stacker's right wall. Ribs along each end's flanks
    /// crush into the notches and center it; they stop short of the top, to
    /// start it.
    fn lip_strip(&self) -> Result<Solid, Failed> {
        let of = self.of;
        let (h, o, z_s, z_a) = (of.h, of.o, of.z_s, of.z_a);
        let (c, lip_c, key) = (of.p.slide_clearance, of.p.lip_clearance, of.p.lip_key);
        let r = 0.4;
        // A flank's gap to its notch, square to it.
        let gap = lip_c / SQRT_2;
        let bite = (gap + of.p.lip_crush - r) / SQRT_2;
        let mut parts = vec![self.block([h - c, o], [-h + lip_c, h - lip_c], [z_s, z_a])?];
        for side in [-1.0, 1.0] {
            let shift = -side * lip_c;
            parts.push(self.lip_point(side, z_s, shift)?);
            for sx in [-1.0, 1.0] {
                let at = dvec2(
                    of.x_key + sx * key / 2.0 + sx * bite,
                    side * (h + key / 2.0 + bite) + shift,
                );
                let plane = Plane {
                    origin: z_s * DVec3::Z,
                    ..Plane::XY
                };
                let rib = Profile::circle(at, r).on(plane);
                parts.push(self.draw.extrude(&rib, z_a - z_s - 1.5)?);
            }
        }
        self.draw
            .fuse(&parts)?
            .cut_all(&self.reveals()?)?
            .common(&self.envelope()?)
    }

    fn tower(&self) -> Result<Solid, Failed> {
        let half = self.of.p.tower_width / 2.0;
        self.block([-half, half], [-half, half], [0.0, self.of.p.tower_height])
    }

    /// A row of d = 2 notches along y from `at`, i + 1 of them, to tell the
    /// coupons apart.
    fn notches(&self, i: usize, length: f64, at: DVec3) -> Result<Vec<Solid>, Failed> {
        (0..=i)
            .map(|n| {
                let middle = at + (5.0 + 3.5 * n as f64) * DVec3::Z;
                let plane = Plane {
                    origin: middle - length / 2.0 * DVec3::Y,
                    x: DVec3::Z,
                    y: DVec3::X,
                };
                self.draw
                    .extrude(&Profile::circle(DVec2::ZERO, 1.0).on(plane), length)
            })
            .collect()
    }

    /// Coupon i's length of grooved wall, outside face on the bed, and
    /// beside it its length of tongued wall, standing.
    fn joint_test(&self) -> Result<Vec<Piece>, Failed> {
        let (back, wall, length) = (12.0, self.of.p.wall, JOINT_LENGTH);
        let mut pieces = Vec::new();
        for (i, c) in JOINT_CLEARANCES.into_iter().enumerate() {
            let at = Placement::moved(i as f64 * (back + wall + 5.0) * DVec3::Y);
            let mut cuts = vec![self.groove(-1.0, length, true, c)?];
            cuts.extend(self.notches(i, 2.0 * wall, dvec3(wall, -back, 0.0))?);
            let grooved = self
                .block([0.0, wall], [-back, wall], [0.0, length])?
                .cut_all(&cuts)?;
            let tongued = self
                .block([-c - back, -c], [0.0, wall], [0.0, length])?
                .fuse(&self.tongue(0.0, length, false, c)?)?
                .cut_all(&self.notches(i, 3.0 * wall, dvec3(-c - back, 0.0, 0.0))?)?;
            let on_bed = at * Placement::moved(wall * DVec3::Z) * Placement::turned(DVec3::Y, 90.0);
            let standing = at
                * Placement::moved(dvec3(-5.0, 0.0, back))
                * Placement::turned(DVec3::Y, -90.0)
                * Placement::moved(c * DVec3::X);
            pieces.push(
                Piece::builder()
                    .solid(grooved.placed(&on_bed)?)
                    .name(format!("groove {c}"))
                    .build(),
            );
            pieces.push(
                Piece::builder()
                    .solid(tongued.placed(&standing)?)
                    .name(format!("tongue {c}"))
                    .build(),
            );
        }
        Ok(pieces)
    }
}

fn object(name: &str, description: &str, draw: Box<DrawFn>) -> Object {
    Object {
        name: name.into(),
        description: description.into(),
        draw,
        count: 1,
        settings: OrcaSettings::default(),
        tuning: Vec::new(),
        skip_audit: Vec::new(),
    }
}

pub struct JengaBox;

impl Project for JengaBox {
    type Params = Params;

    fn name(&self) -> &'static str {
        "jenga-box"
    }

    fn description(&self) -> &'static str {
        "A Jenga box in two three-sided halves that slide together, one of them the stacker"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let wrong = |field: &str, why: &str| {
            Err(Invalid {
                field: field.into(),
                why: why.into(),
            })
        };
        let p = params;
        if p.tongue + p.slide_clearance + p.lead_in >= p.wall {
            return wrong(
                "tongue",
                "with its clearance and lead-in, it's too big for the wall",
            );
        }
        if p.groove_depth + p.lead_in >= p.wall {
            return wrong(
                "groove_depth",
                "with its lead-in, it's too deep for the wall",
            );
        }
        let of = Rc::new(Jenga::new(params));
        // Each on its side at 45° to fit the bed: the stacker on its right,
        // the lid on its left.
        let on_side = |turn: f64| {
            Placement::turned(DVec3::Z, 45.0)
                * Placement::moved(of.o * DVec3::Z)
                * Placement::turned(DVec3::Y, turn)
        };
        let (on_right, on_left) = (on_side(90.0), on_side(-90.0));
        let (stacker, lid, strip, joint, tower) =
            (of.clone(), of.clone(), of.clone(), of.clone(), of.clone());
        Ok(Design {
            objects: vec![
                object(
                    "stacker",
                    "Back and right walls and an end cap",
                    Box::new(move |draw| {
                        let solid = Drawing { of: &stacker, draw }.stacker()?;
                        Ok(vec![
                            Piece::builder()
                                .solid(solid)
                                .name("stacker")
                                .place(on_right)
                                .build(),
                        ])
                    }),
                ),
                object(
                    "lid",
                    "Front and left walls, the other end cap and a lip",
                    Box::new(move |draw| {
                        let solid = Drawing { of: &lid, draw }.lid()?;
                        Ok(vec![
                            Piece::builder()
                                .solid(solid)
                                .name("lid shell")
                                .parent("lid")
                                .place(on_left)
                                .build(),
                        ])
                    }),
                ),
                object(
                    "strip",
                    "The lid's right lip, glued in",
                    Box::new(move |draw| {
                        let solid = Drawing { of: &strip, draw }.lip_strip()?;
                        // Outside face down: on the lid, it would be a
                        // bridge.
                        Ok(vec![
                            Piece::builder()
                                .solid(solid)
                                .name("strip")
                                .parent("lid")
                                .place(Placement::turned(DVec3::Y, 90.0))
                                .build(),
                        ])
                    }),
                ),
                object(
                    "joint",
                    "Dovetail test pieces, one per clearance",
                    Box::new(move |draw| Drawing { of: &joint, draw }.joint_test()),
                ),
            ],
            views: vec![View {
                name: "assembly".into(),
                description: "The box closed, around the tower".into(),
                uses: vec!["stacker".into(), "lid".into(), "strip".into()],
                arrange: Box::new(move |draw, objects| {
                    let mut pieces: Vec<Piece> = ["stacker", "lid", "strip"]
                        .iter()
                        .flat_map(|name| objects[*name].clone())
                        .collect();
                    pieces.push(
                        Piece::builder()
                            .solid(Drawing { of: &tower, draw }.tower()?)
                            .name("tower")
                            .color("burlywood")
                            .build(),
                    );
                    Ok(pieces)
                }),
            }],
            plates: vec![vec!["stacker".into(), "lid".into(), "strip".into()]],
            ..Design::default()
        })
    }
}
