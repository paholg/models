//! A card-sized score tracker for two players of The Fox in the Forest
//! Deluxe, to keep in the card box with the deck.
//!
//! Each player has two tracks, sixes and ones, and a slider in each, with a
//! rupee on top whose point is over the score's label. The sliders ride in
//! channels under the face, their stems up through slots in it, keyed long
//! so they can't twist.
//!
//! - The top: the face, with the slots, the numbers inlaid and the channels
//!   under it. It prints face down, so every slot and channel wall is a
//!   wall.
//! - The back: drops into a recess inside the top's rim and closes the
//!   channels, with pins into holes in the top. Glue it on away from the
//!   channels; two grooves around each channel catch the squeeze-out.
//! - The sliders: a plate riding in the channel, with a stem up through the
//!   slot. Printed plate down. Each clicks into place at every score one of
//!   two ways (`detent`):
//!   - magnets: a disc magnet glued into the plate's underside, over one
//!     sealed in the back at each score. The print pauses with the back's
//!     pockets open, to drop those in, then roofs them over. Put every
//!     magnet in the back the same way up, and glue the sliders' to attract
//!     them; wells around the sliders' pockets take the excess glue.
//!   - arms: a spring arm down each side of the plate, fixed at both ends
//!     and bent out into a round hump in the middle, which clicks into
//!     scallops in the channel walls.
//! - The rupees: press onto the stems after the back is glued on. Printed
//!   flat, socket down.
//!
//! Put together: drop the sliders into the top's channels, glue on the
//! back, press on the rupees.
//!
//! x is along the tracks, y is toward player 1's half, z is up, the card's
//! underside at z = 0. Everything reads from the -x long edge: player 1's
//! sixes and ones, then player 0's, left to right, each counting up away
//! from the reader. A slider and a rupee are drawn on their own about the z
//! axis, the slider's plate and the rupee's socket on z = 0, and the rupee's
//! point toward -y.
//!
//! Each part is an object, and the four go on one plate, which pauses for
//! the back's magnets. "test" is three short tracks, at each of
//! `TEST_BUMPS` for arms or `TEST_LIFTS` for magnets, the dots on each
//! counting from the first. The view is the tracker put together.

use std::rc::Rc;

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Edge, Failed, FontStyle, Invalid, Object, OrcaSettings, Outline, Piece,
    Placement, Plane, Printer, Profile, Region, Segment, Solid, SurfacePattern, Typed, View,
    WallGenerator, text,
};

// Card

/// A sleeved card, a little under the box's cavity.
const CARD_X: f64 = 66.0;
const CARD_Y: f64 = 92.0;
const CARD_R: f64 = 3.0;
/// Roundovers on the card's outside edges: around the face, and around the
/// rim's underside, which has to stay under `RIM_W`.
const FACE_ROUND: f64 = 1.5;
const RIM_ROUND: f64 = 0.6;

// Face

const FACE_T: f64 = 1.6;
const FONT: &str = "TeX Gyre Bonum";
/// The digits' height.
const NUM_H: f64 = 4.0;
const NUM_DEPTH: f64 = 0.6;
const PITCH: f64 = 9.0;
/// Each track's places, 0 to 5 ones or sixes.
const PLACES: usize = 6;
/// Half the band each track takes up across the card, and from there to its
/// labels' ends. The rupee's point reaches past both, over the label.
const BAND: f64 = 5.5;
const NUM_GAP: f64 = 1.0;

// Slider

/// Clearance at the slider plate's ends.
const C: f64 = 0.3;
/// Between the plate's sides and the channel walls; only the humps touch.
const SIDE_C: f64 = 0.2;
/// Total up-and-down play of the plate in its channel.
const Z_PLAY: f64 = 0.4;
/// Thick enough for a floor under the magnets and a roof over them.
const BACK_T: f64 = 1.7;
/// The top's rim around the back, which drops into the recess it leaves.
const RIM_W: f64 = 1.2;
const FIT_C: f64 = 0.15;
/// Locating pins on the back, into holes in the top.
const PIN_D: f64 = 3.0;
const PIN_H: f64 = 1.5;
const PIN_CHAMFER: f64 = 0.4;
/// Grooves in the back around each channel catch glue before it reaches a
/// slider.
const MOAT_IN: f64 = 0.5;
const MOAT_W: f64 = 0.5;
const MOAT_D: f64 = 0.7;
/// A second groove this far outside the first, wherever there's room for it,
/// gives glue on the wider lands somewhere nearer to go.
const MOAT_GAP: f64 = 1.0;
/// The land left between any groove and the back's edge.
const MOAT_EDGE: f64 = 0.3;
/// The back's edge on the bed, chamfered against elephant's foot.
const BACK_FOOT: f64 = 0.3;
const PLATE_T: f64 = 1.5;
/// Plate size along and across the track.
const PLATE_L: f64 = 14.0;
const PLATE_W: f64 = 11.0;
const PLATE_CHAMFER: f64 = 0.8;
/// The plate's edge on the bed, chamfered against elephant's foot, for
/// magnets. With arms, the slits leave no room for it: see `arm_settings`.
const PLATE_FOOT: f64 = 0.3;
const STEM: f64 = 3.2;
const STEM_CHAMFER: f64 = 0.4;
/// A long key on the stem, in the slot, keeps the slider from twisting. It
/// stops this far under the face, short of the slot's chamfer.
const KEY_L: f64 = 8.0;
const KEY_C: f64 = 0.25;
const KEY_SHORT: f64 = 0.4;
const SLOT_CHAMFER: f64 = 0.4;
/// Each side has a spring arm fixed at both ends, so whichever way the
/// slider moves, the half of the arm behind the hump pulls it along in
/// tension; an arm with a free end buckles when it's pushed hump first. The
/// arm itself bends out into a round hump in the middle, one line wide
/// throughout, which lets it flex by bending rather than stretching:
/// `ARM_T` is one line only as `arm_settings` prints it.
const ARM_T: f64 = 0.45;
const ARM_H: f64 = 1.0;
const SLIT_W: f64 = 0.6;
const ARM_ROOT: f64 = 1.0;
/// How far each hump reaches past the channel wall, so how far the arms
/// flex.
const ENGAGE: f64 = 0.35;
/// Outside radius of the hump; smaller is steeper, for a harder click.
const HUMP_R: f64 = 3.0;
/// Rounds the hump into the arm either side.
const HUMP_FILLET: f64 = 1.0;
const NOTCH_C: f64 = 0.15;

// Magnets

/// Disc magnets: diameter, thickness.
const MAG_D: f64 = 5.0;
const MAG_T: f64 = 1.0;
/// Pocket clearance on the diameter.
const MAG_C: f64 = 0.2;
/// The channel floor over the back's magnets, printed after the pause. The
/// back is set to 0.1 mm layers over a 0.2 mm first one (see `fine`), so
/// every layer ends on a multiple of 0.1 and is sliced at its middle, 0.05
/// off one. With `BACK_T` one too, this puts the pockets' top and floor on
/// layer ends, midway between slicing planes: on a plane, the slicer could
/// take either side, and the pocket could lose a layer of its slack.
const MAG_ROOF: f64 = 0.3;
/// Height of the back's pockets over the magnets, so the nozzle clears them.
const MAG_SLACK: f64 = 0.1;
/// How far the slider's magnet sits above the plate's underside. With the
/// roof, and the slack if the magnet stays down, the gap between the
/// magnets: more is a softer click.
const MAG_LIFT: f64 = 0.2;
/// Wells around the slider's magnet pocket, for excess glue.
const MAG_WELL_D: f64 = 1.6;
const MAG_WELLS: u32 = 4;

// Rupee

/// From the stem to its point, and the radius of its round end.
const RUPEE_L: f64 = 7.5;
const RUPEE_H: f64 = 4.5;
const RUPEE_T: f64 = 3.5;
const RUPEE_WALL: f64 = 1.2;
const RUPEE_BEVEL: f64 = 1.5;
/// Rounds the point, at every inset.
const RUPEE_R: f64 = 1.0;
const RUPEE_LIFT: f64 = 0.5;
const SOCKET_D: f64 = 2.5;
/// Socket clearance around the stem; the ribs then take up `RIB_PRESS`.
const SOCKET_C: f64 = 0.1;
const RIB_PRESS: f64 = 0.1;
const RIB_W: f64 = 0.8;
const SOCKET_CHAMFER: f64 = 0.4;
/// Glue wells down the socket's corners, past the stem's chamfered corners
/// and below its tip, so glue has somewhere to go without holding the rupee
/// up.
const WELL_D: f64 = 1.2;
const WELL_EXTRA: f64 = 0.4;

// Test

const TEST_BUMPS: [f64; 3] = [0.25, 0.35, 0.45];
/// The sliders' `MAG_LIFT` on each track, for magnets.
const TEST_LIFTS: [f64; 3] = [0.2, 0.2, 0.2];
const TEST_N: usize = 3;

const CHAN_D: f64 = PLATE_T + Z_PLAY;
const Z_FACE: f64 = BACK_T + CHAN_D;
const TOP_H: f64 = Z_FACE + FACE_T;
/// Stem from the plate's top to its tip in the socket.
const STEM_LEN: f64 = Z_PLAY + FACE_T + RUPEE_LIFT + SOCKET_D;
const HS: f64 = STEM / 2.0;
const HW: f64 = PLATE_W / 2.0;
/// Channel half-width, and the slits' inner edge, out from the middle.
const CW: f64 = HW + SIDE_C;
const Y_CORE: f64 = HW - ARM_T - SLIT_W;
const MAG_HOLE: f64 = MAG_D + MAG_C;
/// The print pauses here, for the back's magnets: the top of their pockets.
const PAUSE: f64 = BACK_T - MAG_ROOF;

/// The test's tracks, spaced to fit a locating pin between each pair, clear
/// of the moats.
const TEST_DY: f64 = 2.0 * CW + 2.0 * (MOAT_IN + MOAT_W) + PIN_D + 2.0 * FIT_C + 2.0;
const TEST_X: f64 = (TEST_N - 1) as f64 * PITCH + PLATE_L + 8.0;
const TEST_Y: f64 = 3.0 * TEST_DY + 2.0;

const _: () = {
    // To a millionth, as sums of tenths are only so near.
    const NEAR: f64 = 1e-6;
    assert!(RIM_ROUND < RIM_W, "rim rounded away");
    assert!(FACE_ROUND < FACE_T, "face roundover reaches the channels");
    assert!(ARM_H <= PLATE_T, "arms taller than the plate");
    assert!(
        PAUSE - MAG_T - MAG_SLACK >= 0.3 - NEAR,
        "back too thin under the magnets"
    );
    let mut k = 0;
    while k < TEST_LIFTS.len() {
        assert!(
            PLATE_T - MAG_T - TEST_LIFTS[k] >= 0.2 - NEAR,
            "plate too thin over the magnet"
        );
        assert!(
            SLIT_W >= TEST_BUMPS[k] + 0.15,
            "slits too narrow for the arms to flex"
        );
        k += 1;
    }
    assert!(
        MAG_HOLE + MAG_WELL_D + 2.0 <= PITCH && MAG_HOLE + MAG_WELL_D + 2.0 <= PLATE_W,
        "magnets crowd each other or the plate's sides"
    );
    assert!(
        Y_CORE >= HS + KEY_C + 1.2,
        "plate core too narrow to bear on the face"
    );
    assert!(RUPEE_T - SOCKET_D >= 0.8, "rupee too thin over the socket");
    assert!(
        RUPEE_T - SOCKET_D - WELL_EXTRA >= 0.5,
        "rupee too thin over the glue wells"
    );
};

/// How a slider clicks into place at each score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Detent {
    /// A magnet in each slider, over one sealed in the back at each score.
    #[default]
    Magnets,
    /// A spring arm down each side of a slider, into scallops in its
    /// channel's walls.
    Arms,
}

/// How it clicks, and its colors.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    pub detent: Detent,
    pub body_color: String,
    pub number_color: String,
    /// Each player's rupees'.
    pub rupee_colors: [String; 2],
}

impl Default for Params {
    fn default() -> Self {
        Self {
            detent: Detent::default(),
            body_color: "darkgreen".into(),
            number_color: "yellow".into(),
            rupee_colors: ["magenta".into(), "cyan".into()],
        }
    }
}

/// A slot and its channel: its score 0 at (x, y), counting up toward +x.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Track {
    x: f64,
    y: f64,
    n: usize,
    /// What each place counts, for its labels; none for 0.
    step: usize,
    engage: f64,
    lift: f64,
}

impl Track {
    /// Place i's x.
    fn at(&self, i: usize) -> f64 {
        self.x + i as f64 * PITCH
    }

    fn span(&self) -> f64 {
        (self.n - 1) as f64 * PITCH
    }

    fn middle(&self) -> DVec2 {
        dvec2(self.x + self.span() / 2.0, self.y)
    }
}

/// The test's tracks: a detent strength each.
fn test_tracks() -> Vec<Track> {
    (0..TEST_N)
        .map(|k| Track {
            x: -((TEST_N - 1) as f64) * PITCH / 2.0,
            y: (k as f64 - 1.0) * TEST_DY,
            n: TEST_N,
            step: 0,
            engage: TEST_BUMPS[k],
            lift: TEST_LIFTS[k],
        })
        .collect()
}

fn test_pins() -> Vec<DVec2> {
    vec![dvec2(0.0, -TEST_DY / 2.0), dvec2(0.0, TEST_DY / 2.0)]
}

// Shapes

fn failed(doing: &'static str) -> impl Fn(String) -> Failed {
    move |why| Failed { doing, why }
}

fn rect(center: DVec2, size: DVec2) -> Profile {
    let half = size / 2.0;
    Profile::polygon(&[
        center + dvec2(-half.x, -half.y),
        center + dvec2(half.x, -half.y),
        center + dvec2(half.x, half.y),
        center + dvec2(-half.x, half.y),
    ])
}

/// All of these as one, whether or not they overlap.
fn all(shapes: impl IntoIterator<Item = Profile>) -> Result<Profile, Failed> {
    let mut one = Profile::default();
    for shape in shapes {
        one = one.union(&shape)?;
    }
    Ok(one)
}

/// All of these, none over another, as one.
fn apart(shapes: impl IntoIterator<Item = Profile>) -> Profile {
    Profile {
        regions: shapes.into_iter().flat_map(|s| s.regions).collect(),
    }
}

/// At a height, to draw from.
fn at(shape: &Profile, z: f64) -> crate::Placed {
    shape.clone().on(Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    })
}

/// Whether an edge lies at this height.
fn level(edge: &Edge, z: f64) -> bool {
    let at = |p: DVec3| (p.z - z).abs() < 1e-6;
    at(edge.middle) && edge.ends.into_iter().all(at)
}

/// Grown by d, or shrunk for a d below 0, its corners kept sharp: each part
/// on its own, and those that then meet made one.
fn grown(shape: &Profile, d: f64) -> Result<Profile, Failed> {
    let mut parts = Vec::new();
    for region in &shape.regions {
        let part = Profile {
            regions: vec![region.clone()],
        };
        parts.push(part.spread(d)?);
    }
    all(parts)
}

/// A rectangle about the origin, its corners cut off at 45°, k along each
/// side.
fn bevelled(x: f64, y: f64, k: f64) -> Profile {
    let (a, b) = (x / 2.0, y / 2.0);
    Profile::polygon(&[
        dvec2(a - k, -b),
        dvec2(a, -b + k),
        dvec2(a, b - k),
        dvec2(a - k, b),
        dvec2(-a + k, b),
        dvec2(-a, b - k),
        dvec2(-a, -b + k),
        dvec2(-a + k, -b),
    ])
}

fn stem_2d(g: f64) -> Result<Profile, Failed> {
    bevelled(STEM, STEM, STEM_CHAMFER).spread(g)
}

fn key_2d() -> Profile {
    bevelled(KEY_L, STEM, STEM_CHAMFER)
}

/// A groove w wide around the shapes, at each of `gaps` out from them. One
/// goes round them all, so it drops out where they're too close for it.
fn rings(shapes: &Profile, gaps: &[f64], w: f64) -> Result<Profile, Failed> {
    let mut one = Profile::default();
    for &gap in gaps {
        one = one.union(&grown(shapes, gap + w)?.difference(&grown(shapes, gap)?)?)?;
    }
    Ok(one)
}

// The detent arms and their scallops

/// The hump's outside, on the +y side of a plate edge at y = 0, for
/// engagement e, grown by g.
fn hump_2d(e: f64, g: f64) -> Result<Profile, Failed> {
    let circle = Profile::circle(dvec2(0.0, SIDE_C + e - HUMP_R), HUMP_R + g);
    circle.intersection(&rect(dvec2(0.0, HUMP_R / 2.0), dvec2(2.0 * HUMP_R, HUMP_R)))
}

/// An arm, on the +y side of a plate edge at y = 0: one line wide, out of
/// the edge into the hump, which is filleted into it either side.
fn arm_2d(e: f64) -> Result<Profile, Failed> {
    let outer = rect(dvec2(0.0, -2.5), dvec2(PLATE_L + 10.0, 5.0)).union(&hump_2d(e, 0.0)?)?;
    // Its concave corners rounded, which are where the hump leaves the
    // edge.
    let outer = outer.offset(HUMP_FILLET)?.offset(-HUMP_FILLET)?;
    let band = outer.difference(&outer.offset(-ARM_T)?)?;
    let zone = rect(
        dvec2(0.0, -ARM_T / 2.0),
        dvec2(PLATE_L - 2.0 * ARM_ROOT + 0.02, ARM_T + 2.0),
    );
    band.intersection(&zone)
}

/// Where an arm and the slit behind it go, on side ±1.
fn arm_zone(side: f64) -> Profile {
    rect(
        dvec2(0.0, side * (Y_CORE + HW + 2.0) / 2.0),
        dvec2(PLATE_L - 2.0 * ARM_ROOT, HW + 2.0 - Y_CORE),
    )
}

/// Something drawn on the +y side of a plate edge at y = 0, the same either
/// side of x = 0, moved to the plate's side ±1.
fn on_side(side: f64, shape: &Profile) -> Profile {
    let moved = shape.moved(dvec2(0.0, HW));
    if side > 0.0 {
        moved
    } else {
        moved.turned(180.0)
    }
}

// The rupee

/// An arrow across the track: a circle around the stem, wide enough to
/// cover the socket's glue wells under the bevel, drawn out to a point at
/// -y, which sits over the end of its label. Inset, the point stays round.
fn rupee_2d(inset: f64) -> Profile {
    // How far out the sharp point is, for its round end to land at
    // -RUPEE_L.
    let d = (RUPEE_L - RUPEE_R) / (1.0 - RUPEE_R / RUPEE_H);
    // The point's round end, for a sharp point drawn in by inset + RUPEE_R.
    let tip = d - (inset + RUPEE_R) * d / RUPEE_H;
    // Round both: the circle's arc, a line to the end's, and back. Each
    // line touches both, so leaves them square to the same way out.
    let (big, small, end) = (RUPEE_H - inset, RUPEE_R, dvec2(0.0, -tip));
    let lean = (big - small) / tip;
    let out = |side: f64| dvec2(side * (1.0 - lean * lean).sqrt(), -lean);
    let outline = Outline {
        start: big * out(1.0),
        segments: vec![
            Segment::Arc {
                to: big * out(-1.0),
                center: DVec2::ZERO,
                clockwise: false,
            },
            Segment::Line {
                to: end + small * out(-1.0),
            },
            Segment::Arc {
                to: end + small * out(1.0),
                center: end,
                clockwise: false,
            },
            Segment::Line { to: big * out(1.0) },
        ],
    };
    Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    }
}

/// What cuts the stem's socket, with crush ribs down the middle of each
/// wall, glue wells down its corners, and its mouth chamfered.
fn socket(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    let hole = stem_2d(SOCKET_C)?;
    let mut ribbed = hole.clone();
    let rib = rect(dvec2(HS - RIB_PRESS + 0.5, 0.0), dvec2(1.0, RIB_W));
    for quarter in 0..4 {
        ribbed = ribbed.difference(&rib.turned(f64::from(quarter) * 90.0))?;
    }
    let wells = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, y)| Profile::circle(dvec2(x * HS, y * HS), WELL_D / 2.0));
    let k = SOCKET_CHAMFER;
    let mut tools = vec![
        draw.up(&ribbed, -1.0, SOCKET_D + 1.0)?,
        // The mouth, and on out of it.
        draw.loft(&[at(&hole.spread(2.0 * k)?, -k), at(&hole, k)])?,
    ];
    for well in wells {
        tools.push(draw.up(&well, -1.0, SOCKET_D + WELL_EXTRA + 1.0)?);
    }
    Ok(tools)
}

/// Socket down, on z = 0: straight walls, then a bevel up to its top.
fn rupee(draw: &Draw) -> Result<Solid, Failed> {
    let body = draw.loft(&[
        at(&rupee_2d(0.0), 0.0),
        at(&rupee_2d(0.0), RUPEE_WALL),
        at(&rupee_2d(RUPEE_BEVEL), RUPEE_T),
    ])?;
    body.cut_all(&socket(draw)?)
}

/// The tracker, laid out: what the labels' font makes of it.
#[derive(Debug, Clone, PartialEq)]
struct Tracker {
    arms: bool,
    /// The labels' size, for digits `NUM_H` high.
    num_em: f64,
    /// Player 1's half, from the card's +y edge in: the sixes' row, then
    /// the ones', each its labels and then its track's band. Player 0's
    /// half is the same, `half` lower.
    half: f64,
    y_sixes: f64,
    y_ones: f64,
    colors: Params,
}

impl Tracker {
    fn new(params: &Params) -> Result<Self, Invalid> {
        let wrong = |why: String| Invalid {
            field: String::new(),
            why,
        };
        let digits = |s: &str, em: f64| text(s, em, FONT, FontStyle::Bold);
        let size = |shape: Profile| shape.bounds()[1] - shape.bounds()[0];
        let num_em = NUM_H / size(digits("0", 1.0).map_err(wrong)?).y;
        // Labels turn 90° to read from the card's long edge, so their rows
        // are as deep as the widest label, the sixes' last, is long.
        let widest = ((PLACES - 1) * 6).to_string();
        let num_len = size(digits(&widest, num_em).map_err(wrong)?).x;
        // The gaps at the edge, between the rows, and between the players
        // (shared) are all equal.
        let row_gap = (CARD_Y / 2.0 - 2.0 * (num_len + NUM_GAP + 2.0 * BAND)) / 2.5;
        let y_sixes = CARD_Y / 2.0 - row_gap - num_len - NUM_GAP - BAND;
        let of = Self {
            arms: params.detent == Detent::Arms,
            num_em,
            half: CARD_Y / 2.0 - row_gap / 2.0,
            y_sixes,
            y_ones: y_sixes - BAND - row_gap - num_len - NUM_GAP - BAND,
            colors: params.clone(),
        };
        if row_gap < 1.5 {
            return Err(wrong("rows too crowded".into()));
        }
        let last = of.pins()[5];
        if last.y - PIN_D / 2.0 - FIT_C - 1.0 <= y_sixes + CW + MOAT_IN + MOAT_W {
            return Err(wrong("pin crowds the sixes track".into()));
        }
        // The two players' middle channels, with a moat each and some glue
        // land.
        if row_gap - 2.0 * (CW - BAND) < 2.0 * (MOAT_IN + MOAT_W) + 0.4 {
            return Err(wrong("middle channels too close".into()));
        }
        Ok(of)
    }

    /// Each player's ones and sixes: a track of the card, centered on it.
    fn tracks(&self) -> [[Track; 2]; 2] {
        let track = |y: f64, step: usize| Track {
            x: -((PLACES - 1) as f64) * PITCH / 2.0,
            y,
            n: PLACES,
            step,
            engage: ENGAGE,
            lift: MAG_LIFT,
        };
        [self.half, 0.0].map(|down| [track(self.y_ones - down, 1), track(self.y_sixes - down, 6)])
    }

    fn card_tracks(&self) -> Vec<Track> {
        self.tracks().into_iter().flatten().collect()
    }

    /// Pins, in each half: under the label rows between the tracks, at the
    /// ends, and in the strip between the sixes and the edge.
    fn pins(&self) -> Vec<DVec2> {
        let mut pins = Vec::new();
        for down in [self.half, 0.0] {
            for side in [-1.0, 1.0] {
                pins.push(dvec2(
                    side * (CARD_X / 2.0 - 7.0),
                    (self.y_ones + self.y_sixes) / 2.0 - down,
                ));
            }
        }
        for down in [self.half, 0.0] {
            pins.push(dvec2(
                0.0,
                (CARD_Y / 2.0 - RIM_W + self.y_sixes + CW) / 2.0 - down,
            ));
        }
        pins
    }

    // The slider

    /// The slider plate's outline, less the arms' room.
    fn plate_2d(&self) -> Result<Profile, Failed> {
        let mut shape = bevelled(PLATE_L, PLATE_W, PLATE_CHAMFER);
        if self.arms {
            for side in [-1.0, 1.0] {
                shape = shape.difference(&arm_zone(side))?;
            }
        }
        Ok(shape)
    }

    /// Plate down, on z = 0, along x. `marks` dimples go in the plate's top
    /// beside the key, clear of the arms and the magnet, to tell test
    /// sliders apart.
    fn slider(&self, draw: &Draw, e: f64, lift: f64, marks: usize) -> Result<Solid, Failed> {
        let plate = self.plate_2d()?;
        let mut tools = Vec::new();
        let body = if self.arms {
            // The plate with its arms, and then all but the arms cut back
            // to their height.
            let mut low = plate;
            for side in [-1.0, 1.0] {
                low = low.union(&on_side(side, &arm_2d(e)?))?;
                tools.push(draw.up(&arm_zone(side), ARM_H, PLATE_T - ARM_H + 1.0)?);
            }
            draw.up(&low, 0.0, PLATE_T)?
        } else {
            // The magnet's pocket, and wells around its edge, as deep: glue
            // pushed out from under the magnet ends up there, not on the
            // plate's underside.
            let mut pocket = Profile::circle(DVec2::ZERO, MAG_HOLE / 2.0);
            for i in 0..MAG_WELLS {
                let turn = 45.0 + f64::from(i) * 360.0 / f64::from(MAG_WELLS);
                let well = Profile::circle(dvec2(MAG_HOLE / 2.0, 0.0), MAG_WELL_D / 2.0);
                pocket = pocket.union(&well.turned(turn))?;
            }
            tools.push(draw.up(&pocket, -1.0, 1.0 + MAG_T + lift)?);
            let k = PLATE_FOOT;
            draw.loft(&[
                at(&plate.spread(-k)?, 0.0),
                at(&plate, k),
                at(&plate, PLATE_T),
            ])?
        };
        let y_mark = if self.arms {
            (HS + Y_CORE) / 2.0
        } else {
            HW - 1.3
        };
        for j in 0..marks {
            let x = (j as f64 - (marks as f64 - 1.0) / 2.0) * 2.0;
            let dimple = Profile::circle(dvec2(x, y_mark), 0.5);
            tools.push(draw.up(&dimple, PLATE_T - 0.4, 1.0)?);
        }
        // The key, and the stem on up from it.
        let key_top = PLATE_T + Z_PLAY + FACE_T - KEY_SHORT;
        let key = draw.up(&key_2d(), PLATE_T, key_top - PLATE_T)?;
        let stem = draw.up(&stem_2d(0.0)?, key_top, PLATE_T + STEM_LEN - key_top)?;
        draw.fuse(&[body.cut_all(&tools)?, key, stem])
    }

    // The top

    /// A track's channel, and for arms, a scallop for the hump at every
    /// place, for it to seat in with `NOTCH_C` all round.
    fn channel_2d(&self, t: &Track) -> Result<Profile, Failed> {
        let mut shape = rect(t.middle(), dvec2(t.span() + PLATE_L + 2.0 * C, 2.0 * CW));
        if self.arms {
            for side in [-1.0, 1.0] {
                let scallop = on_side(side, &hump_2d(t.engage, NOTCH_C)?);
                for i in 0..t.n {
                    shape = shape.union(&scallop.moved(dvec2(t.at(i), t.y)))?;
                }
            }
        }
        Ok(shape)
    }

    /// Each place's score, on the +y side of its track: its end there,
    /// centered on it, reading from -x toward -y.
    fn labels_2d(&self) -> Result<Profile, Failed> {
        let mut labels = Vec::new();
        for t in self.card_tracks() {
            for i in 0..t.n {
                let score = (i * t.step).to_string();
                let set =
                    text(&score, self.num_em, FONT, FontStyle::Bold).map_err(failed("text"))?;
                let [lo, hi] = set.bounds();
                let label = set.moved(dvec2(-hi.x, -(lo.y + hi.y) / 2.0)).turned(-90.0);
                labels.push(label.moved(dvec2(t.at(i), t.y + BAND + NUM_GAP)));
            }
        }
        Ok(apart(labels))
    }

    /// Inlaid in the face, flush.
    fn numbers(&self, draw: &Draw) -> Result<Solid, Failed> {
        draw.up(&self.labels_2d()?, TOP_H - NUM_DEPTH, NUM_DEPTH)
    }

    /// The top, x by y, its corners r: its face rounded over, and lightly
    /// its rim; with the recess for its back, the holes for its pins, and
    /// the tracks' channels and slots.
    fn top_body(
        &self,
        draw: &Draw,
        size: DVec2,
        r: f64,
        tracks: &[Track],
        pins: &[DVec2],
    ) -> Result<Solid, Failed> {
        let body = draw
            .up(
                &Profile::rounded_rectangle(DVec2::ZERO, size, r),
                0.0,
                TOP_H,
            )?
            .fillet(FACE_ROUND, |edge| level(edge, TOP_H))?
            .fillet(RIM_ROUND, |edge| level(edge, 0.0))?;
        let recess =
            Profile::rounded_rectangle(DVec2::ZERO, size - DVec2::splat(2.0 * RIM_W), r - RIM_W);
        // What's cut above the recess begins in it.
        let low = BACK_T - 0.5;
        let mut cuts = vec![draw.up(&recess, -1.0, BACK_T + 1.0)?];
        for &pin in pins {
            let hole = Profile::circle(pin, PIN_D / 2.0 + FIT_C);
            cuts.push(draw.up(&hole, low, BACK_T + PIN_H + 0.3 - low)?);
        }
        for t in tracks {
            cuts.push(draw.up(&self.channel_2d(t)?, low, Z_FACE - low)?);
            // The slot the stem and its key run in.
            let slot = bevelled(t.span() + KEY_L, STEM, STEM_CHAMFER)
                .spread(KEY_C)?
                .moved(t.middle());
            cuts.push(draw.up(&slot, Z_FACE - 1.0, FACE_T + 2.0)?);
            // The slot's edge softened in the face, which prints on the
            // bed: and on out of it.
            let k = SLOT_CHAMFER;
            cuts.push(draw.loft(&[at(&slot, TOP_H - k), at(&slot.spread(2.0 * k)?, TOP_H + k)])?);
        }
        body.cut_all(&cuts)
    }

    fn top(&self, draw: &Draw) -> Result<Solid, Failed> {
        let size = dvec2(CARD_X, CARD_Y);
        self.top_body(draw, size, CARD_R, &self.card_tracks(), &self.pins())?
            .cut(&self.numbers(draw)?)
    }

    // The back

    /// The back, for a top x by y with corners r: it drops into the top's
    /// recess, with its pins up into the top, its magnets' pockets sealed
    /// in it, and glue moats round the channels, short of its edge and its
    /// pins.
    fn back_plate(
        &self,
        draw: &Draw,
        size: DVec2,
        r: f64,
        tracks: &[Track],
        pins: &[DVec2],
    ) -> Result<Solid, Failed> {
        let inset = RIM_W + FIT_C;
        let within = |by: f64| {
            Profile::rounded_rectangle(DVec2::ZERO, size - DVec2::splat(2.0 * by), r - RIM_W)
        };
        let outline = within(inset);
        let k = BACK_FOOT;
        let mut body = draw.loft(&[
            at(&outline.spread(-k)?, 0.0),
            at(&outline, k),
            at(&outline, BACK_T),
        ])?;
        let mut channels = Vec::new();
        for t in tracks {
            channels.push(self.channel_2d(t)?);
        }
        let mut moats = rings(
            &apart(channels),
            &[MOAT_IN, MOAT_IN + MOAT_W + MOAT_GAP],
            MOAT_W,
        )?
        .intersection(&within(inset + MOAT_EDGE))?;
        for &pin in pins {
            moats = moats.difference(&Profile::circle(pin, PIN_D / 2.0 + MOAT_IN))?;
        }
        // A groove at a time, as brepkit won't cut with them all as one:
        // and one that goes right round, half at a time, as it won't cut a
        // ring that comes near a round corner of what it's cut from.
        let mut grooves = Vec::new();
        for region in moats.regions {
            let whole = region.holes.is_empty();
            let groove = Profile {
                regions: vec![region],
            };
            if whole {
                grooves.push(draw.up(&groove, BACK_T - MOAT_D, MOAT_D + 1.0)?);
                continue;
            }
            let [lo, hi] = groove.bounds();
            let middle = (lo.x + hi.x) / 2.0;
            for side in [-1.0, 1.0] {
                let far = dvec2(middle + side * (hi.x - lo.x), hi.y + 1.0);
                let half = Profile::polygon_wound(&[
                    dvec2(middle - side * 0.5, lo.y - 1.0),
                    dvec2(far.x, lo.y - 1.0),
                    far,
                    dvec2(middle - side * 0.5, far.y),
                ])
                .0;
                for part in groove.intersection(&half)?.regions {
                    let part = Profile {
                        regions: vec![part],
                    };
                    grooves.push(draw.up(&part, BACK_T - MOAT_D, MOAT_D + 1.0)?);
                }
            }
        }
        body = body.cut_all(&grooves)?;
        if !self.arms {
            let pockets = tracks.iter().flat_map(|t| {
                (0..t.n).map(|i| Profile::circle(dvec2(t.at(i), t.y), MAG_HOLE / 2.0))
            });
            let low = PAUSE - MAG_T - MAG_SLACK;
            body = body.cut(&draw.up(&apart(pockets), low, MAG_T + MAG_SLACK)?)?;
        }
        // Each pin, its end chamfered, from within the back.
        let mut whole = vec![body];
        for &pin in pins {
            let round = |r: f64, z: f64| at(&Profile::circle(pin, r), z);
            let (r, top) = (PIN_D / 2.0, BACK_T + PIN_H);
            whole.push(draw.loft(&[
                round(r, BACK_T - 0.5),
                round(r, top - PIN_CHAMFER),
                round(r - PIN_CHAMFER, top),
            ])?);
        }
        draw.fuse(&whole)
    }

    fn back(&self, draw: &Draw) -> Result<Solid, Failed> {
        let size = dvec2(CARD_X, CARD_Y);
        self.back_plate(draw, size, CARD_R, &self.card_tracks(), &self.pins())
    }

    // Settings

    /// The back's magnet pockets and their roof are laid out for 0.1 mm
    /// layers over a 0.2 mm first one (see `MAG_ROOF`). The slack over a
    /// magnet has to be a layer, for the pause, and the roof under half a
    /// millimeter, for the click: thicker layers would round both too
    /// coarsely.
    fn fine(&self) -> Option<f64> {
        (!self.arms).then_some(0.1)
    }

    fn pauses(&self) -> Vec<f64> {
        if self.arms { Vec::new() } else { vec![PAUSE] }
    }

    /// Each arm one line, `ARM_T` wide: classic walls leave out a wall too
    /// thin for a loop, and the arm can't be thicker and still flex. And
    /// the slicer takes in the plate's first layer, which elephant's foot
    /// would otherwise spread into the slits, too narrow for a chamfer.
    fn arm_settings(&self) -> OrcaSettings {
        if !self.arms {
            return OrcaSettings::default();
        }
        OrcaSettings::builder()
            .wall_generator(WallGenerator::Arachne)
            .outer_wall_line_width(ARM_T)
            .elefant_foot_compensation(0.15)
            .build()
    }

    // Put together

    fn top_print(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let piece = |solid: Solid, name: &str, color: &str| {
            Piece::builder()
                .solid(solid)
                .name(name)
                .color(color)
                .place(face_down())
                .parent("top")
        };
        Ok(vec![
            piece(self.top(draw)?, "top plate", &self.colors.body_color).build(),
            piece(self.numbers(draw)?, "numbers", &self.colors.number_color)
                .several(true)
                .build(),
        ])
    }

    fn back_print(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        Ok(vec![
            Piece::builder()
                .solid(self.back(draw)?)
                .name("back")
                .color(&self.colors.body_color)
                .build(),
        ])
    }

    fn sliders_print(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let slider = self.slider(draw, ENGAGE, MAG_LIFT, 0)?;
        Ok(self
            .card_tracks()
            .iter()
            .enumerate()
            .map(|(k, t)| {
                Piece::builder()
                    .solid(slider.clone())
                    .name(format!("slider {k}"))
                    .color(&self.colors.body_color)
                    .at(on_track(t, 0, BACK_T))
                    .place(grid(k, PLATE_L + 5.0, PLATE_W + 5.0))
                    .build()
            })
            .collect())
    }

    /// A player's two in a row, a row each.
    fn rupees_print(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let rupee = rupee(draw)?;
        let mut pieces = Vec::new();
        for (p, (player, color)) in self
            .tracks()
            .iter()
            .zip(&self.colors.rupee_colors)
            .enumerate()
        {
            for (k, t) in player.iter().enumerate() {
                let row = Placement::moved(p as f64 * (RUPEE_L + RUPEE_H + 4.0) * DVec3::Y);
                pieces.push(
                    Piece::builder()
                        .solid(rupee.clone())
                        .name(format!("rupee {p} {k}"))
                        .color(color)
                        .at(on_track(t, 0, TOP_H + RUPEE_LIFT))
                        .place(row * grid(k, 2.0 * RUPEE_H + 4.0, 0.0))
                        .build(),
                );
            }
        }
        Ok(pieces)
    }

    /// Three short tracks: the top face down, with 1 to 3 dots by each, and
    /// its back, sliders, and a rupee each.
    fn test(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let (tracks, pins) = (test_tracks(), test_pins());
        let size = dvec2(TEST_X, TEST_Y);
        let mut dots = Vec::new();
        let mut sliders = Vec::new();
        let mut rupees = Vec::new();
        let rupee = rupee(draw)?;
        for (k, t) in tracks.iter().enumerate() {
            for j in 0..=k {
                let dot =
                    Profile::circle(dvec2(-TEST_X / 2.0 + 2.5, t.y - 2.0 + 2.0 * j as f64), 0.5);
                dots.push(draw.up(&dot, TOP_H - 0.4, 1.0)?);
            }
            let beside = |x: f64, y: f64| Placement::moved(dvec3(-TEST_X / 2.0 - x, y, 0.0));
            sliders.push(
                self.slider(draw, t.engage, t.lift, k + 1)?
                    .placed(&beside(12.0, t.y))?,
            );
            rupees.push(rupee.placed(&beside(26.0, t.y * 0.7))?);
        }
        let top = self
            .top_body(draw, size, 2.0, &tracks, &pins)?
            .cut_all(&dots)?;
        let back = self.back_plate(draw, size, 2.0, &tracks, &pins)?;
        let piece = |solid: Solid, name: &str, color: &str| {
            Piece::builder().solid(solid).name(name).color(color)
        };
        let body = &self.colors.body_color;
        Ok(vec![
            piece(top, "top plate", body)
                .place(face_down())
                .settings(top_settings())
                .build(),
            piece(back, "back", body)
                .place(Placement::moved((TEST_X + 4.0) * DVec3::X))
                .settings(back_settings())
                .build(),
            piece(draw.fuse(&sliders)?, "sliders", body)
                .several(true)
                .build(),
            piece(draw.fuse(&rupees)?, "rupees", &self.colors.rupee_colors[0])
                .several(true)
                .settings(rupee_settings())
                .build(),
        ])
    }
}

/// Lines along the tracks, so along x: on the top's face, which prints on
/// the bed, and on the back's channel floor, its top. Angles follow the
/// model, so that turning it on the plate turns the lines too.
fn top_settings() -> OrcaSettings {
    OrcaSettings::builder()
        .bottom_surface_pattern(SurfacePattern::Monotonic)
        .bottom_layer_direction(0.0)
        .align_infill_direction_to_model(true)
        .build()
}

fn back_settings() -> OrcaSettings {
    OrcaSettings::builder()
        .bottom_surface_pattern(SurfacePattern::Concentric)
        .top_surface_pattern(SurfacePattern::Monotonic)
        .top_layer_direction(0.0)
        .align_infill_direction_to_model(true)
        .build()
}

fn rupee_settings() -> OrcaSettings {
    OrcaSettings::builder()
        .top_surface_pattern(SurfacePattern::Concentric)
        .build()
}

/// At place i of a track, z high, turned for its labels: a rupee's point
/// toward them.
fn on_track(t: &Track, i: usize, z: f64) -> Placement {
    Placement::moved(dvec3(t.at(i), t.y, z)) * Placement::turned(DVec3::Z, 180.0)
}

/// Turned over, not mirrored, which would print the numbers backwards.
fn face_down() -> Placement {
    Placement::moved(TOP_H * DVec3::Z) * Placement::turned(DVec3::X, 180.0)
}

/// Where the kth of several goes, two to a row, dx and dy apart.
fn grid(k: usize, dx: f64, dy: f64) -> Placement {
    Placement::moved(dvec3((k % 2) as f64 * dx, (k / 2) as f64 * dy, 0.0))
}

pub struct Project;

impl Typed for Project {
    type Params = Params;

    fn name(&self) -> &'static str {
        "fox-in-the-forest-score"
    }

    fn description(&self) -> &'static str {
        "A card-sized score tracker for The Fox in the Forest, with sliders that click"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let of = Rc::new(Tracker::new(params)?);
        let object =
            |name: &str,
             description: &str,
             settings: OrcaSettings,
             draw: fn(&Tracker, &Draw) -> Result<Vec<Piece>, Failed>| {
                let of = of.clone();
                Object {
                    name: name.into(),
                    description: description.into(),
                    draw: Box::new(move |with| draw(&of, with)),
                    count: 1,
                    settings,
                    tuning: Vec::new(),
                    skip_audit: Vec::new(),
                }
            };
        let with = |settings: OrcaSettings, also: &OrcaSettings| OrcaSettings {
            layer_height: of.fine(),
            pauses: of.pauses(),
            wall_generator: also.wall_generator,
            outer_wall_line_width: also.outer_wall_line_width,
            elefant_foot_compensation: also.elefant_foot_compensation,
            ..settings
        };
        let plain = OrcaSettings::default();
        let pausing = if of.arms {
            "Its pins up"
        } else {
            "Pausing for its magnets"
        };
        let names = ["back", "sliders", "top", "rupees"];
        Ok(Design {
            objects: vec![
                object("top", "Face down", top_settings(), Tracker::top_print),
                object(
                    "back",
                    pausing,
                    with(back_settings(), &plain),
                    Tracker::back_print,
                ),
                object(
                    "sliders",
                    "All four, plate down",
                    of.arm_settings(),
                    Tracker::sliders_print,
                ),
                object(
                    "rupees",
                    "All four, socket down",
                    rupee_settings(),
                    Tracker::rupees_print,
                ),
                object(
                    "test",
                    "Three short tracks, a detent strength each",
                    with(plain.clone(), &of.arm_settings()),
                    Tracker::test,
                ),
            ],
            views: vec![View {
                name: "assembly".into(),
                description: "Put together".into(),
                uses: names.map(String::from).to_vec(),
                arrange: Box::new(move |_, objects| {
                    Ok(names
                        .iter()
                        .flat_map(|&name| objects[name].iter().cloned())
                        .collect())
                }),
            }],
            // Together: the plate pauses for the back's magnets.
            plates: vec![
                ["top", "back", "sliders", "rupees"]
                    .map(String::from)
                    .to_vec(),
            ],
            // The first layer's height is the whole print's, in Orca, so
            // it's set for the project.
            settings: OrcaSettings {
                initial_layer_print_height: (!of.arms).then_some(0.2),
                ..OrcaSettings::default()
            },
            ..Design::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker(detent: Detent) -> Tracker {
        Tracker::new(&Params {
            detent,
            ..Params::default()
        })
        .unwrap()
    }

    /// build123d's, of the same shapes.
    #[test]
    fn its_shapes_are_build123ds() {
        let area = |shape: Profile| shape.area().unwrap();
        let of = tracker(Detent::Magnets);
        // As near as build123d's own measure of a digit is.
        assert!(
            (of.num_em - 5.657691397854609).abs() < 1e-4,
            "{}",
            of.num_em
        );
        assert!((of.y_sixes - 29.271996441145788).abs() < 1e-4);
        assert!((of.y_ones - 7.043992882291583).abs() < 1e-4);
        assert!((of.pins()[0] - dvec2(-26.0, -26.298012455989724)).length() < 1e-4);
        assert!((of.pins()[5] - dvec2(0.0, 39.885998220572894)).length() < 1e-4);
        assert!((area(of.plate_2d().unwrap()) - 152.72).abs() < 1e-6);
        // The sum of build123d's labels, each on its own: all as one
        // sketch, they come to 0.2 mm² less.
        assert!((area(of.labels_2d().unwrap()) - 225.98453).abs() < 0.03);
        assert!((area(rupee_2d(0.0)) - 74.4499).abs() < 1e-4);
        assert!((area(rupee_2d(RUPEE_BEVEL)) - 32.77621).abs() < 1e-4);
        let track = of.card_tracks()[0];
        assert!((area(of.channel_2d(&track).unwrap()) - 679.44).abs() < 1e-6);
        let arms = tracker(Detent::Arms);
        assert!((area(arms.plate_2d().unwrap()) - 127.52).abs() < 1e-6);
        assert!((area(arms.channel_2d(&track).unwrap()) - 693.29558).abs() < 1e-4);
        assert!((area(arm_2d(ENGAGE).unwrap()) - 5.49738).abs() < 1e-4);
        assert!((area(hump_2d(ENGAGE, 0.0).unwrap()) - 1.29491).abs() < 1e-4);
    }
}
