//! A Feast for Odin + The Norwegians: an insert for the whole box.
//!
//! x is along the box's length, y across it, z up, from the box's inside
//! corner.
//!
//! Bottom to top:
//! 1. The big boards, in a frame that fills the box round them, and the
//!    rulebooks on top of those.
//! 2. Two identical half trays of the small, often-used tiles and money, one
//!    per end of the table, side by side; each half tray is two pieces, a
//!    and b, to fit the bed.
//! 3. The special tiles' boards.
//! 4. to 6. The rest, in columns of trays that all come to one height:
//!    - The front strip, under the card trays: the mountain strips, in two
//!      stacks. At its end: the boat market and the misc bin (4), and over
//!      them the VP and penalty tokens and the 2x5 money (6), beside a
//!      spacer.
//!    - The back, in two stacks. A square one at the end of the box: the
//!      setup buildings, and a riser behind them (4); the islands (5); the
//!      in-game buildings (6). Beside it, the rest of the length: the wooden
//!      goods and the vikings, side by side and deep (4-5), and the big
//!      tiles over them (6).
//!
//! Tile bins are shallow, each with a curved scoop up the front wall to
//! slide tiles out on; a bin that would be packed tighter than `MAX_FILL`
//! says so. Cardboard stacks sit in wells with finger notches to lift them
//! out whole.
//!
//! Each tray is drawn as it lies in the box, from its own corner, and prints
//! that way up. A tray is one color: `game` for what comes out in play, and
//! `setup` for what only comes out to set up, along with the frame, the
//! vikings and the fillers, which don't. Icons are inlaid in a color of
//! their own.

use std::collections::BTreeMap;
use std::rc::Rc;

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::designs::tray::CHAMFER_OUT;
use crate::designs::tray::{block, carve, well};
use crate::{
    Design, Draw, Failed, Invalid, Kind, Object, OrcaSettings, Piece, Placement, Printer, Project,
    Skip, Solid, View, WallSequence,
};

mod bins;
mod buildings;
mod decks;
mod fillers;
mod open;
mod special;
mod stacks;

use bins::{Bin, ICON_D, Icon, Row, Tray, coin, grid, icon_cuts, inlays, into_front, u_icon};
use buildings::Buildings;
use decks::deck_tray;
use fillers::{ACTION_BOARD, FRAME_HALF_SIZE, PLAYER_BOARD, frame_half, honeycomb};
use open::open_tray;
use special::{special_forge, special_others};
use stacks::{STRIPS_SIZE, boat_tray, strips_tray, vp_tray};

// Box

/// Inside, measured.
const BOX: [f64; 3] = [306.0, 218.0, 119.0];
/// What the inserts leave of the box, in all, along each of x and y. They
/// sit touching: no gap is drawn between them.
const BOX_CLEAR: f64 = 1.5;
const INNER: [f64; 2] = [BOX[0] - BOX_CLEAR, BOX[1] - BOX_CLEAR];
/// Cardboard.
const CARD_T: f64 = 2.25;
/// The rulebooks lie flat on the boards and their frame. Roughly: the
/// player boards' length, and 25 mm wider.
const RULEBOOKS: [f64; 3] = [299.0, 215.0, 2.5];
/// Player boards, action board, round overview.
const BOARD_LAYERS: f64 = 8.0;
const BOARD_STACK_H: f64 = BOARD_LAYERS * CARD_T + 0.75;

// Trays

const UNIT: f64 = 11.0;
const TILE_T: f64 = 2.25;
const WALL: f64 = 1.2;
/// Corner posts of the open cardboard trays.
const POST_T: f64 = 2.0;
const FLOOR_T: f64 = 1.2;
/// The half trays.
const HALF_H: f64 = 26.2;
const SCOOP_MIN: f64 = 8.0;
const SCOOP_MAX: f64 = 15.0;
/// Say when a bin's tiles, as solid cardboard, fill more of it than this:
/// they're thrown in loose.
const MAX_FILL: f64 = 0.5;
/// Room round a cardboard stack in its well.
const STACK_CLEAR: f64 = 1.5;
/// Front to back, the buildings' and the strips' stacks get less.
const CARD_CLEAR_Y: f64 = 1.0;
/// Open trays' posts: each leg, past the corner.
const POST_L: f64 = 15.0;

fn t(x: u32, y: u32) -> [f64; 2] {
    [f64::from(x) * UNIT, f64::from(y) * UNIT]
}

// The layers over the special boards, all `ZONE_H` tall

/// The card trays, along the deck, over all.
const DECK_LEN: [f64; 3] = [52.5, 105.0, 52.5];
/// Across the cards, over all: sleeved, they're 72 long between the side
/// walls.
const DECK_ACROSS: f64 = 74.0;
const DECK_FLOOR: f64 = 1.0;
/// Sleeved cards stand this tall on the floor, a little proud of the tray.
const CARD_W: f64 = 46.0;
/// The card trays, in a row along the front, set the front strip's depth,
/// and their height (the cards stand a little proud of them) most of the
/// zone's.
const UP_H: f64 = DECK_FLOOR + CARD_W + 0.5;
const FRONT_Y: f64 = DECK_ACROSS;
const DECKS_X: f64 = DECK_LEN[0] + DECK_LEN[1] + DECK_LEN[2];
/// Behind the front strip.
const BACK_Y: f64 = INNER[1] - FRONT_Y;
/// The top two tiers at the back are half the card trays' height each.
const TIER_H: f64 = UP_H / 2.0;
/// Under the card trays, and under the big tiles: as tall as the setup
/// buildings' stack.
const SETUP_N: f64 = 6.0;
const BASE_H: f64 = FLOOR_T + SETUP_N * CARD_T;
const ZONE_H: f64 = BASE_H + UP_H;
/// The front strip's end, past the card trays.
const CORNER_X: f64 = INNER[0] - DECKS_X;

// The half trays: small, often-used tiles, one copy per end of the table,
// half counts. Food in front, equipment behind. Columns run roughly smallest
// to biggest tile, the U last, the same in every row, so food and equipment
// line up as an upgrade path. Tiles lie long side along x.

const HALF: [f64; 2] = [INNER[0], INNER[1] / 2.0];
const HALF_COLS: [f64; 7] = [28.0, 36.0, 32.0, 47.0, 37.0, 41.0, 37.0];
/// Food, then equipment.
const HALF_COUNTS: [[u32; 7]; 2] = [[18, 10, 10, 10, 9, 8, 12], [24, 15, 15, 10, 10, 9, 11]];
/// Each half tray is two pieces to fit the bed: a, the first `HALF_SPLIT`
/// columns, and b, the rest, with the money.
const HALF_SPLIT: usize = 4;

fn half_shapes() -> [(&'static str, [f64; 2], Icon); 7] {
    [
        ("1x2", t(2, 1), grid(2, 1)),
        ("1x3", t(3, 1), grid(3, 1)),
        ("2x2", t(2, 2), grid(2, 2)),
        ("1x4", t(4, 1), grid(4, 1)),
        ("2x3", t(3, 2), grid(3, 2)),
        ("3x3", t(3, 3), grid(3, 3)),
        ("U", t(3, 2), u_icon()),
    ]
}

fn half_rows(columns: std::ops::Range<usize>) -> Vec<Row> {
    let shapes = half_shapes();
    HALF_COUNTS
        .iter()
        .map(|counts| Row {
            depth: None,
            bins: columns
                .clone()
                .map(|i| {
                    let (name, tile, icon) = &shapes[i];
                    Bin::new(name, Some(HALF_COLS[i]), *tile).of(counts[i], icon.clone())
                })
                .collect(),
        })
        .collect()
}

fn tray_x(cols: &[f64]) -> f64 {
    cols.iter().sum::<f64>() + (cols.len() + 1) as f64 * WALL
}

fn half_a() -> Tray {
    Tray {
        back: true,
        ..Tray::new(
            "half a",
            [tray_x(&HALF_COLS[..HALF_SPLIT]), HALF[1]],
            HALF_H,
            half_rows(0..HALF_SPLIT),
        )
    }
}

fn half_b_x() -> f64 {
    HALF[0] - half_a().x
}

/// Every scoop the biggest, as the tile bins' are anyway: the 2x2 money's
/// would be less, for the room its tiles leave.
fn half_b_tiles() -> Tray {
    Tray {
        scoop: Some(SCOOP_MAX),
        back: true,
        ..Tray::new(
            "half b",
            [tray_x(&HALF_COLS[HALF_SPLIT..]), HALF[1]],
            HALF_H,
            half_rows(HALF_SPLIT..HALF_COLS.len()),
        )
    }
}

/// Money, in its own column at the end of each half tray, smallest in
/// front: it shares the tile bins' last wall.
fn money_x0() -> f64 {
    half_b_tiles().x - WALL
}

fn money() -> Tray {
    let row = |name: &str, c: u32, r: u32, count: u32| Row {
        depth: None,
        bins: vec![Bin::new(name, None, t(c, r)).of(count, coin(c, r))],
    };
    Tray {
        scoop: Some(SCOOP_MAX),
        back: true,
        ..Tray::new(
            "money",
            [half_b_x() - money_x0(), HALF[1]],
            HALF_H,
            vec![
                row("1x1", 1, 1, 40),
                row("1x2", 2, 1, 16),
                row("2x2", 2, 2, 9),
            ],
        )
    }
}

// Big tiles and animals: one shared copy, full counts. Animals in front,
// equipment behind. Each bin is one tile wide, with `big_clear` to spare,
// and scooped front and back. The 2-wide tiles stand on edge, long side
// down, leaning, in a stack running front to back. The 3x4 are too tall for
// that: they lie flat, in two stacks, one behind the other, filling their
// bins, so those are scooped at the front only: the back stack lies flat
// against the square back wall, and the front one, the shorter, up the
// scoop.
// The islands' tray is in the square stack beside it, square, as they are,
// and as deep as the back of the box; the big tiles take the rest of its
// length, which is where `big_clear` comes from.
const ISLANDS_SIZE: [f64; 2] = [BACK_Y, BACK_Y];
const BIG_SIZE: [f64; 2] = [INNER[0] - ISLANDS_SIZE[0], BACK_Y];
const BIG_CLEAR: f64 = (BIG_SIZE[0] - 4.0 * WALL - 13.0 * UNIT) / 3.0;
/// Each kind: its cells, and its stacks deep, 0 on edge.
const BIG_KINDS: [(&str, [u32; 2], u32); 3] =
    [("2x4", [4, 2], 0), ("3x4", [4, 3], 2), ("2x5", [5, 2], 0)];
const BIG_COUNTS: [(&str, [u32; 3]); 2] = [("A", [18, 15, 21]), ("E", [20, 15, 14])];

fn big() -> Tray {
    let rows = BIG_COUNTS
        .iter()
        .map(|(p, counts)| Row {
            depth: None,
            bins: BIG_KINDS
                .iter()
                .zip(counts)
                .map(|(&(kind, [c, r], deep), &n)| {
                    let tile = t(c, r);
                    // What lies on its floor: every flat stack.
                    let lying = [tile[0], tile[1] * f64::from(deep.max(1))];
                    Bin {
                        front_only: deep > 0,
                        ..Bin::new(&format!("{p}{kind}"), Some(tile[0] + BIG_CLEAR), lying)
                            .of(n, grid(c, r))
                    }
                })
                .collect(),
        })
        .collect();
    Tray {
        scoop: Some(SCOOP_MAX),
        back: true,
        loose: false,
        ..Tray::new("big", BIG_SIZE, TIER_H, rows)
    }
}

// Boats, which the misc bin is behind.
const BOAT_L: f64 = 46.0;
const BOAT_CLEAR: f64 = 1.0;
const BOATS_MOST: f64 = 12.0;
/// Just tall enough for the tallest stack.
const BOAT_H: f64 = FLOOR_T + BOATS_MOST * TILE_T;
/// As long as the front strip's end.
const BOAT_SIZE: [f64; 2] = [CORNER_X, BOAT_L + BOAT_CLEAR + 2.0 * WALL];

/// Behind the boats, a bin for the moose (35 x 30 x 11), the d8 and d12, and
/// the cube: all setup-only. The d12 is 22 across and 18.8 tall, and the bin
/// no wider than the boats leave: so thinner walls, and less of a chamfer
/// each side of their top, to leave a rim between the two.
const MISC_SIZE: [f64; 2] = [CORNER_X, FRONT_Y - BOAT_SIZE[1]];

fn misc() -> Tray {
    let rows = vec![Row {
        depth: None,
        bins: vec![Bin::new("misc", None, [16.0, 16.0])],
    }];
    Tray {
        sides: true,
        wall: 0.8,
        rim: 0.2,
        top: 0.2,
        ..Tray::new("misc", MISC_SIZE, BOAT_H, rows)
    }
}

/// The VP tray, over the boats, and the spacer beside it.
const VP_SIZE: [f64; 2] = [72.5, FRONT_Y];
const VP_H: f64 = ZONE_H - BOAT_H;
const SPACER_SIZE: [f64; 2] = [CORNER_X - VP_SIZE[0], FRONT_Y];

// The wooden goods and the vikings share the rectangle beside the square
// stack, under the big tiles: as tall as the setup buildings and the islands
// together.
const DEEP_H: f64 = BASE_H + TIER_H;
/// Their walls, thicker than the usual, as they're that much taller.
const DEEP_WALL: f64 = 1.6;

/// Vikings: one tray beside the square stack, a bin per player color, in a
/// row front to back, each scooped up its short ends, as the wood's are.
const VIKINGS_SIZE: [f64; 2] = [72.0, BACK_Y];
const VIKING_SCOOP: f64 = 15.0;

fn vikings() -> Tray {
    let rows = (1..=4)
        .map(|i| Row {
            depth: None,
            bins: vec![Bin::new(&format!("viking {i}"), None, [21.0, 13.0])],
        })
        .collect();
    Tray {
        scoop: Some(VIKING_SCOOP),
        sides: true,
        wall: DEEP_WALL,
        ..Tray::new("vikings", VIKINGS_SIZE, DEEP_H, rows)
    }
}

/// The wooden goods: a bin each, front to back, beside the vikings, at the
/// end of the box, scooped up their long sides. Ore and stone are as deep as
/// each other; wood has the rest.
const WOOD_BIN: f64 = 40.0;

fn wood() -> Tray {
    let row = |depth: Option<f64>, name: &str, tile: [f64; 2]| Row {
        depth,
        bins: vec![Bin::new(name, None, tile)],
    };
    let size = [INNER[0] - ISLANDS_SIZE[0] - VIKINGS_SIZE[0], BACK_Y];
    let rows = vec![
        row(Some(WOOD_BIN), "ore", [11.0, 11.0]),
        row(Some(WOOD_BIN), "stone", [13.0, 20.0]),
        row(None, "wood", [14.0, 21.0]),
    ];
    Tray {
        sides: true,
        wall: DEEP_WALL,
        ..Tray::new("wood", size, DEEP_H, rows)
    }
}

/// The setup buildings, 6 of them, in one stack, in an open tray.
const BUILDING: [f64; 2] = [139.0, 54.5];
const SETUP_BLD: [f64; 2] = [BACK_Y, BUILDING[1] + CARD_CLEAR_Y + 2.0 * POST_T];
/// They run along the square stack, which only just fits them: so the tray
/// is as long as the square, with thinner posts at the ends.
const SETUP_POST_X: f64 = WALL;
/// The riser fills the gap behind the setup buildings' tray, as long as it
/// is, for the islands to sit on.
const RISER_SIZE: [f64; 2] = [SETUP_BLD[0], BACK_Y - SETUP_BLD[1]];

// The islands' tray is a tier tall, standing on the setup buildings and the
// riser: what the islands don't need of that is floor, and the tray, big
// and open and lifted out full, is the stiffer for it.
const ISLAND: f64 = 129.0;
const ISLAND_N: f64 = 8.0;
const ISLANDS_H: f64 = TIER_H;
const ISLANDS_FLOOR: f64 = ISLANDS_H - ISLAND_N * CARD_T;
/// What's left of the square stack's length for the setup buildings' stack.
const SETUP_CLEAR_X: f64 = BACK_Y - BUILDING[0] - 2.0 * SETUP_POST_X;

const _: () = {
    assert!(
        ISLANDS_FLOOR >= FLOOR_T,
        "the islands' tray is too low for its stack"
    );
    assert!(
        ISLANDS_SIZE[0] >= ISLAND + STACK_CLEAR + 2.0 * POST_T,
        "the islands don't fit beside the big tiles"
    );
    assert!(
        SETUP_CLEAR_X >= 1.0,
        "the setup buildings don't fit the square stack"
    );
};

/// One stack, beside the big tiles, over the vikings.
fn islands_tray(draw: &Draw) -> Result<Solid, Failed> {
    let well = [ISLAND + STACK_CLEAR; 2];
    let at = [0, 1].map(|k| (ISLANDS_SIZE[k] - well[k]) / 2.0);
    open_tray(
        draw,
        ISLANDS_SIZE,
        ISLANDS_H,
        ISLANDS_FLOOR,
        at,
        well,
        [STACK_CLEAR; 2],
    )
}

fn setup_buildings_tray(draw: &Draw) -> Result<Solid, Failed> {
    let well = [BUILDING[0] + SETUP_CLEAR_X, BUILDING[1] + CARD_CLEAR_Y];
    open_tray(
        draw,
        SETUP_BLD,
        BASE_H,
        BASE_H - SETUP_N * CARD_T,
        [SETUP_POST_X, POST_T],
        well,
        [SETUP_CLEAR_X, CARD_CLEAR_Y],
    )
}

/// The special tiles' boards: floor under the drops, where a tile's end
/// tips down; the rest of the board is thicker.
const SPECIAL_FLOOR: f64 = 0.8;
/// How far a pocket's floor drops under the ends of its tile.
const TILT_D: f64 = 2.2;
/// Their height: that floor, the drop, and the tile, which sits flush.
const SPECIAL_H: f64 = SPECIAL_FLOOR + TILT_D + TILE_T;

/// The other boards: the round overview, and the action board's layers'
/// widths, the last the biggest.
const OVERVIEW: [f64; 2] = [224.0, 96.0];
const ACTION_WIDTHS: [f64; 3] = [134.0, 162.0, ACTION_BOARD[1]];

/// All of it, and the lid can close.
const TOTAL_H: f64 = RULEBOOKS[2] + BOARD_STACK_H + HALF_H + SPECIAL_H + ZONE_H;
const _: () = assert!(TOTAL_H <= BOX[2], "the insert is too tall for its box");

/// Its colors: of what comes out in play, of what only comes out to set
/// up, and of the icons.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    pub game: String,
    pub setup: String,
    pub icons: String,
    /// The special boards' pocket floors'.
    pub pocket_floor: String,
    /// The forge board's icon's jaws and rock: its handles are the icons'.
    pub forge: String,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            game: "lightsteelblue".into(),
            setup: "tan".into(),
            icons: "black".into(),
            pocket_floor: "darkslategray".into(),
            forge: "darkorange".into(),
        }
    }
}

// The trays

/// A tray and its icons, as two pieces of one thing.
fn with_icons(group: &str, body: Solid, icons: Solid, colors: &Params) -> Vec<Piece> {
    vec![
        Piece::builder()
            .solid(body)
            .name(format!("{group} tray"))
            .color(&colors.game)
            .parent(group)
            .build(),
        Piece::builder()
            .solid(icons)
            .name(format!("{group} icons"))
            .color(&colors.icons)
            .parent(group)
            .several(true)
            .build(),
    ]
}

fn half_a_pieces(draw: &Draw, colors: &Params) -> Result<Vec<Piece>, Failed> {
    let tray = half_a();
    Ok(with_icons(
        "half a",
        tray.body(draw)?,
        tray.inlays(draw)?,
        colors,
    ))
}

/// A single column's bin's icon, in the face of the wall ahead of it (the
/// back of the bin in front), over the scoop: what to cut, which runs on
/// out into the bin in front, and the inlay, which is `ICON_D` deep from the
/// scoop's face. The tray's corner is at `at`.
fn icon_in_wall(draw: &Draw, tray: &Tray, row: usize, at: DVec2) -> Result<[Solid; 2], Failed> {
    let bins = tray.bins();
    let (behind, front) = (&bins[row], &bins[row - 1]);
    let icon = behind.bin.icon.as_ref().ok_or(Failed {
        doing: "icon",
        why: format!("{} has none", behind.bin.name),
    })?;
    let (corner, w, d) = (at + front.at, front.size.x, front.size.y);
    let s = tray.scoop_for(d, 0.0);
    let hollow = |by: f64| well(draw, corner + dvec2(0.0, by), w, d, FLOOR_T, tray.h, s, s);
    let shape = icon
        .sketch()?
        .moved(dvec2(corner.x + w / 2.0, icon.z(tray.h)));
    let prism = into_front(draw, &shape, corner.y + d - s - 1.0, s + 2.0 + ICON_D, 0.0)?;
    let cut = prism.common(&hollow(ICON_D)?)?;
    let inlay = cut.cut(&hollow(0.0)?)?;
    Ok([cut, inlay])
}

/// The tile bins, and the money's column beside them, sharing a wall. Each
/// money bin behind the front one has its icon too, inlaid in the wall in
/// front of it, to read from the front like the outside ones.
fn half_b_pieces(draw: &Draw, colors: &Params) -> Result<Vec<Piece>, Failed> {
    let (tiles, cash) = (half_b_tiles(), money());
    let at = dvec2(money_x0(), 0.0);
    let mut front = tiles.icons(0.0)?;
    front.extend(cash.icons(at.x)?);
    let mut cuts = tiles.cuts(draw, DVec2::ZERO)?;
    cuts.extend(cash.cuts(draw, at)?);
    cuts.extend(icon_cuts(draw, &front)?);
    let mut icons = vec![inlays(draw, &front)?];
    for row in 1..cash.rows.len() {
        let [cut, inlay] = icon_in_wall(draw, &cash, row, at)?;
        cuts.push(cut);
        icons.push(inlay);
    }
    let body = carve(
        block(draw, half_b_x(), HALF[1], HALF_H, CHAMFER_OUT)?,
        &cuts,
    )?;
    Ok(with_icons("half b", body, draw.fuse(&icons)?, colors))
}

fn big_pieces(draw: &Draw, colors: &Params) -> Result<Vec<Piece>, Failed> {
    let tray = big();
    Ok(with_icons(
        "big",
        tray.body(draw)?,
        tray.inlays(draw)?,
        colors,
    ))
}

fn special_piece(solid: Solid, name: &str, color: &str, group: &str) -> Piece {
    Piece::builder()
        .solid(solid)
        .name(name)
        .color(color)
        .parent(group)
        .build()
}

fn special_forge_pieces(draw: &Draw, colors: &Params) -> Result<Vec<Piece>, Failed> {
    let [body, floors, handles, jaws] = special_forge(draw)?;
    let group = "forge board";
    let mut floors = special_piece(floors, "forge pocket floors", &colors.pocket_floor, group);
    floors.several = true;
    Ok(vec![
        special_piece(body, "forge board panel", &colors.game, group),
        floors,
        special_piece(handles, "tongs' handles", &colors.icons, group),
        special_piece(jaws, "tongs' jaws and rock", &colors.forge, group),
    ])
}

fn special_others_pieces(draw: &Draw, colors: &Params) -> Result<Vec<Piece>, Failed> {
    let [body, floors] = special_others(draw)?;
    let group = "others board";
    let mut floors = special_piece(floors, "others pocket floors", &colors.pocket_floor, group);
    floors.several = true;
    Ok(vec![
        special_piece(body, "others board panel", &colors.game, group),
        floors,
    ])
}

// Where each object sits in the box, from the box's corner, bottom up: 1,
// the boards, in their frame, and the rulebooks on them; 2, the half trays,
// one behind the other; 3, the special boards; 4 to 6, the columns' bottom,
// middle and top trays.

fn corner() -> Placement {
    Placement::moved(dvec3(BOX_CLEAR / 2.0, BOX_CLEAR / 2.0, 0.0))
}

fn halves_at() -> Placement {
    corner() * Placement::moved((BOARD_STACK_H + RULEBOOKS[2]) * DVec3::Z)
}

/// Turned half round: the forge board at the right, its icon at the back.
fn special_at() -> Placement {
    corner()
        * Placement::moved(dvec3(
            INNER[0],
            INNER[1],
            BOARD_STACK_H + RULEBOOKS[2] + HALF_H,
        ))
        * Placement::turned(DVec3::Z, 180.0)
}

fn base() -> Placement {
    corner() * Placement::moved((BOARD_STACK_H + RULEBOOKS[2] + HALF_H + SPECIAL_H) * DVec3::Z)
}

fn back() -> Placement {
    base() * Placement::moved(FRONT_Y * DVec3::Y)
}

/// The open trays' floors are thick, and only thin posts go on above them:
/// where a floor's solid top layers end, they push a ridge out into the
/// posts. Less so with the outside wall drawn first. No shape avoids it: the
/// posts stand on a floor's top however thick the floor is, and thick posts
/// would crowd the stacks.
fn open_tray_settings() -> OrcaSettings {
    OrcaSettings::builder()
        .wall_sequence(WallSequence::OuterInner)
        .build()
}

/// Over the square stack, at the back.
fn upper() -> Placement {
    back() * Placement::moved((BASE_H + TIER_H) * DVec3::Z)
}

/// The buildings' tray: turned, its low side at the end of the box.
fn bld_at() -> Placement {
    upper() * Placement::moved(BACK_Y * DVec3::Y) * Placement::turned(DVec3::Z, -90.0)
}

/// The boards, bottom to top, one `CARD_T` layer each, within the box.
/// Smallest at the bottom, the player boards, the biggest, on top: so the
/// frame can be thick round the small ones, under the player boards' edges.
fn board_stack(draw: &Draw) -> Result<Vec<Piece>, Failed> {
    let mut layers = vec![(OVERVIEW, "round overview".to_string(), "wheat")];
    for (i, w) in ACTION_WIDTHS.into_iter().enumerate() {
        layers.push((
            [ACTION_BOARD[0], w],
            format!("action board {}", i + 1),
            "tan",
        ));
    }
    for i in 1..=4 {
        layers.push((PLAYER_BOARD, format!("player board {i}"), "burlywood"));
    }
    let mut out = Vec::new();
    for (i, ([x, y], name, color)) in layers.into_iter().enumerate() {
        let (x0, y0) = ((BOX[0] - x) / 2.0, (BOX[1] - y) / 2.0);
        let z = i as f64 * CARD_T;
        let board = draw.block(dvec3(x0, y0, z), dvec3(x0 + x, y0 + y, z + CARD_T - 0.1))?;
        out.push(
            Piece::builder()
                .solid(board)
                .name(name)
                .color(color)
                .build(),
        );
    }
    Ok(out)
}

/// The insert in the box, with the boards and the rulebooks. Each thing of
/// several pieces is a group, and nothing groups those: the objects printed
/// twice twice, the second half trays behind the first, and the second
/// frame half the first turned half round the box's middle.
fn assembly(
    draw: &Draw,
    objects: &BTreeMap<String, Vec<Piece>>,
    names: &[String],
) -> Result<Vec<Piece>, Failed> {
    // Another of them: moved by `by` in the box, they and their group named
    // with `suffix`.
    let again = |name: &str, by: Placement, suffix: &str| -> Vec<Piece> {
        let mut pieces = objects[name].clone();
        for piece in &mut pieces {
            piece.at = by * piece.at;
            piece.name += suffix;
            if !piece.parent.is_empty() {
                piece.parent += suffix;
            }
        }
        pieces
    };
    let middle = dvec3(BOX[0] / 2.0, BOX[1] / 2.0, 0.0);
    let turned =
        Placement::moved(middle) * Placement::turned(DVec3::Z, 180.0) * Placement::moved(-middle);
    let behind = Placement::moved(HALF[1] * DVec3::Y);
    let (x0, y0) = ((BOX[0] - RULEBOOKS[0]) / 2.0, (BOX[1] - RULEBOOKS[1]) / 2.0);
    let z = BOARD_STACK_H;
    let books = draw.block(
        dvec3(x0, y0, z),
        dvec3(x0 + RULEBOOKS[0], y0 + RULEBOOKS[1], z + RULEBOOKS[2]),
    )?;
    let mut all = again("frame_half", Placement::IDENTITY, " 1");
    all.extend(again("frame_half", turned, " 2"));
    all.extend(board_stack(draw)?);
    all.push(
        Piece::builder()
            .solid(books)
            .name("rulebooks")
            .color("ivory")
            .build(),
    );
    for (by, suffix) in [(Placement::IDENTITY, " 1"), (behind, " 2")] {
        all.extend(again("half_a", by, suffix));
        all.extend(again("half_b", by, suffix));
    }
    for name in names {
        if ["frame_half", "half_a", "half_b"].contains(&name.as_str()) {
            continue;
        }
        for piece in &objects[name] {
            let mut piece = piece.clone();
            // The cap is glued on: one thing with its tray.
            if name.starts_with("buildings") {
                piece.parent = "buildings tray".into();
            }
            all.push(piece);
        }
    }
    Ok(all)
}

type Pieces = fn(&Draw, &Params) -> Result<Vec<Piece>, Failed>;
type Body = fn(&Draw) -> Result<Solid, Failed>;

pub struct FeastForOdin;

impl Project for FeastForOdin {
    type Params = Params;

    fn name(&self) -> &'static str {
        "feast-for-odin"
    }

    fn description(&self) -> &'static str {
        "An insert for the whole box of A Feast for Odin and The Norwegians"
    }

    fn design(&self, params: &Params, printer: &Printer) -> Result<Design, Invalid> {
        let colors = Rc::new(params.clone());
        let wrong = |why: String| Invalid {
            field: String::new(),
            why,
        };
        let bld_size = Buildings::new().size();
        let failed = |failed: Failed| wrong(failed.to_string());
        let forge_size = special::forge_size().map_err(failed)?;
        let others_size = special::others_size().map_err(failed)?;
        for (name, size) in [
            ("half a", [half_a().x, HALF[1]]),
            ("half b", [half_b_x(), HALF[1]]),
            ("big", BIG_SIZE),
            ("wood", [wood().x, wood().y]),
            ("vikings", VIKINGS_SIZE),
            ("misc", MISC_SIZE),
            ("boats", BOAT_SIZE),
            ("vp", VP_SIZE),
            ("strips", STRIPS_SIZE),
            ("islands", ISLANDS_SIZE),
            ("setup buildings", SETUP_BLD),
            ("buildings", [bld_size[0], bld_size[1]]),
            ("special forge", forge_size),
            ("special others", others_size),
            ("riser", RISER_SIZE),
            ("spacer", SPACER_SIZE),
            ("frame half", FRAME_HALF_SIZE),
        ] {
            if size[0].max(size[1]) > printer.bed.x.min(printer.bed.y) {
                return Err(wrong(format!("{name} is too big for the bed: {size:?}")));
            }
        }
        let bld = Buildings::new();
        bld.check().map_err(wrong)?;
        let filled = big();
        if (filled.rows[0]
            .bins
            .iter()
            .filter_map(|b| b.width)
            .sum::<f64>()
            + 4.0 * WALL
            - filled.x)
            .abs()
            >= 0.01
        {
            return Err(wrong("the big tiles' columns don't fill their tray".into()));
        }
        // Their stacks: on edge, front to back, or flat, on the floor.
        for b in filled.bins() {
            let (_, [c, r], deep) = BIG_KINDS
                .iter()
                .find(|k| b.bin.name.ends_with(k.0))
                .expect("each bin is of a kind");
            let (tile, count) = (t(*c, *r), f64::from(b.bin.count));
            let fits = if *deep > 0 {
                (count / f64::from(*deep)).ceil() * TILE_T <= filled.h - FLOOR_T
                    && tile[1] * f64::from(*deep) <= b.size.y
            } else {
                count * TILE_T <= b.size.y
            };
            if !fits {
                return Err(wrong(format!("{}'s stack doesn't fit", b.bin.name)));
            }
        }
        // A tray says which of its bins would be packed tight.
        let said = |description: &str, trays: &[Tray]| {
            let tight: Vec<String> = trays.iter().flat_map(Tray::tight).collect();
            if tight.is_empty() {
                description.to_string()
            } else {
                format!("{description}. Tight: {}", tight.join(", "))
            }
        };
        let object =
            |name: &str, description: String, count: u32, draw: Box<crate::DrawFn>| Object {
                name: name.into(),
                description,
                draw,
                count,
                settings: OrcaSettings::default(),
                tuning: Vec::new(),
                skip_audit: Vec::new(),
            };
        // What `draw` draws, sitting `at` in the box, printed as drawn.
        let placed = |draw: Pieces, at: Placement| -> Box<crate::DrawFn> {
            let colors = colors.clone();
            Box::new(move |with| {
                let mut pieces = draw(with, &colors)?;
                for piece in &mut pieces {
                    piece.at = at;
                }
                Ok(pieces)
            })
        };
        let single =
            |draw: Body, name: &'static str, color: &str, at: Placement| -> Box<crate::DrawFn> {
                let color = color.to_string();
                Box::new(move |with| {
                    Ok(vec![
                        Piece::builder()
                            .solid(draw(with)?)
                            .name(name)
                            .color(&color)
                            .at(at)
                            .build(),
                    ])
                })
            };
        let (game, setup) = (&params.game, &params.setup);
        let beside = |x: f64, y: f64, z: f64| Placement::moved(dvec3(x, y, z));
        // Turned, each deck running along x, its front at the high end.
        let deck = |i: usize, name: &str, description: &str, piece: &'static str, color: &str| {
            let length = DECK_LEN[i];
            let end: f64 = DECK_LEN[..=i].iter().sum();
            let at = base() * beside(end, 0.0, BASE_H) * Placement::turned(DVec3::Z, 90.0);
            let color = color.to_string();
            object(
                name,
                description.into(),
                1,
                Box::new(move |draw| {
                    Ok(vec![
                        Piece::builder()
                            .solid(deck_tray(draw, length)?)
                            .name(piece)
                            .color(&color)
                            .at(at)
                            .build(),
                    ])
                }),
            )
        };
        // Its cells' rims, which only the outside's chamfer.
        let cells = || {
            vec![
                Skip::on_top("Its cells' rims"),
                Skip::on_bottom("Its cells' rims"),
            ]
        };
        let objects = vec![
            object(
                "half_a",
                said("Half a tray of goods tiles", &[half_a()]),
                2,
                placed(half_a_pieces, halves_at()),
            ),
            object(
                "half_b",
                said(
                    "The rest of a half tray, and its money",
                    &[half_b_tiles(), money()],
                ),
                2,
                placed(half_b_pieces, halves_at() * beside(half_a().x, 0.0, 0.0)),
            ),
            object(
                "big",
                said("Big tiles and animals", &[big()]),
                1,
                placed(big_pieces, back() * beside(ISLANDS_SIZE[0], 0.0, DEEP_H)),
            ),
            object(
                "boats",
                "The boat market".into(),
                1,
                single(boat_tray, "boats", game, base() * beside(DECKS_X, 0.0, 0.0)),
            ),
            object(
                "vp",
                "VP and penalty tokens, and the 2x5 money".into(),
                1,
                single(vp_tray, "vp", game, base() * beside(DECKS_X, 0.0, BOAT_H)),
            ),
            object(
                "strips",
                "The mountain strips".into(),
                1,
                single(strips_tray, "strips", setup, base()),
            ),
            Object {
                settings: open_tray_settings(),
                ..object(
                    "islands",
                    "The islands, open".into(),
                    1,
                    single(
                        islands_tray,
                        "islands",
                        setup,
                        back() * beside(0.0, 0.0, BASE_H),
                    ),
                )
            },
            Object {
                settings: open_tray_settings(),
                ..object(
                    "setup_buildings",
                    "The setup buildings, open".into(),
                    1,
                    single(setup_buildings_tray, "setup buildings", setup, back()),
                )
            },
            object(
                "buildings",
                "The in-game buildings, standing on an end wall".into(),
                1,
                Box::new({
                    let color = game.clone();
                    move |draw| {
                        Ok(vec![
                            Piece::builder()
                                .solid(Buildings::new().tray(draw)?)
                                .name("buildings")
                                .color(&color)
                                .at(bld_at())
                                // Standing on its end wall.
                                .place(Placement::turned(DVec3::Y, -90.0))
                                .build(),
                        ])
                    }
                }),
            ),
            Object {
                // In the box it's turned, its outside face at the low
                // end of y: the ribs end 2 to 3 mm from its inside one.
                skip_audit: vec![Skip::new(
                    "The crush ribs' ends, cut on a slope to lead them in",
                    |finding, bounds| {
                        let from = finding.at.y - bounds[0].y - buildings::END_T;
                        finding.kind == Kind::Sharp && (1.9..3.1).contains(&from)
                    },
                )],
                ..object(
                    "buildings_cap",
                    "The buildings tray's other end wall, glued on".into(),
                    1,
                    Box::new({
                        let color = game.clone();
                        move |draw| {
                            let down = Placement::moved(buildings::LENGTH * DVec3::Z)
                                * Placement::turned(DVec3::Y, 90.0);
                            Ok(vec![
                                Piece::builder()
                                    .solid(Buildings::new().cap(draw)?)
                                    .name("cap")
                                    .color(&color)
                                    .at(bld_at())
                                    // On its outside face.
                                    .place(down)
                                    .build(),
                            ])
                        }
                    }),
                )
            },
            object(
                "special_forge",
                "The forge's special tiles".into(),
                1,
                placed(special_forge_pieces, special_at()),
            ),
            object(
                "special_others",
                "The other special tiles".into(),
                1,
                placed(
                    special_others_pieces,
                    special_at() * beside(forge_size[0], 0.0, 0.0),
                ),
            ),
            deck(
                0,
                "deck_setup",
                "The setup occupation cards",
                "setup occupations tray",
                setup,
            ),
            deck(
                1,
                "deck_occupations",
                "The in-game occupation cards",
                "occupations tray",
                game,
            ),
            deck(2, "deck_weapons", "The weapon cards", "weapons tray", game),
            object(
                "vikings",
                said("The vikings", &[vikings()]),
                1,
                single(
                    |draw| vikings().body(draw),
                    "vikings",
                    setup,
                    back() * beside(ISLANDS_SIZE[0], 0.0, 0.0),
                ),
            ),
            object(
                "wood",
                said("Ore, stone and wood", &[wood()]),
                1,
                single(
                    |draw| wood().body(draw),
                    "wood",
                    game,
                    back() * beside(ISLANDS_SIZE[0] + VIKINGS_SIZE[0], 0.0, 0.0),
                ),
            ),
            object(
                "misc",
                said("The moose, the dice and the cube", &[misc()]),
                1,
                single(
                    |draw| misc().body(draw),
                    "misc",
                    setup,
                    base() * beside(DECKS_X, BOAT_SIZE[1], 0.0),
                ),
            ),
            Object {
                skip_audit: cells(),
                ..object(
                    "riser",
                    "Under the islands, behind the setup buildings".into(),
                    1,
                    single(
                        |draw| honeycomb(draw, RISER_SIZE, BASE_H, false),
                        "riser",
                        setup,
                        back() * beside(0.0, SETUP_BLD[1], 0.0),
                    ),
                )
            },
            Object {
                skip_audit: cells(),
                ..object(
                    "spacer",
                    "Beside the VP tray".into(),
                    1,
                    // Narrow, so its cells are turned: their walls
                    // cross it.
                    single(
                        |draw| honeycomb(draw, SPACER_SIZE, VP_H, true),
                        "spacer",
                        setup,
                        base() * beside(DECKS_X + VP_SIZE[0], 0.0, BOAT_H),
                    ),
                )
            },
            object(
                "frame_half",
                "Round the boards".into(),
                2,
                single(frame_half, "frame half", setup, corner()),
            ),
        ];
        let names: Vec<String> = objects.iter().map(|object| object.name.clone()).collect();
        Ok(Design {
            objects,
            views: vec![View {
                name: "assembly".into(),
                description: "In the box".into(),
                uses: names.iter().map(|name| name.to_string()).collect(),
                arrange: Box::new(move |draw, objects| assembly(draw, objects, &names)),
            }],
            // A line per set of filaments.
            plates: [
                &["frame_half"][..],
                &["half_a", "half_b", "big"],
                &[
                    "setup_buildings",
                    "misc",
                    "strips",
                    "riser",
                    "spacer",
                    "deck_setup",
                    "islands",
                    "vikings",
                ],
                &["special_forge", "special_others"],
                &[
                    "buildings",
                    "buildings_cap",
                    "wood",
                    "boats",
                    "vp",
                    "deck_occupations",
                    "deck_weapons",
                ],
            ]
            .map(|plate| plate.iter().map(|name| name.to_string()).collect())
            .to_vec(),
            // Across a slot cut down to the bed Orca travels without
            // retracting, after infill and inner walls, and leaves a thread
            // each time. The pinch slots go down that far to reach the
            // bottom of a stack.
            settings: OrcaSettings::builder()
                .reduce_infill_retraction(false)
                .build(),
            ..Design::default()
        })
    }
}
