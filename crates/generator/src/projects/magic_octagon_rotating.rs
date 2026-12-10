//! The reeded coin of `designs::coin`, with halves that turn against each
//! other and lock every 45 degrees. Locked, it looks and handles like the
//! glued coin; a strong magnet frees the lock.
//!
//! The halves are held together by a hub: a flanged post, trapped in the
//! gold half's cavity by a ring glued over it, and glued into a socket in
//! the black half. Both glue joints are inside, so the edge shows only the
//! one seam. A steel wave washer (6 x 12 x 0.3) between ring and flange
//! draws the halves together, face on face, so that nothing rattles; the
//! ring stands into the black half to make room for it.
//!
//! The lock comes two ways, to try both:
//!
//! - radial: a printed wedge with a 2x6 steel dowel pin pressed into it lies
//!   across the seam, in a channel of the gold half that narrows toward the
//!   center. A 2x2 magnet inboard of it, glued in a slot of the ring, draws
//!   it in, into one of eight notches in the black half. Channel and notch
//!   are one taper across the seam, so the wedge jams in both halves at once
//!   and leaves no play. A magnet held to the rim at the wedge draws it out,
//!   into the wide of the channel and a groove that runs all the way round.
//! - axial: a printed plunger, a cone with a 3x1 magnet in it, in a sleeve
//!   glued into the gold half. The sleeve's bore and each of the black
//!   half's eight seats are one cone across the seam, so the plunger, drawn
//!   into a seat by the 3x1 magnet beyond it (all eight the same way up),
//!   wedges in both halves at once and leaves no play. The plunger's roof is
//!   the plastic between the magnets. Laying the coin gold face down on a
//!   magnet draws the plunger back, into the wide end of the sleeve; the
//!   magnet has to be the right way up.
//!
//! Assembly: hub into the gold half's cavity, flange down, washer on its
//! stem; glue the ring over them, sparingly and at its outer edge, held down
//! against the washer until it sets, and see that the hub still turns.
//! Radial: glue the magnet into the ring's slot; pin into the wedge, and the
//! wedge in, pin down. Axial: glue the black half's magnets in, and one to
//! the top of the plunger's pocket; plunger into the sleeve from its wide
//! end, and glue the sleeve into the gold half. Then a little gel glue in
//! the black half's socket, and press it on.
//!
//! In a half's own frame the face is at z = 0 and the seam side is up.
//!
//! "radial" and "axial" are the prints, each the coin with its lock, and
//! each has a view of it put together, to cut through or take apart in a CAD
//! program.

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::designs::coin::{
    Coin, D, HALF_COLORS, HALVES, INLAY, Shape, arrow_settings, flipped, half_settings, up,
};
use crate::{
    Design, Draw, Failed, Invalid, Object, OrcaSettings, Piece, Placement, Plane, Printer, Profile,
    Project, Region, Skip, Solid, View,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lock {
    Radial,
    Axial,
}

impl Lock {
    fn name(self) -> &'static str {
        match self {
            Lock::Radial => "radial",
            Lock::Axial => "axial",
        }
    }
}

// Coin

/// Thicker than the glued coin's 2.5, for the washer's height.
const HALF_T: f64 = 3.0;

// Hub

const STEM_D: f64 = 5.6;
const FLANGE_D: f64 = 12.4;
const FLANGE_T: f64 = 0.6;
const RING_D: f64 = 18.0;
const RING_T: f64 = 0.6;
/// How much of the ring is in the gold half; the rest stands into the black.
const RING_DOWN: f64 = 0.2;
/// The wave washer, and the height it is squeezed to, between ring and
/// flange: lower presses the halves together harder. As measured, and
/// squeezed about half of the way to flat.
const WASHER_ID: f64 = 6.1;
const WASHER_OD: f64 = 11.82;
const WASHER_T: f64 = 0.3;
const WASHER_FREE: f64 = 1.8;
const SPRING_H: f64 = 1.0;
/// What is glued into the gold half sits this far under the seam, clear of
/// the other half.
const RING_SINK: f64 = 0.05;
/// Under the flange, and around the stem and the ring.
const PLAY: f64 = 0.1;
/// How far the stem goes into the black half, from the seam.
const SOCKET_DEPTH: f64 = 2.0;
const SOCKET_C: f64 = 0.15;
/// A wider mouth on the socket, to stop glue creeping up the stem.
const TRAP: f64 = 0.5;
const TRAP_DEPTH: f64 = 0.3;
const RIBS: u32 = 3;
const RIB_W: f64 = 0.8;
const RIB_PRESS: f64 = 0.1;
const STEM_CHAMFER: f64 = 0.3;

// Lock

/// How the sides of the wedge and of the plunger lean, in degrees. Steeper
/// is less fussy about the print's size, but lets a twist push them out.
const TAPER: f64 = 12.0;

// Radial lock

const PIN_D: f64 = 2.0;
const PIN_L: f64 = 6.0;
/// How far the wedge moves, and how far it reaches into a notch.
const TRAVEL: f64 = 1.2;
/// From the magnet to the wedge and its pin, seated: sets how hard it is
/// held.
const HOLD_GAP: f64 = 0.6;
const HOLD_D: f64 = 2.0;
const HOLD_L: f64 = 2.0;
/// The wedge: beside the pin at its narrow end, beyond the pin at its wide
/// one, and how far it stands into each half. The pin lies under a roof, in
/// the gold half's side.
const WEDGE_WALL: f64 = 0.6;
const WEDGE_END: f64 = 0.6;
const WEDGE_UP: f64 = 1.0;
const WEDGE_DOWN: f64 = 1.6;
/// Added to the width of the channel and the notches. A tenth here moves
/// where the wedge stops by a quarter of a millimeter: wider seats it
/// further in.
const WEDGE_FIT: f64 = 0.0;
/// Each side of the magnet.
const LOCK_C: f64 = 0.1;
/// More room where the other half only has to clear what turns past.
const SWEEP_C: f64 = 0.2;
/// Where the wedge is, from the gold arrow: behind its tail.
const PIN_A: f64 = 180.0;

// Axial lock

/// The magnets: the plunger's, and the eight that hold it.
const APIN_D: f64 = 3.0;
const APIN_T: f64 = 1.0;
const AHOLD_D: f64 = 3.0;
const AHOLD_T: f64 = 1.0;
/// How wide the cone is at the seam.
const CONE_D0: f64 = 4.3;
/// Added to the width of the sleeve's bore and of the seats. A tenth here
/// moves where the plunger stops by a quarter of a millimeter: wider seats
/// it deeper.
const CONE_FIT: f64 = 0.0;
/// How far the plunger reaches across the seam, and how much further it
/// could.
const ENGAGE: f64 = 0.7;
const SEAT_EXTRA: f64 = 0.25;
/// Over the plunger's magnet: the plastic between it and the one that holds
/// it.
const ROOF: f64 = 0.4;
const SLEEVE_WALL: f64 = 0.8;
/// What the gold half keeps under the sleeve, over the arrow's inlay.
const FLOOR_A: f64 = 0.45;
const APIN_R: f64 = 13.0;
/// Behind the gold arrow's tail, as the wedge is.
const APIN_A: f64 = 180.0;

/// Every 45 degrees the halves' bumps line up again.
const STEPS: u32 = 8;

const EPS: f64 = 0.01;

const SEAT_R: f64 = RING_D / 2.0 + PLAY;
/// The black half's room for the ring.
const RECESS_B: f64 = RING_T - RING_DOWN + PLAY;
const CAV_R: f64 = FLANGE_D / 2.0 + 3.0 * PLAY;
const CAV_DEPTH: f64 = RING_DOWN + SPRING_H + FLANGE_T + PLAY;
const STEM_L: f64 = RING_DOWN + SPRING_H + SOCKET_DEPTH;
const LOCK_R: f64 = SEAT_R + HOLD_GAP;
const HOLD_IN: f64 = SEAT_R - HOLD_L - 2.0 * LOCK_C;
const FREE_R: f64 = LOCK_R + TRAVEL;
const WEDGE_L: f64 = PIN_L + WEDGE_END;
const WEDGE_H: f64 = WEDGE_UP + WEDGE_DOWN;
const POCKET_DEPTH: f64 = HALF_T - INLAY - FLOOR_A;
const SLEEVE_H: f64 = POCKET_DEPTH - RING_SINK;
/// Drawn back, the plunger stands on the pocket's floor, clear of the seam.
const PLUNGER_H: f64 = POCKET_DEPTH - 0.15;
/// Where its base is when it is seated.
const SEATED: f64 = PLUNGER_H - ENGAGE;
const SEAT_DEPTH_B: f64 = ENGAGE + SEAT_EXTRA;

fn slope() -> f64 {
    TAPER.to_radians().tan()
}

/// The wedge's width, seated, this far from the center.
fn wedge_w(r: f64) -> f64 {
    PIN_D + 2.0 * WEDGE_WALL + 2.0 * (r - LOCK_R) * slope()
}

/// What its outer corners sweep, drawn out.
fn sweep_r() -> f64 {
    (FREE_R + WEDGE_L).hypot(wedge_w(LOCK_R + WEDGE_L) / 2.0) + SWEEP_C
}

/// The cone's width, this far from the seam into the gold half.
fn cone_d(s: f64) -> f64 {
    CONE_D0 + 2.0 * s * slope()
}

fn sleeve_d() -> f64 {
    cone_d(POCKET_DEPTH) + CONE_FIT + 2.0 * SLEEVE_WALL
}

/// What the measures above have to leave, or nothing fits.
fn check() -> Result<(), &'static str> {
    // The thinnest floors, all over an arrow's inlay: under the cavity, and
    // under the axial lock's magnets. The sleeve's is `FLOOR_A`.
    let floor_hub = (HALF_T - INLAY - CAV_DEPTH).min(HALF_T - INLAY - SOCKET_DEPTH);
    let floor_hold = HALF_T - INLAY - SEAT_DEPTH_B - AHOLD_T - 0.05;
    let needs = [
        (
            WASHER_ID > STEM_D && FLANGE_D >= WASHER_OD,
            "the washer doesn't fit the hub",
        ),
        (
            WASHER_T < SPRING_H && SPRING_H < WASHER_FREE,
            "the washer isn't squeezed, or is crushed",
        ),
        (
            floor_hub >= 0.4 - EPS,
            "the cavity leaves too little under the arrow",
        ),
        (
            floor_hold >= 0.4 - EPS,
            "the magnets leave too little under them",
        ),
        (
            APIN_R - sleeve_d() / 2.0 >= SEAT_R + 0.4,
            "the sleeve is too near the ring",
        ),
        (
            cone_d(SEATED - PLUNGER_H + ROOF) >= APIN_D + 1.0,
            "the plunger's wall is too thin",
        ),
        (
            HOLD_IN >= CAV_R + 0.4 - EPS,
            "the magnet's slot breaks into the cavity",
        ),
        (
            sweep_r() + 1.5 <= D / 2.0,
            "the wedge's groove is too near the rim",
        ),
    ];
    match needs.iter().find(|(holds, _)| !holds) {
        Some((_, why)) => Err(why),
        None => Ok(()),
    }
}

/// The halves turn on each other, so a chamfer either side of the seam
/// hides what they're out by.
fn coin() -> Coin {
    Coin::builder()
        .shape(Shape::Knurled)
        .half_t(HALF_T)
        .seam_chamfer(0.2)
        .build()
}

fn disc(at: DVec2, r: f64) -> Profile {
    Profile::circle(at, r)
}

/// Between two circles about the center.
fn band(r0: f64, r1: f64) -> Profile {
    let outline = |r: f64| disc(DVec2::ZERO, r).regions.remove(0).outline;
    Profile {
        regions: vec![Region {
            outline: outline(r1),
            holes: vec![outline(r0)],
        }],
    }
}

/// From x0 to x1 along +x, w wide.
fn box_2d(x0: f64, x1: f64, w: f64) -> Profile {
    Profile::polygon(&[
        dvec2(x0, -w / 2.0),
        dvec2(x1, -w / 2.0),
        dvec2(x1, w / 2.0),
        dvec2(x0, w / 2.0),
    ])
}

/// The wedge's outline along +x, seated, from r0 to r1; `fit` wider.
fn taper_2d(r0: f64, r1: f64, fit: f64) -> Profile {
    let w = |r: f64| (wedge_w(r) + fit) / 2.0;
    Profile::polygon(&[
        dvec2(r0, -w(r0)),
        dvec2(r1, -w(r1)),
        dvec2(r1, w(r1)),
        dvec2(r0, w(r0)),
    ])
}

/// Where something at +x is, turned about the center.
fn turned(degrees: f64, x: f64) -> DVec2 {
    x * DVec2::from_angle(degrees.to_radians())
}

fn drawing(draw: &Draw) -> Drawing<'_> {
    Drawing { draw, coin: coin() }
}

/// One drawing of it.
struct Drawing<'a> {
    draw: &'a Draw,
    coin: Coin,
}

impl Drawing<'_> {
    // Cut from the seam side of a half

    fn bore(&self, at: DVec2, r: f64, depth: f64) -> Result<Solid, Failed> {
        up(self.draw, &disc(at, r), HALF_T - depth, depth + 1.0)
    }

    /// About `at`, from d0 wide at z0 to d1 at h above it, to cut: drawn on
    /// a millimeter past that, and `below` past z0, at the same slope.
    fn cone(&self, at: DVec3, d0: f64, d1: f64, h: f64, below: f64) -> Result<Solid, Failed> {
        let k = (d1 - d0) / h / 2.0;
        let section = |z: f64| {
            disc(at.truncate(), d0 / 2.0 + z * k).on(Plane {
                origin: (at.z + z) * DVec3::Z,
                ..Plane::XY
            })
        };
        self.draw.loft(&[section(-below), section(h + 1.0)])
    }

    // The halves

    /// The gold half: the hub's cavity and the ring's seat, and the lock's
    /// moving part.
    fn half_a(&self, lock: Lock) -> Result<Solid, Failed> {
        let draw = self.draw;
        let mut cuts = vec![
            up(draw, &self.coin.arrow_2d(0)?, -1.0, 1.0 + INLAY)?,
            self.bore(DVec2::ZERO, CAV_R, CAV_DEPTH)?,
            self.bore(DVec2::ZERO, SEAT_R, RING_DOWN)?,
        ];
        match lock {
            Lock::Radial => {
                let channel = taper_2d(SEAT_R - EPS, FREE_R + WEDGE_L + LOCK_C, WEDGE_FIT);
                cuts.push(up(
                    draw,
                    &channel.turned(PIN_A),
                    HALF_T - WEDGE_DOWN - 0.05,
                    WEDGE_DOWN + 1.0,
                )?);
                let slot = box_2d(HOLD_IN, SEAT_R, HOLD_D + 2.0 * LOCK_C);
                cuts.push(up(
                    draw,
                    &slot.turned(PIN_A),
                    HALF_T - HOLD_D / 2.0 - LOCK_C,
                    HOLD_D,
                )?);
            }
            Lock::Axial => {
                let at = turned(APIN_A, APIN_R);
                cuts.push(self.bore(at, sleeve_d() / 2.0 + 0.05, POCKET_DEPTH)?);
            }
        }
        self.coin.blank(draw)?.cut_all(&cuts)
    }

    /// The stem's socket, crush ribs below a glue trap, under the ring's
    /// room: each to cut, and on up out of the half.
    fn socket(&self) -> Result<Vec<Solid>, Failed> {
        let r = STEM_D / 2.0 + SOCKET_C;
        let rib_h = SOCKET_DEPTH - RECESS_B - TRAP_DEPTH;
        let mut ribbed = disc(DVec2::ZERO, r);
        for k in 0..RIBS {
            let rib = box_2d(
                STEM_D / 2.0 - RIB_PRESS,
                STEM_D / 2.0 - RIB_PRESS + 1.0,
                RIB_W,
            );
            ribbed = ribbed.difference(&rib.turned(f64::from(k) * 360.0 / f64::from(RIBS)))?;
        }
        Ok(vec![
            up(
                self.draw,
                &ribbed,
                HALF_T - SOCKET_DEPTH,
                SOCKET_DEPTH + 1.0,
            )?,
            self.bore(DVec2::ZERO, r, SOCKET_DEPTH - rib_h)?,
            self.bore(DVec2::ZERO, r + TRAP, RECESS_B + TRAP_DEPTH)?,
            self.bore(DVec2::ZERO, SEAT_R + SWEEP_C, RECESS_B)?,
        ])
    }

    /// The black half, in its own frame. What locks is the same every 45
    /// degrees, so its being flipped over is no matter.
    fn half_b(&self, lock: Lock) -> Result<Solid, Failed> {
        let draw = self.draw;
        let mut cuts = vec![up(draw, &self.coin.arrow_2d(1)?, -1.0, 1.0 + INLAY)?];
        cuts.extend(self.socket()?);
        let step = 360.0 / f64::from(STEPS);
        match lock {
            Lock::Radial => {
                // Round the magnet, which stands half out of the ring.
                let hold = band(HOLD_IN - SWEEP_C, SEAT_R + SWEEP_C);
                cuts.push(up(draw, &hold, HALF_T - HOLD_D / 2.0 - SWEEP_C, HOLD_D)?);
                // Round the wedge, drawn out, and the notches it's drawn
                // into.
                let (from, height) = (HALF_T - WEDGE_UP - SWEEP_C, WEDGE_UP + 1.0);
                cuts.push(up(draw, &band(FREE_R - EPS, sweep_r()), from, height)?);
                let notch = taper_2d(SEAT_R, FREE_R, WEDGE_FIT);
                for i in 0..STEPS {
                    let notch = notch.turned(PIN_A + f64::from(i) * step);
                    cuts.push(up(draw, &notch, from, height)?);
                }
            }
            Lock::Axial => {
                for i in 0..STEPS {
                    // At the lock's seat i, in the black half's frame.
                    let at = turned(-APIN_A + f64::from(i) * step, APIN_R);
                    cuts.push(self.cone(
                        at.extend(HALF_T - SEAT_DEPTH_B),
                        cone_d(-SEAT_DEPTH_B) + CONE_FIT,
                        cone_d(0.0) + CONE_FIT,
                        SEAT_DEPTH_B,
                        0.0,
                    )?);
                    cuts.push(self.bore(
                        at,
                        AHOLD_D / 2.0 + 0.05,
                        SEAT_DEPTH_B + AHOLD_T + 0.05,
                    )?);
                }
            }
        }
        self.coin.blank(draw)?.cut_all(&cuts)
    }

    // The hardware, each as printed

    /// Roof down, the pin's slot open above, and open at the narrow end,
    /// where the pin's end faces the magnet.
    fn wedge(&self) -> Result<Solid, Failed> {
        let body = up(
            self.draw,
            &taper_2d(LOCK_R, LOCK_R + WEDGE_L, 0.0),
            0.0,
            WEDGE_H,
        )?;
        let slot = box_2d(LOCK_R - 1.0, LOCK_R + PIN_L + 0.1, PIN_D);
        body.cut(&up(self.draw, &slot, WEDGE_H - PIN_D - 0.05, PIN_D + 1.0)?)
    }

    /// As it sits in the gold half: wide end down.
    fn sleeve(&self) -> Result<Solid, Failed> {
        let bore = self.cone(
            DVec3::ZERO,
            cone_d(POCKET_DEPTH) + CONE_FIT,
            cone_d(RING_SINK) + CONE_FIT,
            SLEEVE_H,
            1.0,
        )?;
        self.cylinder(sleeve_d(), SLEEVE_H)?.cut(&bore)
    }

    /// Wide end down. Its magnet goes to the top of its pocket.
    fn plunger(&self) -> Result<Solid, Failed> {
        let section = |z: f64| {
            disc(DVec2::ZERO, cone_d(SEATED) / 2.0 - z * slope()).on(Plane {
                origin: z * DVec3::Z,
                ..Plane::XY
            })
        };
        let body = self.draw.loft(&[section(0.0), section(PLUNGER_H)])?;
        let pocket = disc(DVec2::ZERO, APIN_D / 2.0 + 0.05);
        body.cut(&up(self.draw, &pocket, -1.0, PLUNGER_H - ROOF + 1.0)?)
    }

    /// One flat side down. The radial lock's magnet goes through it.
    fn ring(&self, lock: Lock) -> Result<Solid, Failed> {
        let mut shape = band(STEM_D / 2.0 + PLAY, RING_D / 2.0);
        if lock == Lock::Radial {
            let slot = box_2d(HOLD_IN, HOLD_IN + RING_D, HOLD_D + 2.0 * LOCK_C);
            shape = shape.difference(&slot.turned(PIN_A))?;
        }
        up(self.draw, &shape, 0.0, RING_T)
    }

    /// Flange down.
    fn hub(&self) -> Result<Solid, Failed> {
        let top = FLANGE_T + STEM_L;
        let stem = self
            .cylinder(STEM_D, top)?
            .chamfer(STEM_CHAMFER, |edge| (edge.middle.z - top).abs() < 1e-6)?;
        self.cylinder(FLANGE_D, FLANGE_T)?.fuse(&stem)
    }

    /// Squeezed to `SPRING_H`.
    fn washer(&self) -> Result<Solid, Failed> {
        up(
            self.draw,
            &band(WASHER_ID / 2.0, WASHER_OD / 2.0),
            0.0,
            SPRING_H,
        )
    }

    fn cylinder(&self, d: f64, h: f64) -> Result<Solid, Failed> {
        up(self.draw, &disc(DVec2::ZERO, d / 2.0), 0.0, h)
    }

    /// What's printed, each where it sits and where it's printed: both
    /// halves face down, their arrows, and the lock's parts beside them.
    fn printed(&self, lock: Lock) -> Result<Vec<Piece>, Failed> {
        let gold = HALF_COLORS[0];
        // Put together, each half's face at z = 0, the gold's down and the
        // black's up.
        let sits = [Placement::IDENTITY, flipped(2.0 * HALF_T)];
        let bed = |x: f64, y: f64| Placement::moved(dvec3(x * (D + 5.0), -y * (D + 5.0), 0.0));
        let up_by = |z: f64| Placement::moved(z * DVec3::Z);
        let mut pieces = Vec::new();
        for (i, half) in [self.half_a(lock)?, self.half_b(lock)?]
            .into_iter()
            .enumerate()
        {
            pieces.push(
                Piece::builder()
                    .solid(half)
                    .name(format!("half {i}"))
                    .color(HALF_COLORS[i])
                    .parent(HALVES[i])
                    .at(sits[i])
                    .place(bed(i as f64, 0.0))
                    .settings(half_settings(self.coin.shape))
                    .build(),
            );
        }
        for i in 0..2 {
            pieces.push(
                Piece::builder()
                    .solid(self.coin.arrow(self.draw, i)?)
                    .name(format!("arrow {i}"))
                    .color(HALF_COLORS[1 - i])
                    .parent(HALVES[i])
                    .at(sits[i])
                    .place(bed(i as f64, 0.0))
                    .settings(arrow_settings(self.coin.angles[i]))
                    .build(),
            );
        }
        let part = |solid: Solid, name: &str, at: Placement, place: Placement| {
            Piece::builder()
                .solid(solid)
                .name(name)
                .color(gold)
                .parent("lock")
                .at(at)
                .place(place)
                .build()
        };
        pieces.push(part(
            self.ring(lock)?,
            "ring",
            up_by(HALF_T - RING_DOWN),
            bed(0.0, 0.75),
        ));
        pieces.push(part(
            self.hub()?,
            "hub",
            up_by(HALF_T - CAV_DEPTH + PLAY),
            bed(1.0, 0.75),
        ));
        match lock {
            Lock::Radial => {
                let at = Placement::turned(DVec3::Z, PIN_A)
                    * up_by(HALF_T + WEDGE_UP)
                    * Placement::turned(DVec3::X, 180.0);
                let place = bed(0.5, 0.75)
                    * Placement::turned(DVec3::Z, 90.0)
                    * Placement::moved(-LOCK_R * DVec3::X);
                pieces.push(part(self.wedge()?, "wedge", at, place));
            }
            Lock::Axial => {
                let on = Placement::turned(DVec3::Z, APIN_A) * Placement::moved(APIN_R * DVec3::X);
                pieces.push(part(
                    self.sleeve()?,
                    "sleeve",
                    on * up_by(HALF_T - POCKET_DEPTH),
                    bed(0.3, 0.75),
                ));
                pieces.push(part(
                    self.plunger()?,
                    "plunger",
                    on * up_by(HALF_T - SEATED),
                    bed(0.6, 0.75),
                ));
            }
        }
        Ok(pieces)
    }

    /// What's bought, where it sits, to show: the washer, and the lock's pin
    /// and magnets.
    fn bought(&self, lock: Lock) -> Result<Vec<Piece>, Failed> {
        let (steel, magnet) = ("silver", "dimgray");
        let part = |solid: Solid, name: &str, color: &str, at: Placement| {
            Piece::builder()
                .solid(solid)
                .name(name)
                .color(color)
                .parent("lock")
                .at(at)
                .build()
        };
        let moved = |x: f64, z: f64| Placement::moved(dvec3(x, 0.0, z));
        let washer_at = moved(0.0, HALF_T - RING_DOWN - SPRING_H);
        let mut pieces = vec![part(self.washer()?, "washer", steel, washer_at)];
        match lock {
            Lock::Radial => {
                let on = Placement::turned(DVec3::Z, PIN_A) * moved(0.0, HALF_T);
                let along_x = Placement::turned(DVec3::Y, 90.0);
                let pin_z = PIN_D / 2.0 + 0.05 - WEDGE_DOWN;
                pieces.push(part(
                    self.cylinder(PIN_D, PIN_L)?,
                    "pin",
                    steel,
                    on * moved(LOCK_R, pin_z) * along_x,
                ));
                pieces.push(part(
                    self.cylinder(HOLD_D, HOLD_L)?,
                    "magnets",
                    magnet,
                    on * moved(SEAT_R - HOLD_L, 0.0) * along_x,
                ));
            }
            Lock::Axial => {
                let pin = self.cylinder(APIN_D, APIN_T)?.placed(
                    &(Placement::turned(DVec3::Z, APIN_A)
                        * moved(APIN_R, HALF_T + ENGAGE - ROOF - APIN_T)),
                )?;
                // The black half's, one at each of its seats.
                let hold = self.cylinder(AHOLD_D, AHOLD_T)?;
                let mut all = vec![pin];
                for i in 0..STEPS {
                    let turn = APIN_A + f64::from(i) * 360.0 / f64::from(STEPS);
                    all.push(hold.placed(
                        &(Placement::turned(DVec3::Z, turn) * moved(APIN_R, HALF_T + SEAT_DEPTH_B)),
                    )?);
                }
                pieces.push(part(
                    self.draw.fuse(&all)?,
                    "magnets",
                    magnet,
                    Placement::IDENTITY,
                ));
            }
        }
        Ok(pieces)
    }
}

/// Nothing to set: the coin is as it is.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {}

pub struct MagicOctagonRotating;

impl Project for MagicOctagonRotating {
    type Params = Params;

    fn name(&self) -> &'static str {
        "magic-octagon-rotating"
    }

    fn description(&self) -> &'static str {
        "The Magic Octagon's coin with halves that turn on each other and lock every 45 \
         degrees, two ways"
    }

    fn design(&self, _: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        check().map_err(|why| Invalid {
            field: String::new(),
            why: why.into(),
        })?;
        let locks = [Lock::Radial, Lock::Axial];
        Ok(Design {
            objects: locks
                .map(|lock| Object {
                    name: lock.name().into(),
                    description: format!("The {} lock's coin, face down", lock.name()),
                    draw: Box::new(move |draw| drawing(draw).printed(lock)),
                    count: 1,
                    settings: OrcaSettings::default(),
                    tuning: Vec::new(),
                    // As the glued coins aren't: their edges are as
                    // they're meant.
                    skip_audit: vec![Skip::anywhere("A coin's edges are as they're meant")],
                })
                .into(),
            views: locks
                .map(|lock| View {
                    name: format!("{}-assembly", lock.name()),
                    description: "Locked, with what's bought".into(),
                    uses: vec![lock.name().into()],
                    arrange: Box::new(move |draw, coins| {
                        let mut pieces = coins[lock.name()].clone();
                        pieces.extend(drawing(draw).bought(lock)?);
                        Ok(pieces)
                    }),
                })
                .into(),
            plates: locks.map(|lock| vec![lock.name().to_string()]).into(),
            ..Design::default()
        })
    }
}
