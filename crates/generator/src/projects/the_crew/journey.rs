//! The Crew: Journey to the Ends of the Earth.
//!
//! Beside the main cards, along the box, the two wooden markers stand, the man
//! and the clock, face to face, their tops at the insert's, in one slot in the
//! floor of a well, its floor a step for each: the well is a finger pocket at
//! each side of them, to pinch both together by their faces. The rectangular
//! tokens are in a stack at the end, across from the communication tokens. The
//! small cardboard markers are in a dish at the far end, between the labels,
//! where the gap between the task cards stops short for it: its floor scooped
//! up both its ends.
//!
//! The logbook lies over the insert with the manuals, its spiral binding along
//! the box's end, hanging below them. The main cards are too tall a stack to
//! lie under it: they're in from the end, against the task cards, the wooden
//! markers with them, and the middle is at the end instead. All that's round
//! the middle is lower, as far as the main cards' wall, for the spiral to hang
//! in, and both stacks of tokens there, which lie partly under it, are flush
//! with that. A finger gets under the manuals where it's lower.

use glam::{dvec2, dvec3};

use super::insert::{
    BUMP, FLOOR_T, GAP_X, H, LABEL_STRIP, Lay, MAIN_WELL, SIDE_X, SIZE, Stack, TOKEN_T, WALL,
};
use super::{Params, design};
use crate::designs::tray::{rect, well, well_across};
use crate::{Design, Draw, Failed, Invalid, Piece, Printer, Profile, Project, Solid};

/// The rectangular tokens, in their stack: across, along, thick, and how
/// many.
const TILE: [f64; 2] = [18.3, 29.9];
const TILE_T: f64 = TOKEN_T;
const TILE_N: u32 = 5;

/// The wooden markers, standing: across, tall. Both as thick.
const WOODEN: [(&str, [f64; 2], &str); 2] = [
    ("man", [10.0, 25.1], "darkorange"),
    ("clock", [14.6, 14.6], "khaki"),
];
const WOODEN_T: f64 = 8.0;
/// Room round one in its slot, across, round the two of them through it,
/// and over them.
const WOODEN_CLEAR: [f64; 2] = [1.0, 0.6];
const WOODEN_OVER: f64 = 0.3;
/// Their well: across, along, beside the main cards for their whole
/// length, and how deep: as much of a marker as is pinched.
const WOODEN_WELL: [f64; 2] = [SIDE_X[1] - SIDE_X[0], MAIN_WELL[1]];
const WOODEN_GRIP: f64 = 8.0;
/// Their slot, along the box, a half of it each, and the finger pocket at
/// each side of it: what it leaves.
const WOODEN_SLOT: f64 = 2.0 * WOODEN_T + WOODEN_CLEAR[1];
const WOODEN_POCKET: f64 = (WOODEN_WELL[1] - WOODEN_SLOT) / 2.0;
/// The clock's half starts this far into the man's, at each side of him:
/// the kernel can't cut one from the wall the other ends on.
const WOODEN_LAP: f64 = 1.0;

/// The small cardboard markers, round, loose in their dish: across, thick,
/// and how many. As thick as the other cardboard, unmeasured.
const SMALL_D: f64 = 10.0;
const SMALL_T: f64 = TOKEN_T;
const SMALL_N: u32 = 3;
/// Their dish: along the box, from the insert's end wall, and as wide as
/// the gap between the task cards, which stops a wall short of it. How deep
/// it is, and its scoops, up both its ends, well short of the top: the
/// kernel can't cut one that only touches it, nor round the corners over
/// one that all but does.
const SMALL_DISH: f64 = 20.0;
const SMALL_DEEP: f64 = 8.0;
const SMALL_SCOOP: f64 = 6.0;
const SMALL_Y: [f64; 2] = [SIZE[1] - WALL - SMALL_DISH, SIZE[1] - WALL];
const SMALL_FAR: f64 = SIZE[1] - LABEL_STRIP - (SMALL_Y[0] - WALL);

/// The logbook's spiral binding, across.
const SPIRAL: f64 = 14.0;
/// How far the end is lowered for it, from the top: most of the spiral
/// hangs below the logbook.
const DIP: f64 = 12.0;

/// The main cards in from the end, on a raised floor, the end lowered for
/// the spiral, and the rectangular tokens there.
const JOURNEY: Lay = Lay {
    inward: true,
    bump: BUMP,
    low: DIP,
    near: Some(Stack {
        size: TILE,
        thick: TILE_T,
        count: TILE_N,
    }),
    far: SMALL_FAR,
};
const MAIN_Y: f64 = JOURNEY.main_at()[1];

/// A wooden marker's own width of their slot, across: from, to.
fn wooden_x(i: usize) -> [f64; 2] {
    let across = WOODEN[i].1[0] + WOODEN_CLEAR[0];
    let x = (SIDE_X[0] + SIDE_X[1] - across) / 2.0;
    [x, x + across]
}

/// A wooden marker's half of their slot: where it starts, along the box,
/// and its floor.
fn wooden_half(i: usize) -> (f64, f64) {
    let y = MAIN_Y + WOODEN_POCKET + i as f64 * WOODEN_SLOT / 2.0;
    (y, H - WOODEN_OVER - WOODEN[i].1[1])
}

/// The wooden markers' well and slots, and the small markers' dish.
fn journey_cuts(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    let [wx, wy] = WOODEN_WELL;
    let floor = H - WOODEN_GRIP;
    let at = dvec2(SIDE_X[0], MAIN_Y);
    let mut cuts = vec![well(draw, at, wx, wy, floor, H, 0.0, 0.0)?];
    // The slot's halves, each as wide as its own marker, from its own
    // floor up into the well.
    let ((y, low), (step, high)) = (wooden_half(0), wooden_half(1));
    let ([m0, m1], [c0, c1]) = (wooden_x(0), wooden_x(1));
    let top = floor + 1.0;
    cuts.push(draw.up(&rect(m0, y, m1, step), low, top - low)?);
    let clock = rect(c0, step - WOODEN_LAP, c1, y + WOODEN_SLOT);
    cuts.push(draw.up(&clock, high, top - high)?);
    let [y0, y1] = SMALL_Y;
    cuts.push(well_across(
        draw,
        dvec2(GAP_X[0], y0),
        y1 - y0,
        GAP_X[1] - GAP_X[0],
        H - SMALL_DEEP,
        H,
        SMALL_SCOOP,
        SMALL_SCOOP,
    )?);
    Ok(cuts)
}

/// The wooden markers in their slots, and the small markers in their dish,
/// in a stack.
fn markers(draw: &Draw) -> Result<Vec<Piece>, Failed> {
    let mut out = Vec::new();
    for (i, (name, [across, tall], color)) in WOODEN.into_iter().enumerate() {
        let (y, z) = wooden_half(i);
        // Face to face, in the middle of the slot.
        let y = y + (1.0 - i as f64) * WOODEN_CLEAR[1] / 2.0;
        let [x0, x1] = wooden_x(i);
        let lo = dvec3((x0 + x1 - across) / 2.0, y, z);
        let marker = draw.block(lo, lo + dvec3(across, WOODEN_T, tall))?;
        out.push(
            Piece::builder()
                .solid(marker)
                .name(name)
                .color(color)
                .parent("contents")
                .build(),
        );
    }
    let at = dvec2((GAP_X[0] + GAP_X[1]) / 2.0, (SMALL_Y[0] + SMALL_Y[1]) / 2.0);
    let round = Profile::circle(at, SMALL_D / 2.0);
    for i in 0..SMALL_N {
        let z = H - SMALL_DEEP + f64::from(i) * SMALL_T;
        out.push(
            Piece::builder()
                .solid(draw.up(&round, z, SMALL_T)?)
                .name(format!("small marker {}", i + 1))
                .color("steelblue")
                .parent("contents/small")
                .build(),
        );
    }
    Ok(out)
}

/// The rectangular tokens, in their stack, and the markers.
fn loose(draw: &Draw) -> Result<Vec<Piece>, Failed> {
    let [x, y, floor] = JOURNEY.near_at().unwrap_or_default();
    let mut out: Vec<Piece> = (0..TILE_N)
        .map(|i| {
            let z = floor + f64::from(i) * TILE_T;
            let token = draw.block(dvec3(x, y, z), dvec3(x + TILE[0], y + TILE[1], z + TILE_T))?;
            Ok(Piece::builder()
                .solid(token)
                .name(format!("rectangular token {}", i + 1))
                .color("steelblue")
                .parent("contents/rectangular")
                .build())
        })
        .collect::<Result<_, Failed>>()?;
    out.extend(markers(draw)?);
    Ok(out)
}

/// The Crew: Journey to the Ends of the Earth, with the communication
/// tokens as its round ones.
pub struct Journey;

impl Project for Journey {
    type Params = Params;

    fn name(&self) -> &'static str {
        "the-crew-journey"
    }

    fn description(&self) -> &'static str {
        "A one-piece insert for The Crew: Journey to the Ends of the Earth's box, under the \
         manuals"
    }

    fn design(&self, _: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let needs = [
            (
                SMALL_Y[1] - SMALL_Y[0] >= SMALL_D + 1.0,
                "no room for the small markers' dish",
            ),
            (
                WOODEN_POCKET >= 12.0 && WOODEN[0].1[0] < WOODEN[1].1[0],
                "no room for a finger beside the wooden markers",
            ),
            (
                WOODEN[1].1[1] - WOODEN_GRIP >= 6.0 && H - WOODEN[0].1[1] >= FLOOR_T + 1.0,
                "a wooden marker's slot is too shallow, or too deep",
            ),
            (
                SPIRAL + 1.0 <= MAIN_Y - WALL,
                "the main cards are under the spiral",
            ),
        ];
        if let Some((_, why)) = needs.iter().find(|(holds, _)| !holds) {
            return Err(Invalid {
                field: String::new(),
                why: why.to_string(),
            });
        }
        design(journey_cuts, JOURNEY, "communication", loose)
    }
}
