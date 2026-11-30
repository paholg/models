//! What only fills the box round the rest: honeycombs, and the frame round
//! the boards.

use glam::{DVec2, DVec3, dvec2};

use super::{BOARD_STACK_H, CARD_T, INNER, WALL};
use crate::designs::tray::{CHAMFER_CORNER, CHAMFER_OUT, RIM_C, block, carve, flare, rect, slab};
use crate::{Draw, Failed, Plane, Profile, Solid};

// Honeycombs: a piece that only fills a gap, or holds up what's over it, is
// the outline, its outside edges chamfered top and bottom, with a border as
// thick as a wall, and inside that big cells, `HONEY_CELL` from flat to
// flat, in walls thinner than the border, as all they do is hold something
// up.
// The cells' walls run along y, half a pitch apart, or along x if turned.
// The cells are set across those so that no wall runs close beside an edge
// of the outline, leaving a slot: of the shifts within half a pitch, the
// one that leaves the nearest wall furthest from the outline's edges that
// way is used.
const HONEY_CELL: f64 = 20.0;
const HONEY_WALL: f64 = 0.8;
const HONEY_PITCH: f64 = HONEY_CELL + HONEY_WALL;

fn honey_shift(edges: [f64; 2]) -> f64 {
    let half_pitch = HONEY_PITCH / 2.0;
    let nearest = |s: f64| {
        edges
            .iter()
            .map(|e| {
                let d = (e - s).rem_euclid(half_pitch);
                d.min(half_pitch - d)
            })
            .fold(f64::MAX, f64::min)
    };
    // The first of the furthest.
    let mut best = 0.0;
    for k in 0..=(half_pitch * 10.0) as u32 {
        let shift = f64::from(k) / 10.0;
        if nearest(shift) > nearest(best) {
            best = shift;
        }
    }
    best
}

/// A rectangle, its corners rounded, h tall: see above.
pub fn honeycomb(draw: &Draw, size: [f64; 2], h: f64, turned: bool) -> Result<Solid, Failed> {
    let [x, y] = size;
    let outline = Profile::rounded_rectangle(dvec2(x, y) / 2.0, dvec2(x, y), CHAMFER_CORNER);
    let inside = rect(WALL, WALL, x - WALL, y - WALL);
    let (across, along) = if turned { (y, x) } else { (x, y) };
    let shift = honey_shift([WALL, across - WALL]);
    let row = HONEY_PITCH * 3f64.sqrt() / 2.0;
    let turn: f64 = if turned { 0.0 } else { 30.0 };
    let hexagon = |at: DVec2| {
        let r = HONEY_CELL / 3f64.sqrt();
        let corners: Vec<DVec2> = (0..6)
            .map(|i| at + r * DVec2::from_angle((turn + 60.0 * f64::from(i)).to_radians()))
            .collect();
        Profile::polygon(&corners)
    };
    // A cell at a time: brepkit won't cut with them all as one.
    let mut cells = Vec::new();
    for j in -1..(along / row).ceil() as i32 + 2 {
        for i in -1..(across / HONEY_PITCH).ceil() as i32 + 2 {
            let a = shift + (f64::from(i) + f64::from(j.rem_euclid(2)) / 2.0) * HONEY_PITCH;
            let b = f64::from(j) * row;
            let at = if turned { dvec2(b, a) } else { dvec2(a, b) };
            for cell in inside.intersection(&hexagon(at))?.regions {
                let cell = Profile {
                    regions: vec![cell],
                };
                cells.push(draw.up(&cell, -1.0, h + 2.0)?);
            }
        }
    }
    slab(draw, &outline, h, CHAMFER_OUT, CHAMFER_OUT)?.cut_all(&cells)
}

// The frame round the board stack: it fills the box round the player
// boards, so they can't slide, and is the stack's height, for what's above
// to sit on. Two halves, one per end of the box, each a C; print two. Under
// the player boards it's a shelf, in to the action boards: the boards'
// edges rest on it, and it stiffens the thin wall round them.
pub const PLAYER_BOARD: [f64; 2] = [299.0, 190.0];
/// The biggest of its layers.
pub const ACTION_BOARD: [f64; 2] = [266.0, 183.0];
/// The layers under the player boards.
const BOARDS_UNDER: f64 = 4.0;
const FRAME_CLEAR: f64 = 1.5;
pub const FRAME_HALF_SIZE: [f64; 2] = [INNER[0] / 2.0, INNER[1]];
const FRAME_SHELF_H: f64 = BOARDS_UNDER * CARD_T;
/// The long sides' thickness, round the player boards.
const FRAME_SIDE: f64 = (FRAME_HALF_SIZE[1] - PLAYER_BOARD[1] - FRAME_CLEAR) / 2.0;
/// Finger detents, one in each long side: their radius, the wall left
/// outside them, and where along the half they sit.
const FRAME_DETENT_R: f64 = 14.0;
const FRAME_DETENT_SKIN: f64 = 3.0;
const FRAME_DETENT_X: f64 = FRAME_HALF_SIZE[0] / 2.0;

const _: () = assert!(
    FRAME_DETENT_SKIN + 2.0 * FRAME_DETENT_R
        > FRAME_SIDE + (PLAYER_BOARD[1] - ACTION_BOARD[1]) / 2.0,
    "detent doesn't reach through the shelf"
);

/// A C round one end of the board stack, its far end at x = INNER[0] / 2:
/// the action boards' well through it, and the player boards' over the
/// shelf, both rims chamfered, and a finger detent in each long side: a
/// round hole down through the wall and the shelf, to get a fingertip under
/// the player boards' edge.
pub fn frame_half(draw: &Draw) -> Result<Solid, Failed> {
    let [x, y] = FRAME_HALF_SIZE;
    let h = BOARD_STACK_H;
    let board_well = |board: [f64; 2]| {
        let (bx, by) = (board[0] + FRAME_CLEAR, board[1] + FRAME_CLEAR);
        rect(
            (INNER[0] - bx) / 2.0,
            (y - by) / 2.0,
            (INNER[0] + bx) / 2.0,
            (y + by) / 2.0,
        )
    };
    let (shelf, boards) = (board_well(ACTION_BOARD), board_well(PLAYER_BOARD));
    let at = |z: f64| Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    };
    let mut cuts = vec![
        draw.up(&shelf, -1.0, h + 2.0)?,
        draw.up(&boards, FRAME_SHELF_H, h)?,
        flare(draw, &shelf, CHAMFER_OUT, at(FRAME_SHELF_H), -1.0)?,
        flare(draw, &boards, RIM_C, at(h), -1.0)?,
    ];
    for cy in [
        FRAME_DETENT_SKIN + FRAME_DETENT_R,
        y - FRAME_DETENT_SKIN - FRAME_DETENT_R,
    ] {
        let hole = Profile::circle(dvec2(FRAME_DETENT_X, cy), FRAME_DETENT_R);
        cuts.push(draw.up(&hole, -1.0, h + 2.0)?);
        cuts.push(flare(draw, &hole, CHAMFER_OUT, at(0.0), 1.0)?);
        cuts.push(flare(draw, &hole, CHAMFER_OUT, at(h), -1.0)?);
        // The shelf's rim, inside the boards' well: up to its wall, and
        // above the shelf leaning away from that, not to lie on it.
        let [low, high] = boards.bounds();
        let (near, far) = if cy < y / 2.0 {
            (low.y, high.y)
        } else {
            (high.y, low.y)
        };
        let lean = (far - near).signum();
        let within = Profile::polygon_wound(&[
            dvec2(near, 0.0),
            dvec2(far, 0.0),
            dvec2(far, h),
            dvec2(near + lean * (h - FRAME_SHELF_H), h),
            dvec2(near, FRAME_SHELF_H),
        ])
        .0;
        let across = Plane {
            origin: low.x * DVec3::X,
            x: DVec3::Y,
            y: DVec3::Z,
        };
        cuts.push(
            flare(draw, &hole, CHAMFER_OUT, at(FRAME_SHELF_H), -1.0)?
                .common(&draw.extrude(&within.on(across), high.x - low.x)?)?,
        );
    }
    carve(block(draw, x, y, h, CHAMFER_OUT)?, &cuts)
}
