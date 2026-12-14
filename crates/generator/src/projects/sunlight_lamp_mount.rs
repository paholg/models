//! A drop-on wall mount for a light therapy lamp with a 100 mm VESA pattern.
//!
//! A bracket is screwed to the wall wherever the lamp is wanted. The bracket
//! is a rail: a shelf that ends in an upright with a round bead along its
//! top. The lamp carries a hook that opens downward, with a mouth much wider
//! than the bead. The lamp is lowered until the hook lands on the bead, and
//! let go. The lamp's weight then turns the lamp about the bead until the
//! bottom edge of the lamp's back rests on the wall. So the wall sets the
//! pitch, and how far the bead is from the wall sets how steep the pitch is.
//!
//! A second kind of bracket is for a place where a ledge sticks out from the
//! wall under the lamp. The bottom edge of the lamp's back rests on the ledge
//! there, and that bracket holds its bead where the lamp then hangs upright.
//! The same hook goes on both kinds.
//!
//! The lamp's side is two prints. A plate is screwed into the recess on the
//! lamp's back with the four VESA screws. The hook goes through the plate
//! from the lamp's side, and the hook's flange is trapped between the plate
//! and the lamp, so the hook needs no glue.
//!
//! The bracket and the hook are each one outline, extruded sideways, and
//! print on their sides. Their layers then lie in the plane that they bend
//! in. The plate prints flat.
//!
//! x is right, y is out from the wall, z is up. The wall is at y = 0, and
//! the bracket's bottom is at z = 0. The bracket and the hook are drawn
//! there, with the lamp at rest. The lamp is drawn in a frame of its own,
//! with the lamp upright: x is right, y is from the bead's axis toward the
//! lamp, and z is up from the bead's axis. `Mount::on_wall` pitches that
//! frame down and puts it on the bead. The plate is drawn as it prints, and
//! `Mount::plate_up` stands it in the lamp's frame.

use std::rc::Rc;

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Edge, Failed, Invalid, Object, OrcaSettings, Outline, Piece, Placement, Plane,
    Printer, Profile, Project, Region, Segment, Skip, Solid, View,
};

// Bracket

const WALL_T: f64 = 4.0;
const BRACKET_W: f64 = 90.0;
/// The radius of the bead that the hook sits on. The upright under the bead
/// is as thick as the bead.
const BEAD_R: f64 = 5.0;
/// How far the shelf's top is below the bead's axis. The hook's leg ends
/// above it.
const SHELF_DROP: f64 = 14.0;
const SHELF_T: f64 = 8.0;
/// How far the bracket's side toward the lamp leans back under the bead, in
/// degrees from upright.
const UNDERCUT: f64 = 12.0;
/// The wall screws are this far above the bead's top and below the shelf,
/// where a screwdriver reaches them.
const SCREW_OFF: f64 = 9.0;
/// The bracket's back reaches this far past each screw.
const SCREW_EDGE: f64 = 11.0;
/// The wall screws are #8 flat head wood screws. Their heads sit flush with
/// the front of the bracket's back.
const SCREW_D: f64 = 4.6;
const SCREW_HEAD_D: f64 = 8.6;
const SCREW_HEAD_ANGLE: f64 = 82.0;

// Hook

const HOOK_W: f64 = 40.0;
/// The gap between the bead and the hook's saddle.
const SADDLE_CLEAR: f64 = 0.4;
/// The thickness of the hook over the bead, and of the leg behind the bead.
const LEG_T: f64 = 5.0;
/// How far the leg leans toward the wall as it goes down, in degrees from
/// upright. The lean is one side of the hook's mouth.
const LEG_LEAN: f64 = 30.0;
/// How far the leg reaches below the bead's axis. The lamp has to be lifted
/// by this and the bead's radius to come off.
const LEG_DROP: f64 = 8.5;
/// The hook's side toward the lamp goes straight down from the bead's axis
/// by this much, then widens by `MOUTH_FLARE` at 45 degrees. That is the
/// other side of the mouth.
const MOUTH_STRAIGHT: f64 = 3.0;
const MOUTH_FLARE: f64 = 5.0;
/// From the bead's axis to the lamp's back, square to the lamp's back.
const HOOK_OUT: f64 = 15.0;
/// The hook's flange, which is trapped between the plate and the lamp.
const FLANGE_T: f64 = 3.0;
const FLANGE_REACH: f64 = 8.0;
/// How far the bead's axis is above the center of the VESA holes, along the
/// lamp's back.
const PIVOT_UP: f64 = 36.0;
/// The least gap between the leg and the bracket's back.
const LEG_ROOM: f64 = 3.0;

// Plate

const VESA: f64 = 100.0;
/// The diameter of the plate's holes, which clear the M4 VESA screws.
const VESA_D: f64 = 4.5;
/// The plate's corners are rounded more than the recess's, which measure
/// about 5 mm, so that the plate's corners clear them.
const PLATE_CORNER: f64 = 8.0;

const EDGE_CHAMFER: f64 = 0.6;
/// The chamfer on the edges that print on the bed, where the first layer
/// spreads outward.
const SMALL_CHAMFER: f64 = 0.4;
/// The radius that the outlines' corners are rounded to.
const ROUND: f64 = 0.8;
/// The radius of the hook's inside corners, where the plate fits.
const INSIDE_ROUND: f64 = 0.3;

/// The width and the thickness of the lamp shown in the assembly view.
/// Nothing that is printed depends on them.
const LAMP_W: f64 = 400.0;
const LAMP_T: f64 = 40.0;

/// The lamp, the pitch, and how the prints fit each other.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// How far the lamp leans down from upright when it rests on the wall,
    /// in degrees. The bracket holds its bead far enough from the wall to
    /// give this pitch.
    #[schemars(range(min = 5.0, max = 30.0))]
    pub pitch: f64,
    /// How far the lamp reaches below the center of the VESA holes, down to
    /// the bottom edge of its back, which rests on the wall. How far the
    /// bracket holds its bead from the wall is worked out from this distance
    /// and the pitch.
    pub lamp_below: f64,
    /// How far the lamp reaches above the center of the VESA holes. Only
    /// the lamp shown in the assembly view depends on this distance.
    pub lamp_above: f64,
    /// The thickness of a felt pad stuck on the bottom edge of the lamp's
    /// back, if there is one.
    pub pad: f64,
    /// The width of the square recess on the lamp's back that the VESA
    /// holes are in.
    #[schemars(range(min = 116.0, max = 200.0))]
    pub recess: f64,
    /// The depth of that recess. The plate is this thick, so the plate ends
    /// up flush with the lamp's back.
    #[schemars(range(min = 6.0, max = 15.0))]
    pub recess_depth: f64,
    /// The gap between the plate and the recess, on each side.
    pub recess_clear: f64,
    /// The gap around the hook where it goes through the plate.
    pub hook_clear: f64,
    /// How many brackets to print: one for each place where the lamp leans
    /// on the wall.
    #[schemars(range(min = 1, max = 8))]
    pub brackets: u32,
    /// How far a ledge under the lamp sticks out from the wall. The bottom
    /// edge of the lamp's back rests on the ledge, and a ledge bracket holds
    /// the lamp upright, with its back this far from the wall.
    pub ledge: f64,
    /// How many ledge brackets to print: one for each place where the lamp
    /// hangs upright against such a ledge.
    #[schemars(range(min = 0, max = 8))]
    pub ledge_brackets: u32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            pitch: 30.0,
            // The recess is 120 mm wide, and its bottom is 58 mm above the
            // bottom edge of the lamp's back. The lamp is 330 mm tall.
            lamp_below: 118.0,
            lamp_above: 212.0,
            pad: 0.0,
            recess: 120.0,
            recess_depth: 7.0,
            recess_clear: 1.0,
            hook_clear: 0.15,
            brackets: 1,
            ledge: 35.0,
            ledge_brackets: 1,
        }
    }
}

/// Whether every point of an edge satisfies `on`.
fn all(edge: &Edge, on: impl Fn(DVec3) -> bool) -> bool {
    on(edge.middle) && edge.ends.into_iter().all(on)
}

/// Whether an edge lies at this height.
fn level(edge: &Edge, z: f64) -> bool {
    all(edge, |p| (p.z - z).abs() < 1e-6)
}

/// A plane at `origin` that faces +x. A profile's x runs along y there, and
/// the profile's y runs up.
fn facing_x(origin: DVec3) -> Plane {
    Plane {
        origin,
        x: DVec3::Y,
        y: DVec3::Z,
    }
}

/// A plane at `origin` that faces +y. A profile's x runs up there, and the
/// profile's y runs along x.
fn facing_y(origin: DVec3) -> Plane {
    Plane {
        origin,
        x: DVec3::Z,
        y: DVec3::X,
    }
}

fn level_plane(z: f64) -> Plane {
    Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    }
}

/// An outline through these corners, counter-clockwise. A corner given with
/// a center is reached by an arc about that center, clockwise if the flag is
/// set, and the others by lines. The outline closes with a line.
fn outline(start: DVec2, corners: &[(DVec2, Option<(DVec2, bool)>)]) -> Profile {
    let mut segments: Vec<Segment> = corners
        .iter()
        .map(|&(to, arc)| match arc {
            Some((center, clockwise)) => Segment::Arc {
                to,
                center,
                clockwise,
            },
            None => Segment::Line { to },
        })
        .collect();
    segments.push(Segment::Line { to: start });
    Profile {
        regions: vec![Region {
            outline: Outline { start, segments },
            holes: Vec::new(),
        }],
    }
}

/// The hook's outline, as its corners in y and z about the bead's axis, with
/// the lamp at rest.
struct Hook {
    /// Where the mouth's flare ends, on the lamp's side.
    mouth: DVec2,
    /// The corner where the hook's underside meets the plate.
    plate: DVec2,
    /// The stem through the plate, and the flange behind it, from the
    /// underside round to the top.
    behind: [DVec2; 6],
    /// Where the hook's flat top leaves its round top. The flat top runs
    /// square to the lamp's back from there, so that it goes on into the
    /// stem without a corner.
    top: DVec2,
    /// The leg: where its outside leaves the round top, its tip's outer and
    /// inner corners, and where its inside meets the saddle.
    leg: [DVec2; 4],
    /// The saddle's end on the lamp's side, and where the mouth's flare
    /// starts below it.
    saddle: [DVec2; 2],
    /// How far the stem reaches along the lamp's back, from and to, measured
    /// up from the bead's axis.
    stem: [f64; 2],
}

/// The mount's dimensions, worked out from its parameters.
struct Mount {
    p: Params,
    /// The bead's axis runs along x through this point.
    bead: DVec3,
    /// The axis of a ledge bracket's bead runs along x through this point.
    ledge_bead: DVec3,
    hook: Hook,
    plate_w: f64,
    plate_t: f64,
}

impl Mount {
    fn new(p: &Params) -> Result<Self, Invalid> {
        let wrong = |field: &str, why: String| Invalid {
            field: field.into(),
            why,
        };
        let plate_w = p.recess - 2.0 * p.recess_clear;
        if plate_w < VESA + 2.0 * VESA_D + 4.0 {
            return Err(wrong(
                "recess",
                "the plate would be too narrow to hold the VESA screws".into(),
            ));
        }
        if !(0.0..=0.5).contains(&p.hook_clear) {
            return Err(wrong(
                "hook_clear",
                "the gap is between 0 and 0.5 mm".into(),
            ));
        }
        if !(0.0..=10.0).contains(&p.pad) {
            return Err(wrong("pad", "the pad is between 0 and 10 mm thick".into()));
        }
        if p.lamp_below < plate_w / 2.0 {
            return Err(wrong(
                "lamp_below",
                "the lamp reaches below its own recess".into(),
            ));
        }
        if !(0.0..=30.0).contains(&p.pitch) {
            return Err(wrong("pitch", "the pitch is at most 30 degrees".into()));
        }
        let hook = Self::hook(p);
        // The bottom edge of the lamp's back, or the pad on it, is on the
        // wall. That edge is `HOOK_OUT` in front of the bead's axis and this
        // far below it, along the lamp.
        let below = p.lamp_below + PIVOT_UP;
        let (sin, cos) = p.pitch.to_radians().sin_cos();
        let out = p.pad + below * sin - HOOK_OUT * cos;
        let least = WALL_T + LEG_ROOM - hook.leg[1].x + ROUND;
        if out < least {
            // The pitch at which the bead is just far enough out.
            let reach = HOOK_OUT.hypot(below);
            let pitch = ((least - p.pad) / reach).asin() + (HOOK_OUT / below).atan();
            return Err(wrong(
                "pitch",
                format!(
                    "the hook's leg needs room behind the bead, so the pitch is at least {:.0} \
                     degrees",
                    pitch.to_degrees().ceil()
                ),
            ));
        }
        let flange_top = PIVOT_UP + hook.stem[1] + FLANGE_REACH + p.hook_clear;
        if flange_top > plate_w / 2.0 - 4.0 {
            return Err(wrong(
                "recess",
                "the hook's flange would reach the plate's edge".into(),
            ));
        }
        // On a ledge bracket the lamp hangs upright, so the hook's round top
        // is what comes nearest to the bracket's back.
        let ledge_out = p.ledge - HOOK_OUT;
        let ledge_least = WALL_T + LEG_ROOM + BEAD_R + SADDLE_CLEAR + LEG_T;
        if p.ledge_brackets > 0 && ledge_out < ledge_least {
            return Err(wrong(
                "ledge",
                format!(
                    "the hook needs room behind the bead, so the ledge sticks out at least {:.1} \
                     mm",
                    ledge_least + HOOK_OUT
                ),
            ));
        }
        let up = SCREW_EDGE + SCREW_OFF + SHELF_T + SHELF_DROP;
        Ok(Self {
            p: p.clone(),
            bead: dvec3(0.0, out, up),
            ledge_bead: dvec3(0.0, ledge_out, up),
            hook,
            plate_w,
            plate_t: p.recess_depth,
        })
    }

    /// The hook's corners. Its mouth is drawn with the lamp at rest, so that
    /// the bead goes straight up into the mouth as the lamp is lowered. Its
    /// stem and flange lie along the lamp's back, which is pitched.
    fn hook(p: &Params) -> Hook {
        let (sin, cos) = p.pitch.to_radians().sin_cos();
        // From the lamp's frame, about the bead's axis, to the lamp at rest.
        let rest = |y: f64, z: f64| dvec2(y * cos + z * sin, -y * sin + z * cos);
        // How far a point is up the lamp's back from the bead's axis.
        let up = |at: DVec2| at.x * sin + at.y * cos;
        let inner = BEAD_R + SADDLE_CLEAR;
        let outer = inner + LEG_T;
        // The leg's two faces leave the saddle and the round top where they
        // are tangent to them, which is where a radius points this way.
        let radius = DVec2::from_angle((180.0 - LEG_LEAN).to_radians());
        let along = radius.perp();
        let length = (inner * radius.y + LEG_DROP) / -along.y;
        let tip = inner * radius + length * along;
        let leg = [outer * radius, tip + LEG_T * radius, tip, inner * radius];
        let mouth = dvec2(inner + MOUTH_FLARE, -MOUTH_STRAIGHT - MOUTH_FLARE);
        // The stem reaches far enough down the lamp's back that the leg and
        // the mouth pass through the stem's hole in the plate.
        let low = [leg[1], leg[2], mouth]
            .map(up)
            .into_iter()
            .fold(0.0, f64::min)
            - 1.0;
        let high = outer;
        let (stem, back) = (
            HOOK_OUT + p.recess_depth - FLANGE_T,
            HOOK_OUT + p.recess_depth,
        );
        Hook {
            mouth,
            plate: rest(HOOK_OUT, low),
            behind: [
                rest(stem, low),
                rest(stem, low - FLANGE_REACH),
                rest(back, low - FLANGE_REACH),
                rest(back, high + FLANGE_REACH),
                rest(stem, high + FLANGE_REACH),
                rest(stem, high),
            ],
            top: rest(0.0, outer),
            leg,
            saddle: [dvec2(inner, 0.0), dvec2(inner, -MOUTH_STRAIGHT)],
            stem: [low, high],
        }
    }

    /// From the lamp's frame to the wall: pitched down, about the bead.
    fn on_wall(&self) -> Placement {
        Placement::moved(self.bead) * Placement::turned(DVec3::X, -self.p.pitch)
    }

    /// From where the plate is drawn, flat with the lamp's side up, to the
    /// lamp's frame.
    fn plate_up(&self) -> Placement {
        Placement::moved(dvec3(0.0, HOOK_OUT, -PIVOT_UP)) * Placement::turned(DVec3::X, -90.0)
    }

    /// From the lamp's frame to a ledge bracket: upright, on that bead.
    fn on_ledge(&self) -> Placement {
        Placement::moved(self.ledge_bead)
    }

    /// From where the hook is drawn, on the wall with the lamp at rest, to
    /// the lamp's frame.
    fn hook_up(&self) -> Placement {
        Placement::turned(DVec3::X, self.p.pitch) * Placement::moved(-self.bead)
    }

    #[cfg(test)]
    /// Where a point of the lamp's frame is on the wall, as (y, z). The
    /// point is given by its y and z in the lamp's frame.
    fn wall_yz(&self, y: f64, z: f64) -> DVec2 {
        let at = self.on_wall().of(dvec3(0.0, y, z));
        dvec2(at.y, at.z)
    }

    /// The height of the shelf's top.
    fn shelf(&self) -> f64 {
        self.bead.z - SHELF_DROP
    }

    /// The heights of the two wall screws.
    fn screws(&self) -> [f64; 2] {
        [SCREW_EDGE, self.bead.z + BEAD_R + SCREW_OFF]
    }
}

/// Draws the mount's solids with one `Draw`.
struct Drawing<'a> {
    of: &'a Mount,
    draw: &'a Draw,
}

impl Drawing<'_> {
    /// A profile in y and z, extruded along x to this width about x = 0.
    /// The rims of its two sides are chamfered. brepkit can't chamfer the
    /// rim of an arc that runs smoothly into a line, so the solid is drawn
    /// in three: a middle with square sides, and a cap on each side whose
    /// sides lean in at 45 degrees.
    fn sideways(&self, profile: &Profile, width: f64) -> Result<Solid, Failed> {
        let (half, k) = (width / 2.0, EDGE_CHAMFER);
        let side = |x: f64| profile.clone().on(facing_x(x * DVec3::X));
        self.draw.fuse(&[
            self.draw.extrude(&side(k - half), 2.0 * (half - k))?,
            self.draw.taper(&side(half - k), k, 45.0)?,
            self.draw.taper(&side(k - half), -k, 45.0)?,
        ])
    }

    // The bracket

    /// A hole for a flat head wood screw through the bracket's back, at the
    /// height `z`: the shank's hole, widening into the cone the head sits in.
    fn wall_screw(&self, z: f64) -> Result<Solid, Failed> {
        let t = (SCREW_HEAD_ANGLE / 2.0).to_radians().tan();
        let sink = (SCREW_HEAD_D - SCREW_D) / 2.0 / t;
        let section =
            |y: f64, r: f64| Profile::circle(DVec2::ZERO, r).on(facing_y(dvec3(0.0, y, z)));
        // The hole's mouth on the wall's face is chamfered. The hole starts
        // behind that face, and the cone goes on a little past the back's
        // front, so that neither end lies in a face of the bracket.
        let k = SMALL_CHAMFER;
        self.draw.loft(&[
            section(-k, SCREW_D / 2.0 + 2.0 * k),
            section(k, SCREW_D / 2.0),
            section(WALL_T - sink, SCREW_D / 2.0),
            section(WALL_T + 0.5, SCREW_D / 2.0 + (sink + 0.5) * t),
        ])
    }

    /// The outline in y and z of a bracket that holds its bead's axis at
    /// `bead`: the back, the shelf, and the upright with the bead on its top.
    fn bracket_profile(&self, bead: DVec3) -> Result<Profile, Failed> {
        let of = self.of;
        let center = dvec2(bead.y, bead.z);
        let (shelf, top) = (of.shelf(), of.screws()[1] + SCREW_EDGE);
        let near = center.x - BEAD_R;
        // The side toward the lamp leans back under the bead, so that the
        // lamp's back clears it at the steepest pitch. It leaves the bead
        // where it is tangent to the bead.
        let lean = UNDERCUT.to_radians();
        let tangent = center + BEAD_R * dvec2(lean.cos(), -lean.sin());
        let under = shelf - SHELF_T;
        let end = tangent.x - (tangent.y - under) * lean.tan();
        let sharp = outline(
            DVec2::ZERO,
            &[
                (dvec2(WALL_T, 0.0), None),
                (dvec2(WALL_T, under), None),
                (dvec2(end, under), None),
                (tangent, None),
                (dvec2(near, center.y), Some((center, false))),
                (dvec2(near, shelf), None),
                (dvec2(WALL_T, shelf), None),
                (dvec2(WALL_T, top), None),
                (dvec2(0.0, top), None),
            ],
        );
        // Growing and shrinking rounds the inside corners, and shrinking and
        // growing rounds the corners that stick out.
        sharp.offset(ROUND)?.offset(-2.0 * ROUND)?.offset(ROUND)
    }

    /// A bracket that holds its bead's axis at `bead`.
    fn bracket(&self, bead: DVec3) -> Result<Solid, Failed> {
        let body = self.sideways(&self.bracket_profile(bead)?, BRACKET_W)?;
        let [low, high] = self.of.screws();
        body.cut_all(&[self.wall_screw(low)?, self.wall_screw(high)?])
    }

    // The hook

    fn hook_profile(&self) -> Result<Profile, Failed> {
        let hook = &self.of.hook;
        let line = |to: DVec2| (to, None);
        let mut corners = vec![line(hook.plate)];
        corners.extend(hook.behind.map(line));
        corners.extend([
            line(hook.top),
            (hook.leg[0], Some((DVec2::ZERO, false))),
            line(hook.leg[1]),
            line(hook.leg[2]),
            line(hook.leg[3]),
            (hook.saddle[0], Some((DVec2::ZERO, true))),
            line(hook.saddle[1]),
        ]);
        // Growing and shrinking rounds the inside corners, by less than the
        // gap around the hook takes up where the plate fits into them.
        // Shrinking and growing rounds the corners that stick out.
        outline(hook.mouth, &corners)
            .offset(INSIDE_ROUND)?
            .offset(-INSIDE_ROUND - ROUND)?
            .offset(ROUND)
    }

    /// The hook, on the wall, with the lamp at rest.
    fn hook(&self) -> Result<Solid, Failed> {
        self.sideways(&self.hook_profile()?, HOOK_W)?
            .placed(&Placement::moved(self.of.bead))
    }

    // The plate

    /// A hole of this shape, to cut from a slab that lies from z = 0 up to
    /// `top`. The hole's mouth on the bed is chamfered, and so is its mouth
    /// in the slab's top if `both` is set. brepkit can't chamfer the rims of
    /// holes in a face whose outer rim is chamfered, so the chamfers are
    /// part of what is cut.
    fn hole(&self, face: &Profile, top: f64, both: bool) -> Result<Solid, Failed> {
        let k = SMALL_CHAMFER;
        let wide = face.offset(2.0 * k)?;
        let at = |profile: &Profile, z: f64| profile.clone().on(level_plane(z));
        // Each mouth widens on past the slab's face, so that the cut doesn't
        // end in that face's plane.
        let mut sections = vec![at(&wide, -k), at(face, k)];
        if both {
            sections.extend([at(face, top - k), at(&wide, top + k)]);
        } else {
            sections.push(at(face, top + 1.0));
        }
        self.draw.loft(&sections)
    }

    /// The plate, drawn flat, with the face that goes against the lamp up.
    /// The plate's y runs down the lamp, so the hook's hole is on the side
    /// of -y.
    fn plate(&self) -> Result<Solid, Failed> {
        let of = self.of;
        let (t, clear) = (of.plate_t, of.p.hook_clear);
        let slab = self
            .draw
            .up(
                &Profile::rounded_rectangle(DVec2::ZERO, DVec2::splat(of.plate_w), PLATE_CORNER),
                0.0,
                t,
            )?
            .chamfer(EDGE_CHAMFER, |edge| level(edge, t))?
            .chamfer(SMALL_CHAMFER, |edge| level(edge, 0.0))?;
        // Where the stem goes through, from and to, in the plate's y.
        let [low, high] = of.hook.stem;
        let (y0, y1) = (-(high + PIVOT_UP) - clear, -(low + PIVOT_UP) + clear);
        let half = HOOK_W / 2.0 + clear;
        // The hole's corners are rounded by less than the chamfers on the
        // hook's sides clear.
        let through = Profile::rounded_rectangle(
            dvec2(0.0, (y0 + y1) / 2.0),
            dvec2(2.0 * half, y1 - y0),
            0.5,
        );
        // The flange's recess is a little wider than the hole through the
        // plate, so that the recess's sides don't lie in the hole's.
        let mut cuts = vec![
            self.hole(&through, t, false)?,
            self.draw.block(
                dvec3(-half - 0.25, y0 - FLANGE_REACH, t - FLANGE_T - clear),
                dvec3(half + 0.25, y1 + FLANGE_REACH, t + 1.0),
            )?,
        ];
        for x in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                let at = VESA / 2.0 * dvec2(x, y);
                cuts.push(self.hole(&Profile::circle(at, VESA_D / 2.0), t, true)?);
            }
        }
        slab.cut_all(&cuts)
    }

    // For reference

    /// The lamp, in its own frame: the slab behind the recess, and the
    /// back's surface around the recess.
    fn lamp(&self) -> Result<[Solid; 2], Failed> {
        let of = self.of;
        let (below, above) = (of.p.lamp_below, of.p.lamp_above);
        // On a plane that faces +y, a profile's x runs up.
        let whole = Profile::rounded_rectangle(
            dvec2((above - below) / 2.0 - PIVOT_UP, 0.0),
            dvec2(above + below, LAMP_W),
            20.0,
        );
        let recess =
            Profile::rounded_rectangle(dvec2(-PIVOT_UP, 0.0), DVec2::splat(of.p.recess), 5.0);
        let around = whole.difference(&recess)?;
        Ok([
            self.draw.extrude(
                &whole.on(facing_y((HOOK_OUT + of.plate_t) * DVec3::Y)),
                LAMP_T - of.plate_t,
            )?,
            self.draw
                .extrude(&around.on(facing_y(HOOK_OUT * DVec3::Y)), of.plate_t)?,
        ])
    }

    /// The lamp, where `at` puts the lamp's frame.
    fn bought(&self, at: Placement) -> Result<Vec<Piece>, Failed> {
        let piece = |solid: Solid, name: &str| {
            Piece::builder()
                .solid(solid)
                .name(name)
                .color("white")
                .at(at)
                .build()
        };
        let [lamp, back] = self.lamp()?;
        Ok(vec![piece(lamp, "lamp"), piece(back, "lamp back")])
    }
}

fn object(name: &str, description: String, draw: Box<crate::DrawFn>) -> Object {
    Object {
        name: name.into(),
        description,
        draw,
        count: 1,
        settings: OrcaSettings::default(),
        tuning: Vec::new(),
        skip_audit: Vec::new(),
    }
}

pub struct SunlightLampMount;

impl Project for SunlightLampMount {
    type Params = Params;

    fn name(&self) -> &'static str {
        "sunlight-lamp-mount"
    }

    fn description(&self) -> &'static str {
        "A drop-on wall mount for a light therapy lamp with a 100 mm VESA pattern"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let of = Rc::new(Mount::new(params)?);
        let (railed, hooked, laid, shown) = (of.clone(), of.clone(), of.clone(), of.clone());
        let ledged = of.clone();
        // The brackets and the hook print on their sides, so x, which they
        // are extruded along, points up from the bed.
        let on_side = |width: f64| {
            Placement::moved(width / 2.0 * DVec3::Z) * Placement::turned(DVec3::Y, -90.0)
        };
        let [low, high] = of.screws();
        let bracket = Object {
            count: params.brackets,
            ..object(
                "bracket",
                format!(
                    "Goes on the wall with two #8 flat head screws, {:.0} mm apart, and holds \
                     its bead {:.1} mm from the wall, which pitches the lamp down by {} \
                     degrees: {BRACKET_W} x {:.0} x {:.0} mm. Prints on its side",
                    high - low,
                    of.bead.y,
                    params.pitch,
                    of.bead.y + BEAD_R,
                    high + SCREW_EDGE,
                ),
                Box::new(move |draw| {
                    Ok(vec![
                        Piece::builder()
                            .solid(Drawing { of: &railed, draw }.bracket(railed.bead)?)
                            .name("bracket")
                            .place(on_side(BRACKET_W))
                            .build(),
                    ])
                }),
            )
        };
        let ledge_bracket = Object {
            count: params.ledge_brackets,
            ..object(
                "ledge-bracket",
                format!(
                    "Goes on the wall above a ledge that sticks out {} mm, with two #8 flat head \
                     screws, {:.0} mm apart, and holds its bead {:.1} mm from the wall, so that \
                     the lamp hangs upright against the ledge: {BRACKET_W} x {:.0} x {:.0} mm. \
                     Prints on its side",
                    params.ledge,
                    high - low,
                    of.ledge_bead.y,
                    of.ledge_bead.y + BEAD_R,
                    high + SCREW_EDGE,
                ),
                Box::new(move |draw| {
                    Ok(vec![
                        Piece::builder()
                            .solid(Drawing { of: &ledged, draw }.bracket(ledged.ledge_bead)?)
                            .name("ledge bracket")
                            .place(on_side(BRACKET_W))
                            .build(),
                    ])
                }),
            )
        };
        let hook = object(
            "hook",
            "Goes through the plate from the lamp's side, and drops onto a bracket's bead. \
             Prints on its side"
                .into(),
            Box::new(move |draw| {
                Ok(vec![
                    Piece::builder()
                        .solid(Drawing { of: &hooked, draw }.hook()?)
                        .name("hook")
                        .place(on_side(HOOK_W) * Placement::moved(-hooked.bead))
                        .build(),
                ])
            }),
        );
        let to_plate = (of.on_wall() * of.plate_up()).as_affine().inverse();
        let plate = Object {
            skip_audit: vec![Skip::new(
                "The recess's edges are square, because the hook's flange fills the recess",
                move |found, _| {
                    let at = to_plate.transform_point3(found.at);
                    at.x.abs() < HOOK_W / 2.0 + 2.0 && at.z > 1.0
                },
            )],
            ..object(
                "plate",
                format!(
                    "Goes in the recess on the lamp's back, held by the four M4 VESA screws, \
                     with the hook's hole toward the top: {} mm square, {} mm thick. Prints \
                     with the lamp's side up",
                    of.plate_w, of.plate_t,
                ),
                Box::new(move |draw| {
                    Ok(vec![
                        Piece::builder()
                            .solid(Drawing { of: &laid, draw }.plate()?)
                            .name("plate")
                            .at(laid.on_wall() * laid.plate_up())
                            .build(),
                    ])
                }),
            )
        };
        let mut names: Vec<String> = ["bracket", "hook", "plate"].map(String::from).to_vec();
        let mut objects = vec![bracket, hook, plate];
        let ledge = params.ledge_brackets > 0;
        if ledge {
            names.push("ledge-bracket".into());
            objects.push(ledge_bracket);
        }
        Ok(Design {
            objects,
            views: vec![View {
                name: "assembly".into(),
                description: format!(
                    "The lamp on a bracket, its bottom edge on the wall at y = 0, pitched down \
                     by {} degrees{}",
                    params.pitch,
                    if ledge {
                        format!(
                            ". Beside it, the lamp on a ledge bracket, upright, its back {} mm \
                             from the wall",
                            params.ledge
                        )
                    } else {
                        String::new()
                    }
                ),
                uses: names.clone(),
                arrange: Box::new(move |draw, objects| {
                    let of = &shown;
                    let mut pieces: Vec<Piece> = ["bracket", "hook", "plate"]
                        .iter()
                        .flat_map(|name| objects[*name].iter().cloned())
                        .collect();
                    pieces.extend(Drawing { of, draw }.bought(of.on_wall())?);
                    if !ledge {
                        return Ok(pieces);
                    }
                    // The lamp is shown a second time, beside the first, on
                    // a ledge bracket. The hook and the plate are drawn for
                    // the lamp at rest on the other kind of bracket, so they
                    // are stood upright here.
                    let beside = Placement::moved((LAMP_W + 60.0) * DVec3::X);
                    let again = |piece: &Piece, at: Placement| Piece {
                        name: format!("{} on the ledge bracket", piece.name),
                        at: beside * at,
                        ..piece.clone()
                    };
                    pieces.extend(objects["ledge-bracket"].iter().map(|piece| Piece {
                        at: beside,
                        ..piece.clone()
                    }));
                    pieces.extend(
                        objects["hook"]
                            .iter()
                            .map(|hook| again(hook, of.on_ledge() * of.hook_up())),
                    );
                    pieces.extend(
                        objects["plate"]
                            .iter()
                            .map(|plate| again(plate, of.on_ledge() * of.plate_up())),
                    );
                    pieces.extend(
                        Drawing { of, draw }
                            .bought(of.on_ledge())?
                            .iter()
                            .map(|lamp| again(lamp, of.on_ledge())),
                    );
                    Ok(pieces)
                }),
            }],
            plates: vec![names],
            ..Design::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn design(params: Value) -> Result<Design, Invalid> {
        crate::DynProject::design(&SunlightLampMount, &params, &Printer::u1())
    }

    #[test]
    fn a_parameter_that_does_not_fit_is_named() {
        assert!(design(Value::Null).is_ok());
        for (field, value) in [
            ("pitch", json!(45)),
            ("pitch", json!(8)),
            ("recess", json!(110)),
            ("hook_clear", json!(1)),
            ("lamp_below", json!(20)),
            ("ledge", json!(30)),
        ] {
            let wrong = design(json!({ field: value })).err().unwrap();
            assert_eq!(wrong.field, field);
        }
        let shallow = design(json!({"pitch": 8})).err().unwrap();
        assert!(
            shallow.why.contains("the pitch is at least"),
            "{}",
            shallow.why
        );
    }

    #[test]
    fn the_bottom_edge_of_the_lamp_rests_on_the_wall() {
        for pitch in [15.0, 20.0, 25.0] {
            let params = Params {
                pitch,
                ..Params::default()
            };
            let of = Mount::new(&params).unwrap();
            let edge = of.wall_yz(HOOK_OUT, -PIVOT_UP - params.lamp_below);
            assert!(edge.x.abs() < 1e-9, "{pitch}: {}", edge.x);
        }
    }
}
