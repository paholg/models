//! A snap-together case for a Sendspin audio player: a Seeed Studio XIAO
//! ESP32S3 and a PCM5102A DAC board side by side, the ESP32's USB-C port
//! through one end wall, the left and right panel-mount RCA jacks through the
//! other end wall, and the S/PDIF RCA jack by itself through the side wall
//! beside the ESP32, behind that board.
//!
//! The base is a tray. Each board lies in it on four posts under its
//! corners, between fences that keep it from sliding. The ESP32's near end
//! is held down by its USB receptacle, which sits in its hole in the wall,
//! and the DAC's near end goes under two catches on the wall. A post on the
//! lid holds down the far end of each board. The ESP32's post stands over
//! the metal shield on that board, and the DAC's over its unused 3.5 mm
//! jack. Nothing that holds the boards has to bend.
//!
//! The ESP32's antenna is a flexible sticker on a cable. It sticks to the
//! underside of the lid, between the two posts.
//!
//! The DAC lies with its unused 3.5 mm jack, which sticks out past one long
//! edge of its board, toward the case's wall. The boards are joined by
//! wires soldered to their tops, and the case is larger than its parts
//! need, to leave room for those wires and for fitting the jacks.
//!
//! The lid is a plate with a lip that goes inside all four of the tray's
//! walls, with gaps in it for the nuts of the jacks. Thin crush ribs on the
//! lip press on the walls, so the lid can't slide or rattle. Ridges on the
//! lip snap into grooves in the walls. A notch in the top of the USB wall
//! lets a blade under the lid to pry it off again.
//!
//! The name is inlaid in the lid's top and in the base's underside, flush,
//! in a second color. So is a label in the lid's top, for the LED that shows
//! whether the player's output is S/PDIF, and an arrow in the USB wall, from
//! the label down to that LED's hole.
//!
//! x runs across the case, along the wall with the left and right jacks,
//! which is called the RCA wall here. The ESP32 and the S/PDIF jack are on
//! the -x side. y runs from the
//! inside of the USB wall, at y = 0, to the RCA wall. z is up from the
//! table. The base prints as it stands and the lid prints top down, so the
//! name is in the first layers of both.

use std::rc::Rc;

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Failed, Finding, FontStyle, Invalid, Kind, Object, OrcaSettings, Piece,
    Placement, Plane, Printer, Profile, Project, Skip, Solid, View, text_on_line,
};

// The case

/// The walls' thickness. A case with walls 1.6 mm thick felt flimsy.
const WALL: f64 = 2.4;
/// The thickness of the USB wall round the USB receptacle, at the bottom of
/// the recess there. The receptacle only reaches this far through the wall, so
/// a plug would not go all the way in if the whole wall were thicker.
const USB_WALL: f64 = 1.6;
const FLOOR: f64 = 2.0;
const LID_T: f64 = 2.4;
/// The radius of the case's corners, seen from above.
const CORNER_R: f64 = 3.0;
/// The radius of the cavity's corners. It is small because a board's square
/// corner sits in each front corner.
const CAVITY_R: f64 = 0.5;
/// Off the case's bottom and top edges.
const EDGE_CHAMFER: f64 = 0.6;
/// Off the edges at the seam between the base and the lid, and off the
/// mouths of the openings.
const SMALL_CHAMFER: f64 = 0.3;
/// Off the inside of the walls' top, to lead the lid's lip in.
const LEAD_IN: f64 = 0.4;

// The boards. Both lie component side up, a short end against the USB
// wall. The DAC's size was measured with calipers on the board itself. The
// ESP32's measures are from Seeed's 3D model and circuit board files of the
// XIAO ESP32S3, and have not been checked on a real board.

/// The XIAO ESP32S3: across, and along from its USB end.
const ESP: [f64; 2] = [17.8, 21.0];
/// How far the USB receptacle sticks out past the end of the ESP32's board.
/// It is about as much as `USB_WALL`, so the receptacle's end is about level
/// with the bottom of the recess in the wall, and any plug reaches it.
const USB_OVERHANG: f64 = 1.53;
/// The metal shield on the ESP32's board: from where to where across the
/// board, and along it from its USB end.
const ESP_SHIELD: [[f64; 2]; 2] = [[2.6, 15.2], [6.7, 17.3]];
/// The height of that shield above the board.
const ESP_SHIELD_H: f64 = 2.0;
/// The ESP32's antenna connector: its middle, across the board from its edge
/// at the case's wall and along it from its USB end, then its size and its
/// height.
const ESP_UFL: [f64; 4] = [13.7, 19.4, 2.6, 1.25];
/// Seeed's antenna for the XIAO ESP32S3, part A-02: across the case, along
/// it, and its thickness.
const ANTENNA: [f64; 3] = [17.5, 37.4, 0.2];
/// The PCM5102A board: across, and along.
const DAC: [f64; 2] = [17.0, 32.3];
/// How far the DAC's 3.5 mm jack sticks out past the long edge of its
/// board. That edge faces the case's wall.
const DAC_JACK_SIDE: f64 = 1.55;
/// The room between that jack and the wall.
const DAC_JACK_ROOM: f64 = 1.0;
/// The DAC's jack: across its board from the end that sticks out, and
/// along it.
const DAC_JACK: [f64; 2] = [9.0, 6.0];
/// From the far end of the DAC's board to its jack, scaled from a photo of
/// the board.
const DAC_JACK_FROM_END: f64 = 1.9;
/// The center of the USB-C receptacle above the top of the ESP32's board.
const USB_ABOVE_BOARD: f64 = 1.6;
/// The USB-C receptacle's shell, across and high.
const USB_SHELL: [f64; 2] = [8.94, 3.21];
/// Room around that shell in the wall.
const USB_CLEAR: f64 = 0.35;
/// The bottom of the recess in the outside of the USB wall, across and high. It
/// takes the body of a USB-C plug, which is up to 12.35 x 6.5 mm, and is wide
/// enough that the holes for the LEDs are in it too.
const USB_RECESS: [f64; 2] = [15.8, 7.2];
/// The radius of the corners of that recess, at its bottom.
const USB_RECESS_R: f64 = 1.5;
/// The holes that show the ESP32's two LEDs, which are on the board's top, one
/// on each side of the USB receptacle and 3.9 mm behind the board's end: across
/// and high.
const LED_HOLE: [f64; 2] = [1.5, 2.5];
/// From the middle of the USB receptacle to the middle of each of those holes.
/// The LEDs are 5.9 mm from it, but the holes are further out, to leave enough
/// wall between them and the USB opening to print well.
const LED_HOLE_ASIDE: f64 = 6.5;
/// The bottom of those holes above the top of the ESP32's board. The holes
/// reach well above the LEDs, because the LEDs shine upward and the board's
/// buttons stand between them and the wall.
const LED_HOLE_UP: f64 = 0.3;

/// How far the boards' undersides are above the floor, where the case is
/// tall enough. The wires are soldered to the boards' tops, so the boards
/// sit low, and the room for the wires is above them.
const STANDOFF: f64 = 3.0;
/// The least that the boards may be above the floor: room for the solder
/// joints of wires that go through the boards.
const STANDOFF_LEAST: f64 = 2.0;
/// The height of the DAC's 3.5 mm jack above its board.
const DAC_JACK_H: f64 = 4.65;
/// How far a ledge reaches under each corner of the DAC. It is small because
/// the DAC has pads close to its corners.
const DAC_GRIP: f64 = 1.0;
/// How far a ledge reaches under each corner of the ESP32. The corners are
/// rounded to a radius of 1.9 mm, so a ledge as small as the DAC's would
/// hardly reach under them. The pads start 2.1 mm from the board's ends, and the
/// ledges stop short of the crush ribs, since a ledge that ends beside a rib
/// leaves a sliver between them, and brepkit fails to fuse a ledge
/// whose edge runs through a rib.
const ESP_GRIP: f64 = 1.4;
/// A fence's thickness and its length along a board's edge.
const FENCE_T: f64 = 1.2;
const FENCE_L: f64 = 3.0;
/// How far a fence's top is below its board's top, clear of what is
/// soldered to the board's edge.
const FENCE_BELOW: f64 = 0.2;
/// The radius of the upright edges of the ledges and fences.
const PLAN_ROUND: f64 = 0.3;
/// How far a board squashes each crush rib as it goes in. A crush rib is a
/// thin upright ridge on a fence. Two stand beside each board and two
/// behind it, and push it against the wall or fence opposite, so that the
/// board has no play though its pocket is larger than it is.
const CRUSH: f64 = 0.15;
/// A crush rib's width where it leaves its fence.
const RIB_W: f64 = 0.5;
/// The height over which a crush rib's top slopes back to its fence, to
/// lead the board in.
const RIB_LEAD: f64 = 0.5;
/// How far a crush rib is from the corner of the pocket.
const RIB_FROM_CORNER: f64 = 2.0;

/// The label for the ESP32's user LED, whose hole is the one nearest the case's
/// corner. The label is in the lid's top, at the edge over that hole, and an
/// arrow in the USB wall points from there down to the hole, and ends above the
/// recess that the hole is in. The firmware lights the LED when the player's
/// output is S/PDIF, and turns it off when the output is analog.
const LED_LABEL: &str = "spdif";
/// The height that the label's capitals would have. Smaller letters would have
/// strokes too thin for a 0.4 mm nozzle.
const LED_LABEL_H: f64 = 3.5;
/// From the bottom of the label to the chamfer on the lid's edge.
const LED_LABEL_FROM_EDGE: f64 = 0.8;
/// The width of the arrow's shaft, and the width and length of its head. A
/// wider head would reach the curve of the case's corner.
const LED_ARROW: [f64; 3] = [0.8, 2.0, 1.6];
/// How deep the arrow is inlaid in the wall. It is two lines of a 0.4 mm
/// nozzle, and the wall behind it is twice as thick.
const LED_ARROW_D: f64 = 0.8;
/// The gap between the arrow and what is at its ends: the recess in the USB
/// wall, and the chamfer on the wall's top.
const LED_ARROW_GAP: f64 = 0.5;

// The posts and catches that hold the boards down

/// Where the ESP32's post presses: from where to where across the board from
/// its edge at the case's wall, and from where to where along it from its far
/// end. That is on top of the metal shield, which is strong and flat, and
/// which no wire has to cross. The antenna's cable leaves the board beyond the
/// shield, and the power wires cross the board near the USB receptacle.
const ESP_POST: [[f64; 2]; 2] = [[4.5, 8.5], [4.6, 7.6]];
/// Where the DAC's post presses, measured the same way: on top of the 3.5 mm
/// jack, clear of the jack's round end.
const DAC_POST: [[f64; 2]; 2] = [[2.0, 7.0], [3.4, 6.4]];
/// The gap between a post and what it holds down, so that the posts don't
/// keep the lid from closing.
const POST_GAP: f64 = 0.2;
/// How much further a post reaches on each side at the lid than at its end,
/// which strengthens its root.
const POST_FLARE: f64 = 1.6;
/// The radius of a post's upright edges.
const POST_R: f64 = 0.6;
/// The room behind each board for its fences.
const BEHIND: f64 = 2.2;
/// The gap between a catch and the top of the board under it.
const HOLD_GAP: f64 = 0.15;
/// How far a catch reaches from the USB wall over the DAC, its width, and
/// its height. A catch is narrow because the wires are soldered to a row
/// of holes along that end of the DAC, which starts 2 mm from each corner.
const CATCH: [f64; 3] = [0.8, 1.2, 1.2];

// Room to work in

/// The room left between the ends of the RCA jacks and what holds the
/// boards, for the wires and for a person's fingers.
const WORK: f64 = 3.0;
/// The room between a jack's washer and the wall beside it, for the tool
/// that turns the nut.
const NUT_SIDE: f64 = 1.5;

// The lid's lip and its snaps

/// The lip's thickness. The snaps bend the lip where its layers start on the
/// lid, and a lip 1.6 mm thick peeled off there.
const LIP_T: f64 = 2.4;
/// The size of the 45 degree gusset in the corner between the lid and the
/// inside of the lip. It widens the lip's root, where the lip would peel off.
const GUSSET: f64 = 1.0;
/// How far a gusset stays from the corners of the lip, clear of the gusset
/// on the next wall.
const GUSSET_FROM_CORNER: f64 = LIP_T + GUSSET + 0.5;
const LIP_H: f64 = 4.0;
/// How far the lip's bottom edges lean in, to lead it into the base.
const LIP_LEAN: f64 = 0.3;
/// The gap between the lip and the walls. The lip's crush ribs fill it.
const LIP_GAP: f64 = 0.1;
/// How far the walls squash each crush rib on the lip.
const LIP_CRUSH: f64 = 0.15;
/// How far a crush rib is from the end of its stretch of the lip. It is
/// small so that the rib stands clear of the snap's groove.
const LIP_RIB_FROM_END: f64 = 1.4;
/// A stretch of the lip shorter than this has one crush rib in its middle,
/// and no snap, since a snap's groove would run into the ribs beside it.
const LIP_SHORT: f64 = 11.0;
/// A stretch of the lip shorter than this has no crush rib either.
const LIP_LEAST: f64 = 2.0;
/// The room between a jack's washer and the floor, the lid, and the lid's
/// lip.
const NUT_ROOM: f64 = 0.5;
/// How far a snap's ridge stands out from the lip. Less the lip's gap, this
/// is how far the ridge catches in its groove. A catch of 0.45 mm held the lid
/// a little loosely. A catch of 0.6 mm pulled hard enough to break a lip 1.6 mm
/// thick off the lid.
const SNAP: f64 = 0.6;
/// The height of the flat top of a ridge.
const SNAP_FLAT: f64 = 0.6;
/// The top of that flat, below the lid's underside.
const SNAP_DOWN: f64 = 1.8;
/// How much a ridge's upper side, which holds the lid on, rises for each mm
/// it goes back to the lip. It is much flatter than 45 degrees, so that the
/// lid is hard to pull off, but it still slopes, so that it prints without
/// support and the lid can be pried off.
const SNAP_HOLD: f64 = 0.6;
/// The same for a ridge's lower side, which leads the ridge into the base.
/// It is steeper than 45 degrees, so that the lid goes on more easily than
/// it comes off.
const SNAP_LEAD: f64 = 1.3;
/// How much lower a groove's upper side is than the side of the ridge that
/// bears on it. The overlap makes the wall push on the slope of the ridge,
/// which pulls the lid down onto the base.
const SNAP_PULL: f64 = 0.1;
/// A ridge's length, as a share of the stretch of the lip that it is on.
const SNAP_SHARE: f64 = 0.5;
/// A groove is this much longer than its ridge at each end, and this much
/// taller below.
const GROOVE_MORE: f64 = 0.15;

// The notch to pry the lid off by

const NOTCH_W: f64 = 8.0;
/// Its height at the outside of the wall. Its floor slopes up into the wall
/// at 45 degrees.
const NOTCH_H: f64 = 1.0;
/// Its middle's x. The USB port is on the other side of the wall's middle.
const NOTCH_X: f64 = 7.0;

// The name

const FONT: &str = "Liberation Sans";
const INLAY_D: f64 = 0.6;
/// The sides of the lid or of the base to the name, at least.
const NAME_MARGIN: f64 = 3.5;
/// The gap between the name and the LED's label, at least.
const NAME_FROM_LABEL: f64 = 1.5;
/// A capital's height as a share of the font's em.
const CAP_SHARE: f64 = 0.72;
/// From one line of a name to the next, as a share of the font's em.
const LINE_SHARE: f64 = 1.1;

/// The thread of the RCA jacks, in mm across. Only the picture of the jacks
/// in the assembly uses this.
const RCA_THREAD: f64 = 7.7;
/// The room across an RCA jack's body inside the case, which the S/PDIF jack
/// stops short of. It is apart from the size of the jacks' holes, so that a
/// change to the holes doesn't change the case's width.
const RCA_BODY: f64 = 8.0;

/// How far a tool reaches past what it cuts, and a part into what it's
/// fused to, since brepkit refuses faces that only touch.
const PAST: f64 = 0.5;

/// The names, the colors, and the measures of the RCA jacks, which differ
/// from one maker to the next.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// The names on the cases. A base and a lid are made for each name, with
    /// the name on both. A case whose name is empty is plain. A line break in
    /// a name starts a new line on the case.
    pub names: Vec<String>,
    /// The height of the name's capitals, in mm. A name too big for the
    /// lid or the base at this height is made smaller to fit.
    #[schemars(range(min = 3.0, max = 20.0))]
    pub name_size: f64,
    /// The case's color.
    pub color: String,
    /// The name's color.
    pub name_color: String,
    /// The hole an RCA jack's thread goes through, in mm across. The
    /// jacks this was drawn for have a 7.7 mm thread. Their outer nylon
    /// washer has a 9.6 mm shoulder, which is there to keep the jack off a
    /// metal panel. In this plastic case the shoulder is not needed, so
    /// the hole fits the thread, and that washer goes on shoulder out, or
    /// is left off. The hole is well over the thread's size, because the top
    /// of a hole in an upright wall sags as it prints. An 8.0 mm hole was
    /// too tight in some prints.
    #[schemars(range(min = 4.0, max = 12.0))]
    pub rca_hole: f64,
    /// An RCA jack's nut, across its flats.
    #[schemars(range(min = 6.0, max = 20.0))]
    pub rca_nut: f64,
    /// The widest washer on an RCA jack, in mm across.
    #[schemars(range(min = 6.0, max = 25.0))]
    pub rca_washer: f64,
    /// From the left RCA jack's center to the right one's.
    #[schemars(range(min = 8.0, max = 30.0))]
    pub rca_pitch: f64,
    /// How far an RCA jack reaches into the case from the inside of the
    /// wall, with its solder tab bent as it will be. The jacks this was
    /// drawn for are 17.5 mm from the start of their thread to the end of
    /// their solder tab, of which a 1 mm washer and the wall take 3.4 mm.
    #[schemars(range(min = 5.0, max = 30.0))]
    pub rca_depth: f64,
    /// The thickness of the XIAO ESP32S3's board.
    #[schemars(range(min = 0.6, max = 2.0))]
    pub esp_thickness: f64,
    /// The thickness of the DAC's board.
    #[schemars(range(min = 0.6, max = 2.0))]
    pub dac_thickness: f64,
    /// The room around each board, between its fences. It is small
    /// because the crush ribs take it all up, and the less they must take
    /// up, the smaller they are.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub board_clear: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            names: vec!["Sendspin".into()],
            name_size: 8.0,
            color: "dimgray".into(),
            name_color: "white".into(),
            rca_hole: 8.4,
            rca_nut: 12.0,
            rca_washer: 14.9,
            rca_pitch: 18.0,
            rca_depth: 14.1,
            esp_thickness: 1.25,
            dac_thickness: 1.65,
            board_clear: 0.1,
        }
    }
}

/// A rectangle between two corners, given either way round.
fn rect(a: DVec2, b: DVec2) -> Profile {
    let (lo, hi) = (a.min(b), a.max(b));
    Profile::polygon(&[lo, dvec2(hi.x, lo.y), hi, dvec2(lo.x, hi.y)])
}

/// A rectangle about a point, its corners rounded.
fn rrect(at: DVec2, size: DVec2, r: f64) -> Profile {
    Profile::rounded_rectangle(at, size, r)
}

/// A plan with its outward corners rounded, so that what is drawn up from
/// it has no sharp upright edges.
fn rounded(plan: &Profile) -> Result<Profile, Failed> {
    plan.offset(-PLAN_ROUND)?.offset(PLAN_ROUND)
}

/// The plane at a height, to draw a plan on.
fn level(z: f64) -> Plane {
    Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    }
}

/// The plane across the case at `y`. A profile's x on it is the case's x,
/// and its y is the case's z. It is extruded toward the USB wall.
fn across(y: f64) -> Plane {
    Plane {
        origin: y * DVec3::Y,
        x: DVec3::X,
        y: DVec3::Z,
    }
}

/// The plane along the case at `x`. A profile's x on it is the case's y,
/// and its y is the case's z.
fn along(x: f64) -> Plane {
    Plane {
        origin: x * DVec3::X,
        x: DVec3::Y,
        y: DVec3::Z,
    }
}

/// Where a board lies: the pocket between its fences, and its heights.
#[derive(Debug, Clone, PartialEq)]
struct Board {
    /// The inside of the case's wall on the board's side.
    x_case: f64,
    /// The pocket's side toward that wall, and its side toward the middle
    /// of the case. The DAC's pocket stands off the wall, to leave room for
    /// the DAC's jack.
    x_wall: f64,
    x_mid: f64,
    /// The pocket's far end. Its near end is the USB wall, at y = 0.
    y_end: f64,
    /// The heights of the board's underside and of its top.
    z_under: f64,
    z_top: f64,
    /// Whether the board's near end is held by catches on the USB wall. The
    /// ESP32's is held by its USB receptacle instead.
    catches: bool,
    /// How far the ledges reach under the board's corners.
    grip: f64,
}

impl Board {
    /// +1 if the middle of the case is toward +x from the board, else -1.
    fn inward(&self) -> f64 {
        (self.x_mid - self.x_wall).signum()
    }

    fn center_x(&self) -> f64 {
        (self.x_wall + self.x_mid) / 2.0
    }

    /// The fences round the pocket, seen from above. One stands beside the
    /// board's inner edge at the USB wall, one wraps its inner far corner,
    /// and one stands behind its far corner at the case's wall. Where the
    /// pocket stands off the case's wall, a fence fills the space between
    /// them at each end. The case's walls are the rest.
    fn fences(&self) -> Result<Profile, Failed> {
        let s = self.inward();
        let (wall, mid, end) = (self.x_wall, self.x_mid, self.y_end);
        let outside = mid + s * FENCE_T;
        let case = self.x_case - s * PAST;
        let mut all = rect(dvec2(mid, -PAST), dvec2(outside, FENCE_L))
            .union(&rect(
                dvec2(mid, end - FENCE_L),
                dvec2(outside, end + FENCE_T),
            ))?
            .union(&rect(
                dvec2(mid - s * FENCE_L, end),
                dvec2(outside, end + FENCE_T),
            ))?
            .union(&rect(
                dvec2(case, end),
                dvec2(wall + s * FENCE_L, end + FENCE_T),
            ))?;
        if (wall - self.x_case).abs() > 1e-6 {
            all = all
                .union(&rect(dvec2(case, -PAST), dvec2(wall, FENCE_L)))?
                .union(&rect(
                    dvec2(case, end - FENCE_L),
                    dvec2(wall, end + FENCE_T),
                ))?;
        }
        rounded(&all)
    }

    /// Where the crush ribs stand, seen from above: for each, the middle of
    /// its foot on its fence's face, and the way it points into the pocket.
    fn ribs(&self) -> [(DVec2, DVec2); 4] {
        let s = self.inward();
        let (wall, mid, end) = (self.x_wall, self.x_mid, self.y_end);
        let (aside, back) = (dvec2(-s, 0.0), dvec2(0.0, -1.0));
        let from = RIB_FROM_CORNER;
        [
            (dvec2(mid, from), aside),
            (dvec2(mid, end - from), aside),
            (dvec2(mid - s * from, end), back),
            (dvec2(wall + s * from, end), back),
        ]
    }

    /// The ledges under the board's four corners, seen from above, with
    /// the ground under the fences.
    fn ledges(&self, clear: f64) -> Result<Profile, Failed> {
        let s = self.inward();
        let (wall, mid, end) = (self.x_wall, self.x_mid, self.y_end);
        let grip = self.grip + clear;
        let all = self
            .fences()?
            .union(&rect(dvec2(mid - s * grip, -PAST), dvec2(mid, grip)))?
            .union(&rect(
                dvec2(wall - s * PAST, -PAST),
                dvec2(wall + s * grip, grip),
            ))?
            .union(&rect(dvec2(mid - s * grip, end - grip), dvec2(mid, end)))?
            .union(&rect(
                dvec2(wall - s * PAST, end - grip),
                dvec2(wall + s * grip, end),
            ))?;
        rounded(&all)
    }
}

/// One of the case's four walls.
#[derive(Debug, Clone, Copy)]
struct Wall {
    /// Makes the plane along the wall at a depth: `across` or `along`.
    plane: fn(f64) -> Plane,
    /// The depth of the wall's inner face.
    face: f64,
    /// +1 or -1, the way out of the case.
    out: f64,
}

impl Wall {
    /// The point, seen from above, this far along the wall, and this far into
    /// the case from the wall's inner face.
    fn point(&self, along: f64, into: f64) -> DVec2 {
        let plane = (self.plane)(self.face - self.out * into);
        (plane.origin + along * plane.x).truncate()
    }
}

/// A straight stretch of the lid's lip.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    /// The wall that the stretch is beside.
    wall: Wall,
    /// The ends of the stretch, along its wall.
    ends: [f64; 2],
}

impl Stretch {
    fn length(&self) -> f64 {
        self.ends[1] - self.ends[0]
    }

    /// The ends of the flat top of the snap's ridge, along the wall, if the
    /// stretch is long enough for a snap.
    fn snap(&self) -> Option<[f64; 2]> {
        let [a, b] = self.ends;
        let from_end = (1.0 - SNAP_SHARE) / 2.0 * (b - a);
        (self.length() >= LIP_SHORT).then_some([a + from_end, b - from_end])
    }

    /// Where the crush ribs are, along the wall.
    fn ribs(&self) -> Vec<f64> {
        let [a, b] = self.ends;
        if self.length() < LIP_LEAST {
            Vec::new()
        } else if self.length() < LIP_SHORT {
            vec![(a + b) / 2.0]
        } else {
            vec![a + LIP_RIB_FROM_END, b - LIP_RIB_FROM_END]
        }
    }
}

/// The case's measures, worked out from its parameters.
#[derive(Debug, Clone, PartialEq)]
struct Case {
    p: Params,
    /// The cavity's width and length.
    w: f64,
    l: f64,
    /// The top of the base's walls, which is the underside of the lid.
    z_rim: f64,
    /// The top of the lid.
    z_top: f64,
    /// The height of the RCA jacks' centers.
    rca_z: f64,
    /// The widest part of an RCA jack inside the case: its washer, or its
    /// hexagonal nut across the corners.
    wide: f64,
    esp: Board,
    dac: Board,
}

impl Case {
    fn new(p: &Params) -> Result<Self, Invalid> {
        let wrong = |field: &str, why: &str| Invalid {
            field: field.into(),
            why: why.into(),
        };
        if p.rca_hole >= p.rca_nut {
            return Err(wrong("rca_nut", "the nut must be wider than its hole"));
        }
        // A hexagonal nut, across its corners.
        let wide = (p.rca_nut / 30f64.to_radians().cos()).max(p.rca_washer);
        if p.rca_pitch < wide + 0.5 {
            return Err(wrong("rca_pitch", "the jacks would touch each other"));
        }
        let c = p.board_clear;
        // Between the boards is a fence for each. The DAC's jack is
        // between its board and the case's wall.
        let jack = DAC_JACK_SIDE + DAC_JACK_ROOM;
        let boards = ESP[0] + DAC[0] + 4.0 * c + 2.0 * FENCE_T + 0.5 + jack;
        // The S/PDIF jack reaches in from the side wall, and must stop
        // short of the right jack, which reaches in from the RCA wall.
        let jacks = p.rca_depth + NUT_SIDE + RCA_BODY / 2.0 + p.rca_pitch + wide / 2.0 + NUT_SIDE;
        let w = boards.max(p.rca_pitch + wide + 2.0 * NUT_SIDE).max(jacks);
        // Behind each board are its fences. The left and right jacks are
        // behind the longer board's fences, and the S/PDIF jack's washer
        // is behind the ESP32's.
        let behind = c + BEHIND + WORK;
        let l = (ESP[1].max(DAC[1]) + c + behind + p.rca_depth)
            .max(ESP[1] + c + behind + wide + NUT_ROOM + NUT_SIDE);
        let rca_z = FLOOR + wide / 2.0 + NUT_ROOM;
        let z_rim = rca_z + wide / 2.0 + NUT_ROOM;
        // As high as the boards may sit: the USB receptacle's hole must
        // stay below the wall's top, and the DAC's jack below the lid's
        // lip, which it is under.
        let usb_most = z_rim
            - 0.8
            - SMALL_CHAMFER
            - USB_CLEAR
            - USB_SHELL[1] / 2.0
            - USB_ABOVE_BOARD
            - p.esp_thickness;
        let jack_most = z_rim - LIP_H - 0.3 - DAC_JACK_H - p.dac_thickness;
        let standoff = STANDOFF.min(usb_most - FLOOR).min(jack_most - FLOOR);
        if standoff < STANDOFF_LEAST {
            return Err(wrong(
                "rca_washer",
                "a case this low has no room for the boards and their connectors",
            ));
        }
        let board = |side: f64, size: [f64; 2], thickness: f64, off: f64, grip: f64| {
            let x_case = side * w / 2.0;
            let x_wall = x_case - side * off;
            Board {
                x_case,
                x_wall,
                x_mid: x_wall - side * (size[0] + 2.0 * c),
                y_end: size[1] + 2.0 * c,
                z_under: FLOOR + standoff,
                z_top: FLOOR + standoff + thickness,
                catches: off > 0.0,
                grip,
            }
        };
        let esp = board(-1.0, ESP, p.esp_thickness, 0.0, ESP_GRIP);
        let dac = board(1.0, DAC, p.dac_thickness, jack, DAC_GRIP);
        let z_top = z_rim + LID_T;
        Ok(Self {
            p: p.clone(),
            w,
            l,
            z_rim,
            z_top,
            rca_z,
            wide,
            esp,
            dac,
        })
    }

    /// The height of the middle of the holes for the ESP32's LEDs.
    fn led_z(&self) -> f64 {
        self.esp.z_top + LED_HOLE_UP + LED_HOLE[1] / 2.0
    }

    /// The middle of the hole for the ESP32's user LED, across the case.
    fn led_x(&self) -> f64 {
        self.usb().x - LED_HOLE_ASIDE
    }

    /// The label for the ESP32's user LED, seen from above. It reads with the
    /// RCA jacks at the back, as the name does, and starts over the arrow.
    fn led_label(&self) -> Result<Profile, Failed> {
        let em = LED_LABEL_H / CAP_SHARE;
        let label = text_on_line(LED_LABEL, em, FONT, FontStyle::Bold).map_err(|why| Failed {
            doing: "label",
            why,
        })?;
        let [lo, _] = label.bounds();
        let from = dvec2(
            self.led_x() - LED_ARROW[1] / 2.0,
            -WALL + EDGE_CHAMFER + LED_LABEL_FROM_EDGE,
        );
        Ok(label.moved(from - lo))
    }

    /// The top of the recess round the USB receptacle, at the outside of the
    /// wall, where the recess is largest.
    fn usb_recess_top(&self) -> f64 {
        self.usb().y + USB_RECESS[1] / 2.0 + WALL - USB_WALL
    }

    /// The arrow that points down to the hole for the ESP32's user LED, as seen
    /// from outside the USB wall.
    fn led_arrow(&self) -> Profile {
        let [shaft, wide, head] = LED_ARROW;
        let x = self.led_x();
        let tip = self.usb_recess_top() + LED_ARROW_GAP;
        let top = self.z_rim - SMALL_CHAMFER - LED_ARROW_GAP;
        let neck = tip + head;
        Profile::polygon(&[
            dvec2(x, tip),
            dvec2(x + wide / 2.0, neck),
            dvec2(x + shaft / 2.0, neck),
            dvec2(x + shaft / 2.0, top),
            dvec2(x - shaft / 2.0, top),
            dvec2(x - shaft / 2.0, neck),
            dvec2(x - wide / 2.0, neck),
        ])
    }

    /// The outside of the case, seen from above: its middle and its size.
    fn outline(&self) -> (DVec2, DVec2) {
        (
            dvec2(0.0, self.l / 2.0),
            dvec2(self.w + 2.0 * WALL, self.l + 2.0 * WALL),
        )
    }

    /// A name, set in the middle of the lid, to read with the RCA jacks at
    /// the back. It is made smaller if it is too big for the lid.
    fn set_name(&self, name: &str) -> Result<Option<Profile>, Invalid> {
        let wrong = |why| Invalid {
            field: "names".into(),
            why,
        };
        let em = self.p.name_size / CAP_SHARE;
        let mut set: Option<Profile> = None;
        for (k, line) in name.trim().lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let line = text_on_line(line.trim(), em, FONT, FontStyle::Bold)
                .map_err(wrong)?
                .moved(dvec2(0.0, -LINE_SHARE * em * k as f64));
            set = Some(match set {
                Some(above) => above.union(&line).map_err(|e| wrong(e.to_string()))?,
                None => line,
            });
        }
        let Some(set) = set else {
            return Ok(None);
        };
        let [lo, hi] = set.bounds();
        let (middle, size) = self.outline();
        let [_, label] = self.led_label().map_err(|e| wrong(e.to_string()))?.bounds();
        // The name is in the middle, so it stays as far from the RCA jacks'
        // edge as it must from the LED's label.
        let room = dvec2(
            size.x - 2.0 * NAME_MARGIN,
            2.0 * (middle.y - label.y - NAME_FROM_LABEL),
        );
        let by = (room / (hi - lo)).min_element().min(1.0);
        Ok(Some(
            set.moved(-(lo + hi) / 2.0)
                .scaled(DVec2::splat(by))
                .moved(middle),
        ))
    }

    /// The centers of the right and left RCA jacks, in that order, across the
    /// case. They are as far from the S/PDIF jack's side as they can be.
    fn rca_xs(&self) -> [f64; 2] {
        let left = self.w / 2.0 - self.wide / 2.0 - NUT_SIDE;
        [left - self.p.rca_pitch, left]
    }

    /// The center of the S/PDIF jack, along the case. It is in the middle of
    /// the room between the ESP32's fences and the RCA wall, which leaves
    /// room for the lid's lip to go round the corner behind it.
    fn spdif_y(&self) -> f64 {
        let fence_end = self.esp.y_end - self.p.board_clear + BEHIND;
        let nearest = fence_end + WORK + self.wide / 2.0;
        let furthest = self.l - self.wide / 2.0 - NUT_SIDE;
        (nearest + furthest) / 2.0
    }

    /// Half the width of the gap in the lid's lip for a jack. The lip only
    /// reaches down beside the upper part of the jack's washer, where the
    /// washer is narrower than at its middle.
    fn jack_gap(&self) -> f64 {
        let r = self.wide / 2.0 + NUT_ROOM;
        let up = (self.z_rim - LIP_H - self.rca_z).max(0.0);
        (r * r - up * up).sqrt()
    }

    /// The ends of the gap in the lid's lip over the USB receptacle, if the
    /// receptacle stands higher than the lip's bottom.
    fn usb_gap(&self) -> Option<[f64; 2]> {
        let usb = self.usb();
        let half = USB_SHELL[0] / 2.0 + USB_CLEAR + 1.0;
        (usb.y + USB_SHELL[1] / 2.0 + USB_CLEAR + 0.3 > self.z_rim - LIP_H)
            .then_some([usb.x - half, usb.x + half])
    }

    /// The straight stretches of the lid's lip, between its corners and the
    /// gaps in it. The lip stops short of the corner beside the left jack, where
    /// the jack's washer leaves less room than the lip is thick.
    fn stretches(&self) -> Vec<Stretch> {
        let wall = |plane, face, out| Wall { plane, face, out };
        let x = self.w / 2.0 - LIP_GAP;
        let (y0, y1) = (LIP_GAP, self.l - LIP_GAP);
        let gap = self.jack_gap();
        let [right, left] = self.rca_xs();
        let usb = wall(across, 0.0, -1.0);
        let rca = wall(across, self.l, 1.0);
        let spdif = wall(along, -self.w / 2.0, -1.0);
        let dac = wall(along, self.w / 2.0, 1.0);
        let mut all = vec![
            (spdif, [y0, self.spdif_y() - gap]),
            (spdif, [self.spdif_y() + gap, y1]),
            // The lip beside the DAC stops where the left jack's gap begins.
            (dac, [y0, self.l - LIP_GAP - LIP_T - PAST]),
            (rca, [-x, right - gap]),
            (rca, [right + gap, left - gap]),
        ];
        match self.usb_gap() {
            Some([a, b]) => all.extend([(usb, [-x, a]), (usb, [b, x])]),
            None => all.push((usb, [-x, x])),
        }
        all.into_iter()
            .map(|(wall, ends)| Stretch { wall, ends })
            .collect()
    }

    /// Where a board's post presses, seen from above: its middle and its size.
    /// `on` is where that is on the board, as `ESP_POST` gives it.
    fn post(&self, board: &Board, on: [[f64; 2]; 2]) -> (DVec2, DVec2) {
        let c = self.p.board_clear;
        let [across, along] = on;
        let x = across.map(|from| board.x_wall + board.inward() * (c + from));
        let y = along.map(|from| board.y_end - c - from);
        (
            dvec2(x[0] + x[1], y[0] + y[1]) / 2.0,
            dvec2(x[1] - x[0], y[1] - y[0]).abs(),
        )
    }

    /// The flat part of the lid's underside that the antenna can stick to,
    /// seen from above: between the roots of the two posts, and between the
    /// lip at the USB wall and the lip at the RCA wall.
    fn antenna_room(&self) -> [DVec2; 2] {
        let (esp, esp_size) = self.post(&self.esp, ESP_POST);
        let (dac, dac_size) = self.post(&self.dac, DAC_POST);
        [
            dvec2(
                esp.x + esp_size.x / 2.0 + POST_FLARE,
                LIP_GAP + LIP_T + GUSSET,
            ),
            dvec2(
                dac.x - dac_size.x / 2.0 - POST_FLARE,
                self.l - LIP_GAP - LIP_T - GUSSET,
            ),
        ]
    }

    /// The center of the USB receptacle: its x and its z.
    fn usb(&self) -> DVec2 {
        dvec2(self.esp.center_x(), self.esp.z_top + USB_ABOVE_BOARD)
    }

    fn said(&self) -> String {
        let (_, size) = self.outline();
        format!("{:.1} x {:.1} x {:.1} mm", size.x, size.y, self.z_top)
    }
}

/// One drawing of the case.
struct Drawing<'a> {
    of: &'a Case,
    draw: &'a Draw,
}

impl Drawing<'_> {
    /// A hole of this shape through a wall, from `y0` to `y1`. `across`
    /// makes the plane the shape is drawn on at each depth: `across` for a
    /// wall that stands across the case, or `along` for a side wall, where
    /// the depths are x. Each of the hole's mouths is chamfered, if `both`,
    /// or only the one at `y0`.
    fn through(
        &self,
        shape: &Profile,
        across: fn(f64) -> Plane,
        y0: f64,
        y1: f64,
        both: bool,
    ) -> Result<Solid, Failed> {
        let k = SMALL_CHAMFER;
        let toward = (y1 - y0).signum();
        // Each cone goes on past its wall's face, so that no face of the
        // tool lies in that face.
        let wide = shape.offset(k + PAST)?;
        let mut sections = vec![
            wide.clone().on(across(y0 - toward * PAST)),
            shape.clone().on(across(y0 + toward * k)),
        ];
        if both {
            sections.push(shape.clone().on(across(y1 - toward * k)));
            sections.push(wide.on(across(y1 + toward * PAST)));
        } else {
            sections.push(shape.clone().on(across(y1)));
        }
        self.draw.loft(&sections)
    }

    /// The ridge of a stretch's snap, or the groove for it: a flat with four
    /// sloping sides, standing out toward the wall. It starts `PAST` behind
    /// the face of the lip, or of the wall for a groove.
    fn snap(&self, stretch: &Stretch, groove: bool) -> Result<Option<Solid>, Failed> {
        let Some([a, b]) = stretch.snap() else {
            return Ok(None);
        };
        let Wall { plane, face, out } = stretch.wall;
        let high = self.of.z_rim - SNAP_DOWN;
        // The groove is as deep as the ridge is high, but starts at the wall
        // and not at the lip, so it is deeper than the ridge reaches by the
        // lip's gap. That gap would also raise the groove's upper side.
        let (start, more, lower) = if groove {
            (face, GROOVE_MORE, SNAP_PULL + SNAP_HOLD * LIP_GAP)
        } else {
            (face - out * LIP_GAP, 0.0, 0.0)
        };
        let section = |reach: f64| {
            let back = SNAP - reach;
            rect(
                dvec2(a - back - more, high - SNAP_FLAT - SNAP_LEAD * back - more),
                dvec2(b + back + more, high + SNAP_HOLD * back - lower),
            )
            .on(plane(start + out * reach))
        };
        self.draw.loft(&[section(-PAST), section(SNAP)]).map(Some)
    }

    /// A crush rib: a thin upright ridge that comes to a point. `at` is the
    /// middle of its foot on the face it stands on, and `toward` is the way
    /// it points. `sections` lists its heights, from low to high, and how
    /// far it stands out at each.
    fn rib(&self, at: DVec2, toward: DVec2, sections: &[(f64, f64)]) -> Result<Solid, Failed> {
        let along = toward.perp() * RIB_W / 2.0;
        let sections: Vec<_> = sections
            .iter()
            .map(|&(z, proud)| {
                let foot = at - toward * PAST;
                let plan = [
                    foot - along,
                    foot + along,
                    at + along,
                    at + toward * proud,
                    at - along,
                ];
                Profile::polygon_wound(&plan).0.on(level(z))
            })
            .collect();
        self.draw.loft(&sections)
    }

    // The base

    /// A board's ledges, fences and crush ribs, to stand on the floor.
    fn cradle(&self, board: &Board) -> Result<Vec<Solid>, Failed> {
        let z0 = FLOOR - PAST;
        let top = board.z_top - FENCE_BELOW;
        let ledges = board.ledges(self.of.p.board_clear)?;
        let mut parts = vec![
            self.draw.up(&ledges, z0, board.z_under - z0)?,
            self.draw.up(&board.fences()?, z0, top - z0)?,
        ];
        // A rib stands out by the room the board has on both sides and by
        // what the board squashes, since it pushes the board all the way
        // to the other side.
        let proud = 2.0 * self.of.p.board_clear + CRUSH;
        for (at, toward) in board.ribs() {
            // The top's point stands a little off the fence's face, since a
            // section with three points in a line can't be lofted, and one
            // nearly so leaves faces too small to print. The rib
            // starts lower than its fence and ends lower, since brepkit
            // refuses to fuse solids whose ends are level.
            let (low, high) = (z0 - 0.2, top - 0.1);
            parts.push(self.rib(
                at,
                toward,
                &[(low, proud), (high - RIB_LEAD, proud), (high, 0.1)],
            )?);
        }
        Ok(parts)
    }

    /// The catches on the USB wall over the near corners of a board that
    /// has them.
    fn catches(&self, board: &Board) -> Result<Vec<Solid>, Failed> {
        if !board.catches {
            return Ok(Vec::new());
        }
        let s = board.inward();
        let z = board.z_top + HOLD_GAP;
        let [reach, width, height] = CATCH;
        let corners = [
            [board.x_wall - s * PAST, board.x_wall + s * width],
            [board.x_mid - s * (width + 0.2), board.x_mid - s * 0.2],
        ];
        corners
            .into_iter()
            .map(|[a, b]| {
                self.block(
                    dvec3(a.min(b), -PAST, z),
                    dvec3(a.max(b), reach, z + height),
                )
            })
            .collect()
    }

    /// The hole in the USB wall that the USB receptacle sits in.
    fn usb_opening(&self) -> Result<Solid, Failed> {
        let shell = DVec2::from(USB_SHELL) + DVec2::splat(2.0 * USB_CLEAR);
        let hole = rrect(self.of.usb(), shell, shell.y / 2.0 - 0.1);
        self.through(&hole, across, -USB_WALL, 0.0, true)
    }

    /// The recess in the outside of the USB wall for the body of the plug. Its
    /// sides slope out at 45 degrees, so that its top prints without support.
    fn usb_recess(&self) -> Result<Solid, Failed> {
        let bottom = rrect(self.of.usb(), DVec2::from(USB_RECESS), USB_RECESS_R);
        let deep = WALL - USB_WALL;
        self.draw.loft(&[
            bottom.offset(deep + PAST)?.on(across(-WALL - PAST)),
            bottom.on(across(-USB_WALL)),
        ])
    }

    /// The holes in the USB wall that show the ESP32's LEDs.
    fn led_holes(&self) -> Result<Vec<Solid>, Failed> {
        let size = DVec2::from(LED_HOLE);
        [-1.0, 1.0]
            .into_iter()
            .map(|side| {
                let at = dvec2(self.of.usb().x + side * LED_HOLE_ASIDE, self.of.led_z());
                let hole = rrect(at, size, size.x / 2.0 - 0.1);
                self.through(&hole, across, -USB_WALL, 0.0, true)
            })
            .collect()
    }

    /// The arrow to the user LED's hole, inlaid in the USB wall. It stands
    /// `proud` of the wall's outside: 0 for the inlay, and more for the tool
    /// that cuts its place.
    fn led_arrow(&self, proud: f64) -> Result<Solid, Failed> {
        let arrow = self.of.led_arrow().on(across(LED_ARROW_D - WALL));
        self.draw.extrude(&arrow, LED_ARROW_D + proud)
    }

    /// The notch in the top of the USB wall. Its floor slopes up into the
    /// wall, to lead a blade under the lid.
    fn notch(&self) -> Result<Solid, Failed> {
        let z = self.of.z_rim;
        let section = |y: f64| {
            // How far into the wall this section is.
            let into = y + WALL;
            rect(
                dvec2(NOTCH_X - NOTCH_W / 2.0 + into, z - NOTCH_H + into),
                dvec2(NOTCH_X + NOTCH_W / 2.0 - into, z + PAST),
            )
            .on(across(y))
        };
        self.draw
            .loft(&[section(-WALL - PAST), section(-WALL + NOTCH_H)])
    }

    /// The base, with a name cut into its underside if it has one.
    fn base(&self, name: Option<&Profile>) -> Result<Solid, Failed> {
        let of = self.of;
        let (middle, size) = of.outline();
        let shell = self
            .draw
            .up(&rrect(middle, size, CORNER_R), 0.0, of.z_rim)?
            .chamfer(EDGE_CHAMFER, |edge| flat_at(edge, 0.0))?
            .chamfer(SMALL_CHAMFER, |edge| flat_at(edge, of.z_rim))?;
        // The cavity, its mouth widened to lead the lid's lip in.
        let cavity = rrect(middle, dvec2(of.w, of.l), CAVITY_R);
        let hollow = self.draw.loft(&[
            cavity.clone().on(level(FLOOR)),
            cavity.clone().on(level(of.z_rim - LEAD_IN)),
            cavity.offset(LEAD_IN)?.on(level(of.z_rim)),
        ])?;
        let mut body = vec![shell.cut(&hollow)?];
        let mut cuts = vec![self.usb_recess()?, self.usb_opening()?];
        for board in [&of.esp, &of.dac] {
            body.extend(self.cradle(board)?);
            body.extend(self.catches(board)?);
        }
        cuts.extend(self.led_holes()?);
        cuts.push(self.led_arrow(PAST)?);
        cuts.push(self.notch()?);
        for x in of.rca_xs() {
            let hole = Profile::circle(dvec2(x, of.rca_z), of.p.rca_hole / 2.0);
            cuts.push(self.through(&hole, across, of.l, of.l + WALL, true)?);
        }
        let hole = Profile::circle(dvec2(of.spdif_y(), of.rca_z), of.p.rca_hole / 2.0);
        let side = -of.w / 2.0;
        cuts.push(self.through(&hole, along, side, side - WALL, true)?);
        for stretch in of.stretches() {
            cuts.extend(self.snap(&stretch, true)?);
        }
        if let Some(name) = name {
            cuts.push(self.base_inlay(name)?);
        }
        self.draw.fuse(&body)?.cut_all(&cuts)
    }

    /// A name, flush in the base's underside.
    fn base_inlay(&self, name: &Profile) -> Result<Solid, Failed> {
        self.draw.up(name, 0.0, INLAY_D)
    }

    // The lid

    /// The lip, seen from above: along all four walls, its ends and corners
    /// rounded, with a gap for each jack, and one over the USB receptacle if
    /// that needs it. The parts of the lip along the RCA wall stop the lid
    /// from sliding that way.
    fn lip(&self) -> Result<Profile, Failed> {
        let of = self.of;
        let middle = dvec2(0.0, of.l / 2.0);
        let outer = dvec2(of.w, of.l) - DVec2::splat(2.0 * LIP_GAP);
        let inner = outer - DVec2::splat(2.0 * LIP_T);
        // Wider than the lean of the lip's bottom edges, so that the lean
        // leaves each rounded corner an arc.
        let r = LIP_LEAN + 0.2;
        let mut lip = rrect(middle, outer, r)
            .difference(&rrect(middle, inner, r))?
            .difference(&rect(
                dvec2(-of.w, of.spdif_y() - of.jack_gap()),
                dvec2(
                    LIP_GAP + LIP_T + PAST - of.w / 2.0,
                    of.spdif_y() + of.jack_gap(),
                ),
            ))?;
        // The left jack's gap goes on past the corner beside that jack.
        let [right, left] = of.rca_xs();
        for (x, end) in [(right, right + of.jack_gap()), (left, of.w)] {
            lip = lip.difference(&rect(
                dvec2(x - of.jack_gap(), of.l - LIP_GAP - LIP_T - PAST),
                dvec2(end, of.l + PAST),
            ))?;
        }
        if let Some([a, b]) = of.usb_gap() {
            lip = lip.difference(&rect(dvec2(a, -PAST), dvec2(b, LIP_GAP + LIP_T + PAST)))?;
        }
        lip.offset(-r)?.offset(r)
    }

    /// The gusset between the lid and a stretch of the lip. Its ends slope
    /// like its face. A stretch too short for a gusset has none.
    fn gusset(&self, stretch: &Stretch) -> Result<Option<Solid>, Failed> {
        let of = self.of;
        let wall = stretch.wall;
        // The corners of the cavity, along this wall.
        let corners = if (wall.plane)(0.0).x == DVec3::X {
            [-of.w / 2.0, of.w / 2.0]
        } else {
            [0.0, of.l]
        };
        let from_end = |end: f64| {
            let at_corner = corners.iter().any(|c| (c - end).abs() < LIP_T);
            if at_corner { GUSSET_FROM_CORNER } else { 0.3 }
        };
        let [a, b] = stretch.ends;
        let (a, b) = (a + from_end(a), b - from_end(b));
        if b - a < 2.0 * GUSSET + 1.0 {
            return Ok(None);
        }
        // `out` is how far the gusset stands out from the lip at a height.
        // The gusset starts inside the lip and ends inside the lid.
        let section = |out: f64| {
            let back = GUSSET - out;
            let inner = LIP_GAP + LIP_T;
            rect(
                wall.point(a + back, inner - 1.0),
                wall.point(b - back, inner + out),
            )
            .on(level(of.z_rim - back))
        };
        self.draw
            .loft(&[section(-0.1), section(GUSSET + PAST - 0.1)])
            .map(Some)
    }

    /// The post on the lid that holds down a board's far end. `on` is where it
    /// presses, across the board and along it, and `z` is the height of what
    /// it presses on.
    fn post(&self, board: &Board, on: [[f64; 2]; 2], z: f64) -> Result<Solid, Failed> {
        let (middle, size) = self.of.post(board, on);
        let section = |more: f64, z: f64| {
            rrect(middle, size + DVec2::splat(2.0 * more), POST_R + more).on(level(z))
        };
        let z = z + POST_GAP;
        self.draw.loft(&[
            section(-SMALL_CHAMFER, z),
            section(0.0, z + SMALL_CHAMFER),
            section(POST_FLARE, self.of.z_rim + PAST - 0.15),
        ])
    }

    /// The lid, with the LED's label cut into its top, and a name if it has one.
    fn lid(&self, name: Option<&Profile>) -> Result<Solid, Failed> {
        let of = self.of;
        let (middle, size) = of.outline();
        let plate = self
            .draw
            .up(&rrect(middle, size, CORNER_R), of.z_rim, LID_T)?
            .chamfer(EDGE_CHAMFER, |edge| flat_at(edge, of.z_top))?
            .chamfer(SMALL_CHAMFER, |edge| flat_at(edge, of.z_rim))?;
        let lip = self.lip()?;
        // The lip's bottom edges lean in, to lead it into the base.
        let z_lean = of.z_rim - LIP_H + LIP_LEAN;
        let mut parts = vec![
            plate,
            self.draw.up(&lip, z_lean, of.z_rim + PAST - z_lean)?,
            self.draw.taper(&lip.on(level(z_lean)), -LIP_LEAN, 45.0)?,
        ];
        for stretch in of.stretches() {
            parts.extend(self.snap(&stretch, false)?);
            parts.extend(self.gusset(&stretch)?);
            let Wall { plane, face, out } = stretch.wall;
            let plane = plane(face - out * LIP_GAP);
            // The plane's origin is on the lip's face, and the lip's face is
            // square to the axis that the origin is on.
            let toward = out
                * if plane.x == DVec3::X {
                    DVec2::Y
                } else {
                    DVec2::X
                };
            // The rib's ends are not level with the lip's, since brepkit
            // refuses to fuse solids whose ends are level.
            let (low, high) = (z_lean + 0.1, of.z_rim + PAST - 0.2);
            let proud = LIP_GAP + LIP_CRUSH;
            for along in stretch.ribs() {
                let at = (plane.origin + along * plane.x).truncate();
                parts.push(self.rib(
                    at,
                    toward,
                    &[(low, 0.05), (low + RIB_LEAD, proud), (high, proud)],
                )?);
            }
        }
        parts.push(self.post(&of.esp, ESP_POST, of.esp.z_top + ESP_SHIELD_H)?);
        parts.push(self.post(&of.dac, DAC_POST, of.dac.z_top + DAC_JACK_H)?);
        let mut cuts = vec![self.lid_inlay(&of.led_label()?)?];
        if let Some(name) = name {
            cuts.push(self.lid_inlay(name)?);
        }
        self.draw.fuse(&parts)?.cut_all(&cuts)
    }

    /// A name or a label, flush in the lid's top.
    fn lid_inlay(&self, name: &Profile) -> Result<Solid, Failed> {
        self.draw.up(name, self.of.z_top - INLAY_D, INLAY_D)
    }

    // For reference

    /// A box, corner to corner.
    fn block(&self, lo: DVec3, hi: DVec3) -> Result<Solid, Failed> {
        self.draw.block(lo, hi)
    }

    /// A board lying in its pocket, with the parts that stand on it. Each
    /// part is a block between two corners, low and high. A corner's x is measured from the board's
    /// edge at the case's wall toward the middle of the case, its y from
    /// the board's end at the USB wall, and its z from the board's top.
    fn board(&self, board: &Board, size: [f64; 2], parts: &[[DVec3; 2]]) -> Result<Solid, Failed> {
        let c = self.of.p.board_clear;
        let s = board.inward();
        let edge = board.x_wall + s * c;
        let block = |lo: DVec3, hi: DVec3| {
            let (a, b) = (edge + s * lo.x, edge + s * hi.x);
            self.block(
                dvec3(a.min(b), c + lo.y, lo.z),
                dvec3(a.max(b), c + hi.y, hi.z),
            )
        };
        let mut solids = vec![block(
            dvec3(0.0, 0.0, board.z_under),
            dvec3(size[0], size[1], board.z_top),
        )?];
        let up = board.z_top * DVec3::Z;
        for &[lo, hi] in parts {
            solids.push(block(lo + up - 0.1 * DVec3::Z, hi + up)?);
        }
        self.draw.fuse(&solids)
    }

    /// An RCA jack in its hole: its barrel and a washer outside the wall,
    /// its thread through it, and a washer, its nut and its solder tab
    /// inside. `wall` makes the
    /// plane the jack is drawn on, as for `through`, and `at` is the jack's
    /// center on that plane. `inside` is the wall's inner face, and `out`
    /// is +1 or -1, the way from there out of the case.
    fn rca(
        &self,
        wall: fn(f64) -> Plane,
        at: DVec2,
        inside: f64,
        out: f64,
    ) -> Result<Solid, Failed> {
        let p = &self.of.p;
        let rod = |d: f64, from: f64, to: f64| {
            let (a, b) = (inside + out * from, inside + out * to);
            // A profile is extruded along its plane's x cross y, so it is
            // drawn at whichever end that leads away from.
            let plane = wall(0.0);
            let forward = plane.x.cross(plane.y).element_sum() > 0.0;
            let start = if forward { a.min(b) } else { a.max(b) };
            let round = Profile::circle(at, d / 2.0);
            self.draw.extrude(&round.on(wall(start)), (b - a).abs())
        };
        self.draw.fuse(&[
            rod(8.3, WALL + 0.9, WALL + 10.0)?,
            rod(p.rca_washer, WALL, WALL + 1.0)?,
            rod(RCA_THREAD.min(p.rca_hole), -p.rca_depth, WALL + 0.1)?,
            rod(p.rca_washer, -1.0, 0.0)?,
            rod(p.rca_nut, -3.0, -0.9)?,
        ])
    }

    /// What goes in the case: the two boards, the antenna and the three jacks.
    fn bought(&self) -> Result<Vec<Piece>, Failed> {
        let of = self.of;
        let piece = |solid: Solid, name: &str, parent: &str, color: &str| {
            Piece::builder()
                .solid(solid)
                .name(name)
                .parent(parent)
                .color(color)
                .build()
        };
        let usb = (ESP[0] - USB_SHELL[0]) / 2.0;
        let usb_top = USB_ABOVE_BOARD + USB_SHELL[1] / 2.0;
        let jack_end = DAC[1] - DAC_JACK_FROM_END;
        let [shield_x, shield_y] = ESP_SHIELD;
        let [ufl_x, ufl_y, ufl, ufl_h] = ESP_UFL;
        // The antenna lies at the USB end of its room, away from the jacks.
        let [lo, hi] = of.antenna_room();
        let [wide, long, thick] = ANTENNA;
        let from = dvec2((lo.x + hi.x - wide) / 2.0, lo.y + 0.5);
        let mut pieces = vec![
            piece(
                self.board(
                    &of.esp,
                    ESP,
                    &[
                        [
                            dvec3(usb, -USB_OVERHANG, 0.0),
                            dvec3(usb + USB_SHELL[0], 5.8, usb_top),
                        ],
                        [
                            dvec3(shield_x[0], shield_y[0], 0.0),
                            dvec3(shield_x[1], shield_y[1], ESP_SHIELD_H),
                        ],
                        [
                            dvec3(ufl_x - ufl / 2.0, ufl_y - ufl / 2.0, 0.0),
                            dvec3(ufl_x + ufl / 2.0, ufl_y + ufl / 2.0, ufl_h),
                        ],
                    ],
                )?,
                "XIAO ESP32S3",
                "boards",
                "seagreen",
            ),
            piece(
                self.block(
                    from.extend(of.z_rim - thick),
                    (from + dvec2(wide, long)).extend(of.z_rim),
                )?,
                "antenna",
                "boards",
                "black",
            ),
            piece(
                self.board(
                    &of.dac,
                    DAC,
                    &[[
                        dvec3(-DAC_JACK_SIDE, jack_end - DAC_JACK[1], 0.0),
                        dvec3(DAC_JACK[0] - DAC_JACK_SIDE, jack_end, DAC_JACK_H),
                    ]],
                )?,
                "PCM5102A",
                "boards",
                "purple",
            ),
        ];
        // Left and right are as seen by someone who faces the back of the
        // case, so the left jack is the one behind the DAC, on the +x side.
        let jacks = [("right", "red"), ("left", "white")];
        for (x, (name, color)) in of.rca_xs().into_iter().zip(jacks) {
            let jack = self.rca(across, dvec2(x, of.rca_z), of.l, 1.0)?;
            pieces.push(piece(jack, name, "jacks", color));
        }
        let spdif = self.rca(along, dvec2(of.spdif_y(), of.rca_z), -of.w / 2.0, -1.0)?;
        pieces.push(piece(spdif, "S/PDIF", "jacks", "orange"));
        Ok(pieces)
    }
}

/// Whether an edge lies flat at this height.
fn flat_at(edge: &crate::Edge, z: f64) -> bool {
    let at = |p: DVec3| (p.z - z).abs() < 1e-6;
    at(edge.middle) && edge.ends.into_iter().all(at)
}

pub struct SendspinAudio;

impl Project for SendspinAudio {
    type Params = Params;

    fn name(&self) -> &'static str {
        "sendspin-audio"
    }

    fn description(&self) -> &'static str {
        "A snap-together case for a XIAO ESP32S3, a PCM5102A DAC and three RCA jacks"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        if params.names.is_empty() {
            return Err(Invalid {
                field: "names".into(),
                why: "there must be at least one name, which may be empty".into(),
            });
        }
        let of = Rc::new(Case::new(params)?);
        let said = of.said();
        let shown = of.clone();
        let (color, name_color) = (params.color.clone(), params.name_color.clone());
        // Inside the case, between the floor and the lid.
        let (z_in, z_rim) = (FLOOR + 0.1, of.z_rim);
        let (half_w, l) = (of.w / 2.0, of.l);
        let inside = move |found: &Finding| found.kind == Kind::Sharp && found.high > z_in;
        // One case is just "base" and "lid". Several are numbered rather than
        // called by their names, which can repeat, or have what a file's name
        // can't.
        let numbered = |what: &str| -> Vec<String> {
            match params.names.len() {
                1 => vec![what.into()],
                n => (1..=n).map(|k| format!("{what}-{k}")).collect(),
            }
        };
        let (base_names, lid_names) = (numbered("base"), numbered("lid"));
        let mut bases = Vec::new();
        for (name, line) in base_names.iter().zip(&params.names) {
            // The underside is seen from below, so its name is mirrored. The
            // case's middle is at x = 0, so the name stays in the middle.
            let set = of.set_name(line)?.map(|set| set.flipped());
            let named = match &set {
                Some(_) => format!("{:?} inlaid in its underside", line.trim()),
                None => "no name on it".into(),
            };
            let (base, color, name_color) = (of.clone(), color.clone(), name_color.clone());
            bases.push(Object {
                name: name.clone(),
                description: format!(
                    "The tray the boards lie in, with the USB opening, a hole for each of \
                         the ESP32's LEDs, the RCA jacks' holes, and {named}. With its lid, the case is {said}"
                ),
                draw: Box::new(move |draw| {
                    let drawing = Drawing { of: &base, draw };
                    let mut pieces = vec![
                        Piece::builder()
                            .solid(drawing.base(set.as_ref())?)
                            .name("base")
                            .parent("base")
                            .color(&color)
                            .build(),
                        Piece::builder()
                            .solid(drawing.led_arrow(0.0)?)
                            .name("spdif arrow")
                            .parent("base")
                            .color(&name_color)
                            .build(),
                    ];
                    if let Some(set) = &set {
                        pieces.push(
                            Piece::builder()
                                .solid(drawing.base_inlay(set)?)
                                .name("name")
                                .parent("base")
                                .color(&name_color)
                                .several(true)
                                .build(),
                        );
                    }
                    Ok(pieces)
                }),
                count: 1,
                settings: OrcaSettings::default(),
                tuning: Vec::new(),
                skip_audit: vec![
                    Skip::new(
                        "The ledges, fences, ribs and catches that hold the boards are inside \
                             the case, and a chamfer would take away what little of a board they \
                             hold",
                        move |found, _| {
                            inside(found) && found.high < z_rim - LIP_H && found.at.y > 0.0
                        },
                    ),
                    Skip::new(
                        "The ends of the notch are 1 mm long, and the lid's edge lies over \
                             them when the case is closed",
                        move |found, _| {
                            found.kind == Kind::Sharp
                                && found.at.y < 0.0
                                && (found.at.x - NOTCH_X).abs() < NOTCH_W / 2.0
                                && found.low > z_rim - 0.1
                        },
                    ),
                ],
            });
        }
        let mut lids = Vec::new();
        for (name, line) in lid_names.iter().zip(&params.names) {
            let set = of.set_name(line)?;
            let description = match &set {
                Some(_) => format!(
                    "Snaps onto the base, top down on the bed, {:?} inlaid in its top",
                    line.trim()
                ),
                None => "Snaps onto the base, top down on the bed, with no name on it".into(),
            };
            let (lid, color, name_color) = (of.clone(), color.clone(), name_color.clone());
            lids.push(Object {
                name: name.clone(),
                description,
                draw: Box::new(move |draw| {
                    let drawing = Drawing { of: &lid, draw };
                    // Top down, and back over the middle of the bed.
                    let top_down = Placement::moved(dvec3(0.0, lid.l, lid.z_top))
                        * Placement::turned(DVec3::X, 180.0);
                    let mut pieces = vec![
                        Piece::builder()
                            .solid(drawing.lid(set.as_ref())?)
                            .name("lid")
                            .parent("lid")
                            .color(&color)
                            .place(top_down)
                            .build(),
                        Piece::builder()
                            .solid(drawing.lid_inlay(&lid.led_label()?)?)
                            .name("spdif label")
                            .parent("lid")
                            .color(&name_color)
                            .place(top_down)
                            .several(true)
                            .build(),
                    ];
                    if let Some(set) = &set {
                        pieces.push(
                            Piece::builder()
                                .solid(drawing.lid_inlay(set)?)
                                .name("name")
                                .parent("lid")
                                .color(&name_color)
                                .place(top_down)
                                .several(true)
                                .build(),
                        );
                    }
                    Ok(pieces)
                }),
                count: 1,
                settings: OrcaSettings::default(),
                tuning: Vec::new(),
                skip_audit: vec![Skip::new(
                    "The lip's crush ribs must be sharp for the walls to squash them, and \
                         the ends of the snaps' ridges are about 1 mm long and hidden in the \
                         walls' grooves",
                    move |found, _| {
                        // Further out than the lip's own face.
                        let out = found.at.x.abs() > half_w - LIP_GAP + 0.01
                            || found.at.y < LIP_GAP - 0.01
                            || found.at.y > l - LIP_GAP + 0.01;
                        found.kind == Kind::Sharp
                            && out
                            && found.high < z_rim + 1e-3
                            && found.low > z_rim - LIP_H
                    },
                )],
            });
        }
        let (first_base, first_lid) = (base_names[0].clone(), lid_names[0].clone());
        let on_plate = base_names.into_iter().chain(lid_names).collect();
        let mut objects = bases;
        objects.extend(lids);
        Ok(Design {
            objects,
            views: vec![View {
                name: "assembly".into(),
                description: "The first case, closed, with the boards and the RCA jacks in it"
                    .into(),
                uses: vec![first_base.clone(), first_lid.clone()],
                arrange: Box::new(move |draw, objects| {
                    let mut pieces = objects[&first_base].clone();
                    pieces.extend(objects[&first_lid].iter().cloned());
                    pieces.extend(Drawing { of: &shown, draw }.bought()?);
                    Ok(pieces)
                }),
            }],
            plates: vec![on_plate],
            ..Design::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn design(params: Value) -> Result<Design, Invalid> {
        crate::DynProject::design(&SendspinAudio, &params, &Printer::u1())
    }

    #[test]
    fn the_case_is_as_wide_as_two_jacks_reach_and_as_long_as_the_dac_and_a_jack() {
        let case = Case::new(&Params::default()).unwrap();
        assert!((case.w - 46.55).abs() < 1e-9, "{}", case.w);
        assert!((case.l - 51.8).abs() < 1e-9, "{}", case.l);
        // The S/PDIF jack stops short of the right jack.
        let tip = -case.w / 2.0 + case.p.rca_depth;
        assert!(tip < case.rca_xs()[0] - RCA_BODY / 2.0);
        // The S/PDIF jack's washer is behind the ESP32's fences.
        assert!(case.spdif_y() - case.wide / 2.0 > case.esp.y_end + 2.0);
        // The boards' pockets don't reach each other's fences.
        assert!(case.esp.x_mid + FENCE_T < case.dac.x_mid - FENCE_T);
    }

    #[test]
    fn the_lid_bears_on_every_wall_and_snaps_into_every_wall() {
        let case = Case::new(&Params::default()).unwrap();
        let stretches = case.stretches();
        for (face, out) in [
            (-case.w / 2.0, -1.0),
            (case.w / 2.0, 1.0),
            (0.0, -1.0),
            (case.l, 1.0),
        ] {
            let on = |s: &&Stretch| s.wall.face == face && s.wall.out == out;
            assert!(stretches.iter().filter(on).any(|s| s.snap().is_some()));
            let ribs: usize = stretches.iter().filter(on).map(|s| s.ribs().len()).sum();
            assert!(ribs >= 2, "{ribs} ribs on the wall at {face}");
        }
        // The lip goes round the corner behind the S/PDIF jack, with a crush
        // rib on both sides of the corner.
        let corner = stretches
            .iter()
            .find(|s| s.wall.face == -case.w / 2.0 && s.ends[0] > case.spdif_y())
            .unwrap();
        assert!(corner.length() > 5.0 && corner.ribs().len() == 1);
        // Each groove, at its widest, stays clear of the ribs beside it.
        for stretch in &stretches {
            if let Some([a, _]) = stretch.snap() {
                let groove = a - SNAP - GROOVE_MORE;
                assert!(groove > stretch.ribs()[0] + RIB_W / 2.0 + 0.2);
            }
        }
    }

    #[test]
    fn a_usb_plug_reaches_the_receptacle_through_the_thick_wall() {
        let case = Case::new(&Params::default()).unwrap();
        const { assert!(USB_WALL - USB_OVERHANG < 0.1) };
        // The largest body that the USB-C standard allows a plug.
        const { assert!(USB_RECESS[0] > 12.35 && USB_RECESS[1] > 6.5) };
        // The holes for the LEDs, with their chamfers, are in the recess.
        const LED_EDGE: f64 = LED_HOLE_ASIDE + LED_HOLE[0] / 2.0 + SMALL_CHAMFER;
        const { assert!(LED_EDGE < USB_RECESS[0] / 2.0) };
        // The recess stays above the chamfer on the bottom of the case, and
        // clear of the arrow's top.
        let bottom = 2.0 * case.usb().y - case.usb_recess_top();
        assert!(bottom > EDGE_CHAMFER + 1.0, "{bottom}");
        assert!(case.usb_recess_top() + LED_ARROW_GAP + LED_ARROW[2] < case.z_rim - 1.0);
    }

    #[test]
    fn the_antenna_fits_on_the_lid_between_the_posts() {
        let case = Case::new(&Params::default()).unwrap();
        let [lo, hi] = case.antenna_room();
        // Seeed's other antenna for its XIAO boards is the larger one, at 20
        // by 40 mm. Either may come with the board.
        for size in [dvec2(ANTENNA[0], ANTENNA[1]), dvec2(20.0, 40.0)] {
            assert!((hi - lo).cmpge(size + 1.0).all(), "{}", hi - lo);
        }
        // The ESP32's post presses on the shield, and on nothing beside it.
        let [across, along] = ESP_SHIELD;
        let from_end = [ESP[1] - along[1], ESP[1] - along[0]];
        assert!(ESP_POST[0][0] > across[0] && ESP_POST[0][1] < across[1]);
        assert!(ESP_POST[1][0] > from_end[0] && ESP_POST[1][1] < from_end[1]);
    }

    #[test]
    fn a_long_name_is_made_to_fit_and_an_empty_one_is_left_out() {
        let case = Case::new(&Params::default()).unwrap();
        let name = case.set_name("A very long name indeed").unwrap().unwrap();
        let [lo, hi] = name.bounds();
        let (_, size) = case.outline();
        assert!(hi.x - lo.x <= size.x - 2.0 * NAME_MARGIN + 1e-6);
        assert_eq!(case.set_name(" ").unwrap(), None);
        // On two lines, the same name is set bigger.
        let height = |name: &str| {
            let [lo, hi] = case.set_name(name).unwrap().unwrap().bounds();
            hi.y - lo.y
        };
        assert!(height("paho\noffice") > 2.0 * height("paho office"));
    }

    #[test]
    fn each_name_gets_a_base_and_a_lid() {
        let made = |names: Value| {
            let design = design(json!({ "names": names })).unwrap();
            let made: Vec<(String, u32)> = design
                .objects
                .iter()
                .map(|o| (o.name.clone(), o.count))
                .collect();
            made
        };
        let of = |name: &str, count| (name.to_string(), count);
        assert_eq!(made(json!(["din"])), [of("base", 1), of("lid", 1)]);
        assert_eq!(
            made(json!(["din", "din", ""])),
            [
                of("base-1", 1),
                of("base-2", 1),
                of("base-3", 1),
                of("lid-1", 1),
                of("lid-2", 1),
                of("lid-3", 1)
            ]
        );
        let wrong = design(json!({"names": []})).err().unwrap();
        assert_eq!(wrong.field, "names");
    }

    #[test]
    fn jacks_that_do_not_fit_name_their_parameter() {
        let wrong = design(json!({"rca_pitch": 10})).err().unwrap();
        assert_eq!(wrong.field, "rca_pitch");
        let wrong = design(json!({"rca_hole": 12, "rca_nut": 11}))
            .err()
            .unwrap();
        assert_eq!(wrong.field, "rca_nut");
    }
}
