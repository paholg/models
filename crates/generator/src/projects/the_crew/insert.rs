//! The Crew's inserts: what Mission Deep Sea's and Journey to the Ends of the
//! Earth's share, which is all but a corner. Each is one piece for the whole
//! box, under the manuals.
//!
//! x is across the box, y along it, z up, from the insert's own corner.
//!
//! Along the box:
//! 1. The main cards, sleeved, in one stack lying across the box in a corner
//!    at its end (y = 0), on a floor raised by `BUMP`, or a game's own.
//!    Beside them, from `SIDE_X[0]` to `SIDE_X[1]`, is each game's own:
//!    `insert` takes its cuts.
//! 2. The middle, open from the top down to the box's own bottom: the main
//!    cards are scooped out from here, their wall toward it open for most of
//!    its width, and their floor cut back under them. At its far side the
//!    round tokens, a game's sonar or communication tokens, lie in a stack,
//!    flush with the top, in a round well whose side toward the middle is
//!    gone: to lift out as many as are wanted. The well goes well over half
//!    way round them, solid from there to the cards' walls, so they don't
//!    slide out. The rail at the other side dips, to get a finger under the
//!    manuals.
//! 3. The task cards in two stacks along the box, one at each side. Between
//!    them the box is open to its bottom again, on from the middle, and each
//!    stack's wall open onto that, its floor cut back.
//! 4. At the far end, the task cards' labels, each by its stack: TODO and
//!    DONE, read from the middle.
//!
//! Every stack of cards' well is the insert's full height.
//!
//! Or, a game's `Lay` being `inward`, the first two change places: the
//! middle is at the box's end, and the main cards in from it, against the
//! task cards, opening back toward the end. The task cards' stacks then open
//! on a gap of their own.
//!
//! The insert prints as it lies, in one color, with the labels inlaid in its
//! top in two more.
//!
//! This is what build123d first drew.

use glam::{DVec2, DVec3, dvec2, dvec3};

use crate::designs::tray::{
    CHAMFER_CORNER, FILLET_R, PINCH_TOP_R, ROUND_TOP, Slot, TOWARD_MINUS_X, TOWARD_MINUS_Y,
    TOWARD_PLUS_X, eased, notch, octagon, pinch, rect, well,
};
use crate::{
    Draw, Edge, Failed, FontStyle, Outline, Piece, Plane, Profile, Region, Segment, Solid, text,
};

// Box

/// Inside, measured.
const BOX: [f64; 3] = [122.0, 172.0, 38.0];
/// The insert, across and along: a millimeter less each side was loose.
pub const SIZE: [f64; 2] = [121.5, 172.0];
/// Left over the insert, for the manuals.
pub const MANUALS: f64 = 4.0;
pub const H: f64 = BOX[2] - MANUALS;

pub const WALL: f64 = 1.2;
pub const FLOOR_T: f64 = 1.2;
/// The chamfer round the foot of everything.
const FOOT_C: f64 = 0.4;
/// Room round a stack in its well.
const STACK_CLEAR: f64 = 1.5;

// Contents

/// The main cards, in their sleeves: width, length.
const SLEEVE: [f64; 2] = [59.0, 93.0];
/// A task card, unsleeved: width, length.
const TASK: [f64; 2] = [44.0, 68.0];
/// The round tokens: across, thick, and how many.
const TOKEN_D: f64 = 28.1;
pub const TOKEN_T: f64 = 2.06;
const TOKEN_N: u32 = 5;
/// The round tokens' stack comes this far short of the top of what's round
/// it.
const UNDER: f64 = 0.5;
/// Room round the round tokens, across: little, as their well's side is
/// open.
const TOKEN_CLEAR: f64 = 0.7;

// The middle, and the decks' openings

/// What's left at the side of the middle, to hold the ends together.
const RAIL: f64 = 2.0;
/// A dip in the top of it, to get a finger under the manuals that lie over
/// the insert: across, down from the top, and the round-over of its sides.
const LIFT: [f64; 2] = [20.0, 12.0];
const LIFT_R: f64 = 4.0;
/// How much of a deck's wall stays at each side of its opening, below the
/// opening's round-over.
const MAIN_POST: f64 = 12.0;
const TASK_POST: f64 = 12.0;
/// The main cards' floor is this much higher than the others', to get a
/// finger under them more easily.
pub const BUMP: f64 = 2.0;
/// The decks' floors stop this far inside the cards' edge at their openings.
const UNDER_CARDS: f64 = 6.0;
const CUT_BACK: f64 = STACK_CLEAR / 2.0 + UNDER_CARDS;
/// The task cards' labels' strip, at the far end.
pub const LABEL_STRIP: f64 = 8.0;
/// The round tokens' well is solid to the cards' walls at each side for this
/// far past the tokens' middle, to keep them from sliding out: they only
/// lift out.
const TOKEN_WRAP: f64 = 10.0;
/// Where the well's wall ends at its opening, it's rounded by this.
const TOKEN_LIP_R: f64 = 1.0;

/// The main cards' well, across the box, in the corner at the origin.
pub const MAIN_WELL: [f64; 2] = [SLEEVE[1] + STACK_CLEAR, SLEEVE[0] + STACK_CLEAR];
const MAIN_AT_X: f64 = WALL;
/// Its opening, in its wall toward the middle: its middle, and across.
const MAIN_X: f64 = MAIN_AT_X + MAIN_WELL[0] / 2.0;
const MAIN_OPEN: f64 = MAIN_WELL[0] - 2.0 * MAIN_POST;

/// Beside the main cards, a game's own: what's left of the box's width,
/// between walls.
pub const SIDE_X: [f64; 2] = [MAIN_AT_X + MAIN_WELL[0] + WALL, SIZE[0] - WALL];

/// The task cards' wells, along the box, at each side, the labels beyond
/// them.
const TASK_WELL: [f64; 2] = [TASK[0] + STACK_CLEAR, TASK[1] + STACK_CLEAR];
const TASK_Y: f64 = SIZE[1] - LABEL_STRIP - TASK_WELL[1];
const TASK_XS: [f64; 2] = [WALL, SIZE[0] - WALL - TASK_WELL[0]];
const TASK_OPEN: f64 = TASK_WELL[1] - 2.0 * TASK_POST;
/// Between them, open: from, to.
pub const GAP_X: [f64; 2] = [TASK_XS[0] + TASK_WELL[0] + WALL, TASK_XS[1] - WALL];

/// The middle, along the box: what the main cards, the task cards and the
/// walls round them leave of it.
const MIDDLE: f64 = TASK_Y - MAIN_WELL[1] - 3.0 * WALL;

/// The round tokens' well, in the middle, at its far side. If it's wider
/// than the middle, it takes that from the walls.
const TOKEN_R: f64 = (TOKEN_D + TOKEN_CLEAR) / 2.0;
const TOKEN_X: f64 = SIZE[0] - WALL - TOKEN_R;
const TOKEN_BITE: f64 = TOKEN_R - MIDDLE / 2.0;
/// Half way round the ends of the tokens' well's wall, where they're nearest
/// each other: how far short of the tokens' middle they are.
const TOKEN_LIP: f64 = TOKEN_WRAP - TOKEN_LIP_R;
/// The tokens' floor runs as far as those ends do, to a flat face below it.
pub const TOKEN_FACE: f64 = TOKEN_X - TOKEN_WRAP;

/// What a game lays out its own way.
#[derive(Debug, Clone, Copy)]
pub struct Lay {
    /// The main cards are in from the box's end, against the task cards,
    /// and the middle at the end: for what lies over the insert there and
    /// hangs below the manuals.
    pub inward: bool,
    /// The main cards' floor is this much higher than the others'.
    pub bump: f64,
    /// All that's round the middle is this much lower than the rest, as far
    /// as the cards' walls, and the round tokens with it. Then the rail has
    /// no dip of its own: a finger gets under the manuals there as it is.
    pub low: f64,
    /// A game's own tokens, in a stack at the middle's near side, across
    /// from the round ones, in place of the rail.
    pub near: Option<Stack>,
    /// The gap between the task cards stops this far short of the labels'
    /// strip, for a game's own beyond it, between the labels. The task
    /// cards' openings are then as much narrower as keeps them in the gap.
    pub far: f64,
}

/// A stack of rectangular tokens, in a well as long as the middle is wide,
/// between the cards' walls: flush with what's round it, as the round
/// tokens are. Its wall toward the middle is open in the middle, and the
/// floor cut back under the tokens there, to get a finger under them.
#[derive(Debug, Clone, Copy)]
pub struct Stack {
    /// A token: across the box, along it.
    pub size: [f64; 2],
    pub thick: f64,
    pub count: u32,
}

/// The gap in a near stack's wall, and how far the floor is cut back from
/// it under the tokens.
const NEAR_OPEN: f64 = 18.0;
const NEAR_UNDER: f64 = 6.0;

impl Lay {
    /// The main cards' well's corner.
    pub const fn main_at(&self) -> [f64; 2] {
        let y = if self.inward {
            2.0 * WALL + MIDDLE
        } else {
            WALL
        };
        [MAIN_AT_X, y]
    }

    /// The middle of what's beside the main cards, along the box.
    pub const fn side_y(&self) -> f64 {
        self.main_at()[1] + MAIN_WELL[1] / 2.0
    }

    /// The middle: from, to, along the box.
    pub const fn middle_y(&self) -> [f64; 2] {
        let from = if self.inward {
            WALL
        } else {
            TASK_Y - WALL - MIDDLE
        };
        [from, from + MIDDLE]
    }

    /// The main cards' wall toward the middle, inside, and which way along
    /// the box the middle is from it.
    const fn main_face(&self) -> (f64, i32) {
        let y = self.main_at()[1];
        if self.inward {
            (y, -1)
        } else {
            (y + MAIN_WELL[1], 1)
        }
    }

    /// Where the gap between the task cards ends, along the box.
    pub const fn gap_end(&self) -> f64 {
        SIZE[1] - LABEL_STRIP - self.far
    }

    /// The task cards' openings: their middle, along the box, and across.
    /// As wide as their posts leave, but for where the gap ends.
    const fn task_open(&self) -> (f64, f64) {
        let from = TASK_Y + TASK_POST;
        let most = self.gap_end() - PINCH_TOP_R - 1.0;
        let to = if most < from + TASK_OPEN {
            most
        } else {
            from + TASK_OPEN
        };
        ((from + to) / 2.0, to - from)
    }

    /// The near stack's well: from, to, across the box, and its floor.
    const fn near_well(&self) -> Option<([f64; 2], f64)> {
        match self.near {
            Some(stack) => {
                let floor = H - self.low - UNDER - stack.count as f64 * stack.thick;
                Some(([WALL, WALL + stack.size[0] + TOKEN_CLEAR], floor))
            }
            None => None,
        }
    }

    /// Where the near stack's lowest token's corner is.
    pub const fn near_at(&self) -> Option<[f64; 3]> {
        match (self.near, self.near_well()) {
            (Some(stack), Some(([x, _], floor))) => {
                let [from, to] = self.middle_y();
                let y = (from + to - stack.size[1]) / 2.0;
                Some([x + TOKEN_CLEAR / 2.0, y, floor])
            }
            _ => None,
        }
    }

    /// Where the middle starts, across the box: past the rail, or the near
    /// stack's wall.
    const fn middle_x(&self) -> f64 {
        match self.near_well() {
            Some(([_, to], _)) => to + WALL,
            None => RAIL,
        }
    }

    /// The main cards' opening: its middle, and across. As wide as its
    /// posts leave, but no nearer a near stack than the round tokens.
    const fn main_open(&self) -> (f64, f64) {
        let to = MAIN_X + MAIN_OPEN / 2.0;
        let most = self.middle_x() + 2.0 * PINCH_TOP_R;
        let from = if most > MAIN_X - MAIN_OPEN / 2.0 {
            most
        } else {
            MAIN_X - MAIN_OPEN / 2.0
        };
        ((from + to) / 2.0, to - from)
    }

    /// The round tokens' well's middle, and its floor.
    const fn token_at(&self) -> [f64; 2] {
        let [from, to] = self.middle_y();
        [TOKEN_X, (from + to) / 2.0]
    }

    const fn token_floor(&self) -> f64 {
        H - self.low - UNDER - TOKEN_N as f64 * TOKEN_T
    }
}

// Labels

const FONT: &str = "Orbitron";
/// Each by its stack, as read from the middle of the box: so TODO is on
/// that reader's left, at the near x.
const LABELS: [&str; 2] = ["TODO", "DONE"];
/// The most a label takes of its strip: along x, and along y.
const LABEL_SIZE: [f64; 2] = [24.0, LABEL_STRIP - 2.5];
/// Inlaid this deep in the top: three 0.2 mm layers.
const LABEL_D: f64 = 0.6;
const LABEL_Y: f64 = SIZE[1] - LABEL_STRIP / 2.0;

const BODY_COLOR: &str = "white";
const LABEL_COLORS: [&str; 2] = ["gold", "limegreen"];

/// What the measures above have to leave, or nothing fits.
pub fn check(lay: Lay) -> Result<(), &'static str> {
    // How far apart the ends of the tokens' well's wall are.
    let token_open =
        2.0 * (((TOKEN_R + TOKEN_LIP_R).powi(2) - TOKEN_LIP.powi(2)).sqrt() - TOKEN_LIP_R);
    let needs = [
        (
            WALL - TOKEN_BITE.max(0.0) >= 0.9,
            "the round tokens' well leaves too little wall",
        ),
        (
            TOKEN_FACE - PINCH_TOP_R >= MAIN_X + MAIN_OPEN / 2.0 + PINCH_TOP_R,
            "the round tokens are in the way of the main cards' opening",
        ),
        (
            token_open <= TOKEN_D - 2.5,
            "the round tokens' well is open too wide",
        ),
        (
            GAP_X[1] - GAP_X[0] >= 20.0,
            "no room for fingers between the task cards",
        ),
        (
            lay.task_open().1 >= 30.0,
            "the gap between the task cards is too short for their openings",
        ),
        (
            lay.token_floor() >= FLOOR_T,
            "the round tokens' stack is too low",
        ),
        (
            lay.main_open().1 >= 40.0,
            "no room for the main cards' opening between the tokens",
        ),
        (
            match (lay.near, lay.near_well()) {
                (Some(stack), Some((_, floor))) => {
                    floor >= FLOOR_T
                        && stack.size[1] + 0.3 <= MIDDLE
                        && stack.size[1] >= NEAR_OPEN + 8.0
                        && stack.size[0] >= NEAR_UNDER + 8.0
                }
                _ => true,
            },
            "the near stack's tokens don't fit their well",
        ),
    ];
    match needs.iter().find(|(holds, _)| !holds) {
        Some((_, why)) => Err(why),
        None => Ok(()),
    }
}

/// A deck's opening: a pinch slot `across` through its wall, the middle of
/// it at (x, y) on the wall's inside face, out the way `along`; and the
/// floor cut back under the cards.
fn opening(
    draw: &Draw,
    at: DVec2,
    along: [i32; 2],
    across: f64,
    floor: f64,
) -> Result<Vec<Solid>, Failed> {
    let slot = Slot::new(
        at,
        dvec2(f64::from(along[0]), f64::from(along[1])),
        WALL,
        pinch(across, -10.0, H, PINCH_TOP_R),
    );
    let half = across / 2.0;
    let (frame, turn) = match along {
        [0, 1] => (at + dvec2(half, 0.0), TOWARD_MINUS_Y),
        [0, -1] => (at - dvec2(half, 0.0), 0.0),
        [1, 0] => (at - dvec2(0.0, half), TOWARD_MINUS_X),
        _ => (at + dvec2(0.0, half), TOWARD_PLUS_X),
    };
    let mut cuts = slot.cuts(draw)?;
    cuts.push(notch(draw, across, WALL, CUT_BACK, floor, frame, turn)?);
    Ok(cuts)
}

/// The main cards' well, its floor raised, and its opening.
fn main_cuts(draw: &Draw, lay: Lay) -> Result<Vec<Solid>, Failed> {
    let [wx, wy] = MAIN_WELL;
    let floor = FLOOR_T + lay.bump;
    let (face, way) = lay.main_face();
    let mut cuts = vec![well(
        draw,
        lay.main_at().into(),
        wx,
        wy,
        floor,
        H,
        0.0,
        0.0,
    )?];
    let (x, across) = lay.main_open();
    cuts.extend(opening(draw, dvec2(x, face), [0, way], across, floor)?);
    Ok(cuts)
}

/// The round tokens' well with the end of the middle before it, the corners
/// between them rounded: the ends of the well's wall.
fn token_plan(lay: Lay) -> Result<Profile, Failed> {
    let [cx, cy] = lay.token_at();
    let x = cx - TOKEN_WRAP;
    // Short of the middle's sides, which the middle itself cuts.
    let half = MIDDLE / 2.0 - 0.5;
    Profile::circle(dvec2(cx, cy), TOKEN_R)
        .union(&rect(x - 6.0, cy - half, x, cy + half))?
        .offset(TOKEN_LIP_R)?
        .offset(-TOKEN_LIP_R)
}

/// The middle, open down through the floor: from the rail, or the near
/// stack, to the flat face under the round tokens' floor, and on between
/// the task cards, or, the main cards between, that apart. Its corners
/// rounded. And the dip in the rail, or all that's round the middle
/// lowered, and the near stack's well: one cut with the middle, as the
/// kernel won't cut to a face that lies in the middle's own.
fn middle_cuts(draw: &Draw, lay: Lay) -> Result<Vec<Solid>, Failed> {
    let [from, to] = lay.middle_y();
    let gap = if lay.inward { TASK_Y } else { to - 1.0 };
    let between = rect(GAP_X[0], gap, GAP_X[1], lay.gap_end());
    let r = FILLET_R / 2.0;
    let start = lay.middle_x();
    let mut plan = rect(start, from, TOKEN_FACE, to).union(&between)?;
    let mut wells = Vec::new();
    if let Some(([x0, x1], floor)) = lay.near_well() {
        // The gap in its wall, and on under the tokens.
        let (y, half) = ((from + to) / 2.0, NEAR_OPEN / 2.0);
        plan = plan.union(&rect(x1 - NEAR_UNDER, y - half, start + 1.0, y + half))?;
        wells.push(draw.up(&rect(x0, from, x1, to), floor, H + 1.0 - floor)?);
    }
    let plan = plan.offset(-r)?.offset(r)?.offset(r)?.offset(-r)?;
    let mut open = draw.up(&plan, -1.0, H + 2.0)?;
    for well in &wells {
        open = open.fuse(well)?;
    }
    if lay.low > 0.0 {
        let lo = dvec3(-1.0, from - WALL - 1.0, H - lay.low);
        open = open.fuse(&draw.block(lo, dvec3(SIZE[0] + 1.0, to, H + 1.0))?)?;
    }
    let mut cuts = vec![open];
    if lay.low == 0.0 && lay.near.is_none() {
        let dip = Slot::new(
            dvec2(0.0, (from + to) / 2.0),
            DVec2::X,
            RAIL,
            pinch(LIFT[0], H - LIFT[1], H, LIFT_R),
        );
        cuts.extend(dip.cuts(draw)?);
    }
    Ok(cuts)
}

/// The round tokens' well: the middle takes the side of it toward the main
/// cards' opening, less than half, so what's left holds the tokens in. Their
/// floor's edge there is flush with the ends of the well's wall. The floor
/// meets that wall square.
fn token_cuts(draw: &Draw, lay: Lay) -> Result<Vec<Solid>, Failed> {
    let floor = lay.token_floor();
    Ok(vec![draw.up(&token_plan(lay)?, floor, H + 1.0 - floor)?])
}

/// The task cards' wells, and their openings, each toward the other.
fn task_cuts(draw: &Draw, lay: Lay) -> Result<Vec<Solid>, Failed> {
    let [wx, wy] = TASK_WELL;
    let (y, across) = lay.task_open();
    let mut cuts = Vec::new();
    for (x, face, way) in [
        (TASK_XS[0], TASK_XS[0] + wx, 1),
        (TASK_XS[1], TASK_XS[1], -1),
    ] {
        cuts.push(well(draw, dvec2(x, TASK_Y), wx, wy, FLOOR_T, H, 0.0, 0.0)?);
        cuts.extend(opening(draw, dvec2(face, y), [way, 0], across, FLOOR_T)?);
    }
    Ok(cuts)
}

/// A stack's label, on the strip beyond it, sized to fit `LABEL_SIZE`.
fn label(i: usize) -> Result<Profile, Failed> {
    let set = |em: f64| {
        text(LABELS[i], em, FONT, FontStyle::Bold).map_err(|why| Failed {
            doing: "label",
            why,
        })
    };
    let [lo, hi] = set(10.0)?.bounds();
    let k = (LABEL_SIZE[0] / (hi.x - lo.x)).min(LABEL_SIZE[1] / (hi.y - lo.y));
    let label = set(10.0 * k)?;
    let [lo, hi] = label.bounds();
    let at = dvec2(TASK_XS[i] + TASK_WELL[0] / 2.0, LABEL_Y);
    Ok(label.moved(at - (lo + hi) / 2.0))
}

/// A label, inlaid in the top: or, `cut`, what to cut for it, which runs on
/// up out of the top.
fn inlay(draw: &Draw, i: usize, cut: bool) -> Result<Solid, Failed> {
    let over = if cut { 1.0 } else { 0.0 };
    draw.up(&label(i)?, H - LABEL_D, LABEL_D + over)
}

/// The insert cut square, before any edge is eased: less a game's own cuts,
/// `side`, laid out as `lay`. Each cut in turn.
fn carved(draw: &Draw, side: Vec<Solid>, lay: Lay) -> Result<Solid, Failed> {
    let mut cuts = main_cuts(draw, lay)?;
    cuts.extend(token_cuts(draw, lay)?);
    cuts.extend(side);
    cuts.extend(task_cuts(draw, lay)?);
    cuts.extend(middle_cuts(draw, lay)?);
    let mut body = draw.up(&octagon(SIZE[0], SIZE[1], CHAMFER_CORNER), 0.0, H)?;
    for cut in &cuts {
        body = body.cut(cut)?;
    }
    Ok(body)
}

/// Whether an edge is the round tokens' floor's, at `floor`, where it ends
/// at the flat face under it.
fn token_edge(edge: &Edge, floor: f64) -> bool {
    let at = |p: &DVec3| (p.x - TOKEN_FACE).abs() < 1e-6 && (p.z - floor).abs() < 1e-6;
    edge.ends.iter().chain([&edge.middle]).all(at)
}

/// What to cut to round the round tokens' floor's edge, at z, by r: a cove along
/// it, less the ends of the well's wall, which stand on the floor at its
/// ends. The kernel can't round it: it ends where those are tangent to the
/// face under it.
fn token_cove(draw: &Draw, edge: &Edge, z: f64, r: f64) -> Result<Solid, Failed> {
    let x = TOKEN_FACE;
    let [y0, y1] = [edge.ends[0].y, edge.ends[1].y];
    let (y0, y1) = (y0.min(y1), y0.max(y1));
    let line = |x: f64, z: f64| Segment::Line { to: dvec2(x, z) };
    // Across the edge: what's outside a quarter round of it, and on out of
    // the face.
    let outline = Outline {
        start: dvec2(x - 0.5, z),
        segments: vec![
            line(x - 0.5, z - r),
            line(x, z - r),
            Segment::Arc {
                to: dvec2(x + r, z),
                center: dvec2(x + r, z - r),
                clockwise: true,
            },
            line(x - 0.5, z),
        ],
    };
    let section = Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    };
    // Its x along the box's, its y up: so drawn back, toward y.
    let plane = Plane {
        origin: dvec3(0.0, y0, 0.0),
        x: DVec3::X,
        y: DVec3::Z,
    };
    let cove = draw.extrude(&section.on(plane), -(y1 - y0))?;
    let lips = [y0, y1]
        .map(|y| {
            let lip = Profile::circle(dvec2(x + TOKEN_LIP_R, y), TOKEN_LIP_R);
            draw.up(&lip, z - r - 0.5, r + 0.5)
        })
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    cove.cut_all(&lips)
}

/// The insert, laid out as `lay`, less a game's own cuts. Cut square, then
/// every edge eased at once; the labels' pockets after, which stay sharp,
/// for the inlays.
pub fn insert(draw: &Draw, side: Vec<Solid>, lay: Lay) -> Result<Solid, Failed> {
    let square = carved(draw, side, lay)?;
    let z = lay.token_floor();
    let own = |edge: &Edge| token_edge(edge, z);
    let floor: Vec<Edge> = square.edges()?.into_iter().filter(own).collect();
    let mut cuts = Vec::new();
    for edge in &floor {
        cuts.push(token_cove(draw, edge, z, ROUND_TOP)?);
    }
    cuts.extend([inlay(draw, 0, true)?, inlay(draw, 1, true)?]);
    eased(draw, &square, ROUND_TOP, FOOT_C, own)?.cut_all(&cuts)
}

/// An insert, and the labels inlaid in it.
pub fn pieces(draw: &Draw, insert: Solid) -> Result<Vec<Piece>, Failed> {
    let mut out = vec![
        Piece::builder()
            .solid(insert)
            .name("insert")
            .color(BODY_COLOR)
            .build(),
    ];
    for (i, name) in LABELS.iter().enumerate() {
        out.push(
            Piece::builder()
                .solid(inlay(draw, i, false)?)
                .name(name.to_lowercase())
                .color(LABEL_COLORS[i])
                .several(true)
                .build(),
        );
    }
    Ok(out)
}

/// The insert's pieces, with the cards and the round tokens, a game's
/// `tokens`, in it, laid out as `lay`.
pub fn contents(
    draw: &Draw,
    insert: &[Piece],
    tokens: &str,
    lay: Lay,
) -> Result<Vec<Piece>, Failed> {
    let main = ("main cards".to_string(), lay.main_at(), MAIN_WELL);
    let mut cards = vec![(main.0, main.1, main.2, FLOOR_T + lay.bump)];
    for (name, x) in LABELS.iter().zip(TASK_XS) {
        let name = format!("{} cards", name.to_lowercase());
        cards.push((name, [x, TASK_Y], TASK_WELL, FLOOR_T));
    }
    let c = STACK_CLEAR / 2.0;
    let mut out = insert.to_vec();
    for (name, [x, y], [wx, wy], floor) in cards {
        let stack = draw.block(
            dvec3(x + c, y + c, floor),
            dvec3(x + wx - c, y + wy - c, H - 4.0),
        )?;
        out.push(
            Piece::builder()
                .solid(stack)
                .name(name)
                .color("lightslategray")
                .parent("contents")
                .build(),
        );
    }
    let round = Profile::circle(lay.token_at().into(), TOKEN_D / 2.0);
    for i in 0..TOKEN_N {
        let token = draw.up(&round, lay.token_floor() + f64::from(i) * TOKEN_T, TOKEN_T)?;
        out.push(
            Piece::builder()
                .solid(token)
                .name(format!("{tokens} token {}", i + 1))
                .color("steelblue")
                .parent(format!("contents/{tokens}"))
                .build(),
        );
    }
    Ok(out)
}
