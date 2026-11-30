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
//! The insert prints as it lies, in one color, with the labels inlaid in its
//! top in two more.
//!
//! This is python/designs/crew.py's.

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::tray::{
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
/// The round tokens' stack comes this far short of the top.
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
const LABEL_STRIP: f64 = 8.0;
/// The round tokens' well is solid to the cards' walls at each side for this
/// far past the tokens' middle, to keep them from sliding out: they only
/// lift out.
const TOKEN_WRAP: f64 = 10.0;
/// Where the well's wall ends at its opening, it's rounded by this.
const TOKEN_LIP_R: f64 = 1.0;

/// The main cards' well, across the box, in the corner at the origin.
pub const MAIN_WELL: [f64; 2] = [SLEEVE[1] + STACK_CLEAR, SLEEVE[0] + STACK_CLEAR];
pub const MAIN_AT: [f64; 2] = [WALL, WALL];
/// Its wall toward the middle, inside, and its opening: its middle, and
/// across.
const MAIN_FACE: f64 = MAIN_AT[1] + MAIN_WELL[1];
const MAIN_X: f64 = MAIN_AT[0] + MAIN_WELL[0] / 2.0;
const MAIN_OPEN: f64 = MAIN_WELL[0] - 2.0 * MAIN_POST;

/// Beside the main cards, a game's own: what's left of the box's width,
/// between walls, and the middle of it along the box.
pub const SIDE_X: [f64; 2] = [MAIN_AT[0] + MAIN_WELL[0] + WALL, SIZE[0] - WALL];
pub const SIDE_Y: f64 = MAIN_AT[1] + MAIN_WELL[1] / 2.0;

/// The task cards' wells, along the box, at each side, the labels beyond
/// them.
const TASK_WELL: [f64; 2] = [TASK[0] + STACK_CLEAR, TASK[1] + STACK_CLEAR];
const TASK_Y: f64 = SIZE[1] - LABEL_STRIP - TASK_WELL[1];
const TASK_XS: [f64; 2] = [WALL, SIZE[0] - WALL - TASK_WELL[0]];
const TASK_OPEN: f64 = TASK_WELL[1] - 2.0 * TASK_POST;
/// Between them, open: from, to.
const GAP_X: [f64; 2] = [TASK_XS[0] + TASK_WELL[0] + WALL, TASK_XS[1] - WALL];

/// The middle: from the main cards' wall to the task cards'.
const MIDDLE_Y: [f64; 2] = [MAIN_FACE + WALL, TASK_Y - WALL];

/// The round tokens' well, in the middle, at its far side: its middle, and
/// its floor. If it's wider than the middle, it takes that from the walls.
const TOKEN_R: f64 = (TOKEN_D + TOKEN_CLEAR) / 2.0;
const TOKEN_AT: [f64; 2] = [SIZE[0] - WALL - TOKEN_R, (MIDDLE_Y[0] + MIDDLE_Y[1]) / 2.0];
const TOKEN_FLOOR: f64 = H - UNDER - TOKEN_N as f64 * TOKEN_T;
const TOKEN_BITE: f64 = TOKEN_R - (MIDDLE_Y[1] - MIDDLE_Y[0]) / 2.0;
/// Half way round the ends of the tokens' well's wall, where they're nearest
/// each other: how far short of the tokens' middle they are.
const TOKEN_LIP: f64 = TOKEN_WRAP - TOKEN_LIP_R;
/// The tokens' floor runs as far as those ends do, to a flat face below it.
const TOKEN_FACE: f64 = TOKEN_AT[0] - TOKEN_WRAP;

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
pub fn check() -> Result<(), &'static str> {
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
    let slot = Slot {
        at,
        along: dvec2(f64::from(along[0]), f64::from(along[1])),
        depth: WALL,
        opening: pinch(across, -10.0, H, PINCH_TOP_R),
    };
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

/// The main cards' well, its floor raised by `bump`, and its opening.
fn main_cuts(draw: &Draw, bump: f64) -> Result<Vec<Solid>, Failed> {
    let [wx, wy] = MAIN_WELL;
    let floor = FLOOR_T + bump;
    let mut cuts = vec![well(draw, MAIN_AT.into(), wx, wy, floor, H, 0.0, 0.0)?];
    cuts.extend(opening(
        draw,
        dvec2(MAIN_X, MAIN_FACE),
        [0, 1],
        MAIN_OPEN,
        floor,
    )?);
    Ok(cuts)
}

/// The round tokens' well with the end of the middle before it, the corners
/// between them rounded: the ends of the well's wall.
fn token_plan() -> Result<Profile, Failed> {
    let [cx, cy] = TOKEN_AT;
    let x = cx - TOKEN_WRAP;
    // Short of the middle's sides, which the middle itself cuts.
    let half = (MIDDLE_Y[1] - MIDDLE_Y[0]) / 2.0 - 0.5;
    Profile::circle(dvec2(cx, cy), TOKEN_R)
        .union(&rect(x - 6.0, cy - half, x, cy + half))?
        .offset(TOKEN_LIP_R)?
        .offset(-TOKEN_LIP_R)
}

/// The middle, open down through the floor: from the rail to the flat face
/// under the round tokens' floor, and on between the task cards. Its corners
/// rounded. And the dip in the rail.
fn middle_cuts(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    let between = rect(GAP_X[0], MIDDLE_Y[1] - 1.0, GAP_X[1], SIZE[1] - LABEL_STRIP);
    let r = FILLET_R / 2.0;
    let plan = rect(RAIL, MIDDLE_Y[0], TOKEN_FACE, MIDDLE_Y[1])
        .union(&between)?
        .offset(-r)?
        .offset(r)?
        .offset(r)?
        .offset(-r)?;
    let dip = Slot {
        at: dvec2(0.0, (MIDDLE_Y[0] + MIDDLE_Y[1]) / 2.0),
        along: DVec2::X,
        depth: RAIL,
        opening: pinch(LIFT[0], H - LIFT[1], H, LIFT_R),
    };
    let mut cuts = vec![draw.up(&plan, -1.0, H + 2.0)?];
    cuts.extend(dip.cuts(draw)?);
    Ok(cuts)
}

/// The round tokens' well: the middle takes the side of it toward the main
/// cards' opening, less than half, so what's left holds the tokens in. Their
/// floor's edge there is flush with the ends of the well's wall. The floor
/// meets that wall square.
fn token_cuts(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    Ok(vec![draw.up(
        &token_plan()?,
        TOKEN_FLOOR,
        H + 1.0 - TOKEN_FLOOR,
    )?])
}

/// The task cards' wells, and their openings, each toward the other.
fn task_cuts(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    let [wx, wy] = TASK_WELL;
    let y = TASK_Y + wy / 2.0;
    let mut cuts = Vec::new();
    for (x, face, way) in [
        (TASK_XS[0], TASK_XS[0] + wx, 1),
        (TASK_XS[1], TASK_XS[1], -1),
    ] {
        cuts.push(well(draw, dvec2(x, TASK_Y), wx, wy, FLOOR_T, H, 0.0, 0.0)?);
        cuts.extend(opening(draw, dvec2(face, y), [way, 0], TASK_OPEN, FLOOR_T)?);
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
/// `side`, the main cards' floor raised by `bump`. Each cut in turn.
pub fn carved(draw: &Draw, side: Vec<Solid>, bump: f64) -> Result<Solid, Failed> {
    let mut cuts = main_cuts(draw, bump)?;
    cuts.extend(token_cuts(draw)?);
    cuts.extend(side);
    cuts.extend(task_cuts(draw)?);
    cuts.extend(middle_cuts(draw)?);
    let mut body = draw.up(&octagon(SIZE[0], SIZE[1], CHAMFER_CORNER), 0.0, H)?;
    for cut in &cuts {
        body = body.cut(cut)?;
    }
    Ok(body)
}

/// Whether an edge is the round tokens' floor's, where it ends at the flat
/// face under it.
fn token_edge(edge: &Edge) -> bool {
    let at = |p: &DVec3| (p.x - TOKEN_FACE).abs() < 1e-6 && (p.z - TOKEN_FLOOR).abs() < 1e-6;
    edge.ends.iter().chain([&edge.middle]).all(at)
}

/// What to cut to round the round tokens' floor's edge by r: a cove along
/// it, less the ends of the well's wall, which stand on the floor at its
/// ends. The kernel can't round it: it ends where those are tangent to the
/// face under it.
fn token_cove(draw: &Draw, edge: &Edge, r: f64) -> Result<Solid, Failed> {
    let (x, z) = (TOKEN_FACE, TOKEN_FLOOR);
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

/// The insert, less a game's own cuts. Cut square, then every edge eased at
/// once; the labels' pockets after, which stay sharp, for the inlays.
pub fn insert(draw: &Draw, side: Vec<Solid>, bump: f64) -> Result<Solid, Failed> {
    let square = carved(draw, side, bump)?;
    let floor: Vec<Edge> = square.edges()?.into_iter().filter(token_edge).collect();
    let mut cuts = Vec::new();
    for edge in &floor {
        cuts.push(token_cove(draw, edge, ROUND_TOP)?);
    }
    cuts.extend([inlay(draw, 0, true)?, inlay(draw, 1, true)?]);
    eased(draw, &square, ROUND_TOP, FOOT_C, token_edge)?.cut_all(&cuts)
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
/// `tokens`, in it: the main cards on a floor raised by `bump`.
pub fn contents(
    draw: &Draw,
    insert: &[Piece],
    tokens: &str,
    bump: f64,
) -> Result<Vec<Piece>, Failed> {
    let mut cards = vec![("main cards".to_string(), MAIN_AT, MAIN_WELL, FLOOR_T + bump)];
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
    let round = Profile::circle(TOKEN_AT.into(), TOKEN_D / 2.0);
    for i in 0..TOKEN_N {
        let token = draw.up(&round, TOKEN_FLOOR + f64::from(i) * TOKEN_T, TOKEN_T)?;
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
