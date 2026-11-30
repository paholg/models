//! A table sign: "Play Music", a QR code with a note in its middle, and its
//! address, inlaid flush in a panel. It stands in two feet, which slot onto
//! its bottom edge, and pack into pockets in its back, held there by
//! magnets: three of 5 x 1 mm glued into each foot, and one over each of
//! them in its pocket's floor, each in a hole with crush ribs. Or it hangs,
//! feet packed, by a keyhole in its back, on a screw's head.
//!
//! The panel prints face down, its pockets and keyhole open to the top, the
//! feet flat beside it, a left and a right.
//!
//! x is right and y is up, as it reads; z is out of the face, the back at
//! z = 0.
//!
//! The view "assembly" is how it stands on a table.

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Failed, FontStyle, Invalid, Object, OrcaSettings, Outline, Piece, Placement,
    Plane, Printer, Profile, Region, Segment, Solid, Typed, View, svg, text_on_line,
};

// Panel

const W: f64 = 100.0;
/// Panel thickness: the feet's pockets, the magnets over them, and a skin.
const T: f64 = 6.2;
const CORNER_R: f64 = 4.0;
const EDGE_CHAMFER: f64 = 0.8;
/// Panel edge to the text, at the top and bottom.
const MARGIN: f64 = 9.0;

// Face

/// How deep the inlay goes into the panel.
const INLAY_D: f64 = 0.6;
/// One square of the code.
const MODULE_W: f64 = 2.4;
/// Clear panel around the code, in squares. Scanners want four.
const QUIET: f64 = 4.0;
/// The squares cleared from the code's middle, and the note's size in them.
const CLEAR_N: usize = 9;
const NOTE_N: f64 = 7.0;
const FONT: &str = "TeX Gyre Schola";
/// Text sizes are about a capital's height, as OpenSCAD has them, which the
/// sign was laid out in: the font's em is the size / 0.72.
const TITLE: &str = "Play Music";
const TITLE_SIZE: f64 = 10.4;
const URL: &str = "https://party.paholg.com";
const URL_SIZE: f64 = 4.5;
/// Nicu Buculei's, from Open Clip Art, in the public domain:
/// https://commons.wikimedia.org/wiki/File:Music_note.svg
const NOTE: &str = include_str!("../../../../home/party/note.svg");

// Feet

/// Each foot's place on the bottom edge, from the panel's center, standing.
const FEET_X: f64 = 30.0;
const FOOT_T: f64 = 3.2;
/// How far back the sign leans.
const LEAN: f64 = 15.0;
/// The foot on the table, ahead of the panel's face and behind it.
const FOOT_FRONT: f64 = 12.0;
const FOOT_BACK: f64 = 45.0;
/// Under the panel's edge.
const BASE_T: f64 = 3.0;
/// How far up the panel's back the foot goes, and up its face: the address
/// starts at `MARGIN`.
const BACK_H: f64 = 32.0;
const JAW_H: f64 = 6.5;
/// The front jaw's thickness, and the width of the bars the rest is made of.
const JAW_W: f64 = 5.0;
const BAR: f64 = 5.0;
/// The slot, over the panel's thickness, and how far the bumps on each of
/// its walls stand in: twice that, less the first, is what holds the panel.
const SLOT_CLEAR: f64 = 0.3;
const GRIP: f64 = 0.2;

// Magnets

const MAGNET_D: f64 = 5.0;
const MAGNET_H: f64 = 1.0;
/// Room for glue: around the magnet, and under it.
const MAGNET_GAP: f64 = 0.15;
const MAGNET_DEEP: f64 = 0.2;
/// Crush ribs down each hole's wall, and how far into the magnet they reach.
const MAGNET_RIBS: u32 = 4;
const MAGNET_RIB_W: f64 = 0.8;
const MAGNET_RIB_PRESS: f64 = 0.1;
/// Foot around its magnet.
const MAGNET_WALL: f64 = 1.35;
/// How much deeper the pockets' holes are: the magnets that far apart, for a
/// foot to come out by a finger.
const MAGNET_SINK: f64 = 0.4;
/// Their places along the foot's base, from the panel's face, and up its
/// back, from the slot's floor.
const MAGNET_BASE: [f64; 2] = [20.0, 34.0];
const MAGNET_UP: [f64; 1] = [18.0];

// Pockets

/// Around a stowed foot, and how far under the panel's back it lies.
const GAP: f64 = 0.3;
const TOP_GAP: f64 = 0.2;
/// The pockets' bottom, from the panel's, and the wall between the two.
const STOW_Y: f64 = 24.0;
const STOW_WALL: f64 = 6.0;
/// The scoop for a finger, and how far past the feet's heels its middle is.
const FINGER_R: f64 = 8.0;
const FINGER_UP: f64 = 2.0;
/// How far short of the heels' ends the wall between the pockets stops, for
/// a finger to reach both heels.
const WALL_BACK: f64 = 12.0;
/// Off the feet's edges, top and bottom, and the mouths of what's cut in the
/// panel's back.
const BED_CHAMFER: f64 = 0.4;

// Keyhole

/// The screw's head goes in at the bottom, and its shank slides up the slot.
const HANG_HEAD_D: f64 = 9.0;
const HANG_SHANK_D: f64 = 4.4;
/// What the head hangs on, and the room behind that for it: the lip prints
/// as a ceiling, so the room narrows to the slot at 45 degrees, as a
/// countersunk head does.
const HANG_LIP: f64 = 1.4;
const HANG_HEAD_H: f64 = 3.0;
/// How far the screw slides.
const HANG_LEN: f64 = 8.0;
/// The screw's place once hung, from the panel's top.
const HANG_TOP: f64 = 16.0;

/// How far each of the code's squares reaches past its neighbors, so that
/// those touching only at a corner are one solid.
const HAIR: f64 = 0.01;

/// The code for `URL`, version 3-H, top row first. From segno:
///   segno.make("https://party.paholg.com", error="h", micro=False, boost_error=False)
/// H mends 30% of it, which is what lets the note take its middle.
const QR: [&str; 29] = [
    "11111110101010011011001111111",
    "10000010001100010001101000001",
    "10111010001110011011001011101",
    "10111010111011101010101011101",
    "10111010000011001101001011101",
    "10000010001010011111101000001",
    "11111110101010101010101111111",
    "00000000011011001111000000000",
    "00101110101010100010110001001",
    "11010100111100111100111000101",
    "01101111010001110000000100011",
    "01111000101100001010011010010",
    "11010011101100101100101101000",
    "01111100111100001110111100011",
    "01101110000100101010110100101",
    "00110001011101001011010100000",
    "01001111111110111100111001000",
    "01001001110101001010111001011",
    "10110011100011010010110010111",
    "01010101111110000110101110010",
    "10100111011110111111111110000",
    "00000000100010111000100010001",
    "11111110011000111011101010111",
    "10000010111001000100100010010",
    "10111010110111100100111111011",
    "10111010010111101100110011000",
    "10111010111011011011000111101",
    "10000010010110111001100100010",
    "11111110001001001000110010011",
];

const QR_N: usize = QR.len();
const QR_W: f64 = QR_N as f64 * MODULE_W;
const QUIET_W: f64 = QUIET * MODULE_W;

// Bottom up: the address, the code, the title.
const URL_Y: f64 = MARGIN;
const QR_Y: f64 = URL_Y + URL_SIZE + QUIET_W;
const TITLE_Y: f64 = QR_Y + QR_W + QUIET_W;
/// The title's "y" hangs below its line, into the quiet zone's spare room.
const H: f64 = TITLE_Y + TITLE_SIZE + MARGIN;

const SLOT_W: f64 = T + SLOT_CLEAR;
const POCKET_D: f64 = FOOT_T + TOP_GAP;
const HEEL_H: f64 = 4.0;
const ROUND_R: f64 = 1.2;
const BUMP_R: f64 = 0.6;

const HOLE_D: f64 = MAGNET_D + 2.0 * MAGNET_GAP;
const HOLE_H: f64 = MAGNET_H + MAGNET_DEEP;
const BOSS_R: f64 = HOLE_D / 2.0 + MAGNET_WALL;
/// A magnet's center, in from its bar's outer edge: the boss stands into the
/// foot's middle, not out of it.
const MAGNET_IN: f64 = if BOSS_R > BAR / 2.0 {
    BOSS_R
} else {
    BAR / 2.0
};
/// How far short of a magnet hole's mouth its ribs stop, for the magnet to
/// start in.
const RIB_SHORT: f64 = 0.2;
/// The keyhole's room, from the head's width to the shank's.
const HANG_TAPER: f64 = (HANG_HEAD_D - HANG_SHANK_D) / 2.0;

const _: () = {
    assert!(
        T - POCKET_D - MAGNET_SINK - HOLE_H - INLAY_D >= 0.5,
        "the panel under the magnets is too thin"
    );
    assert!(
        FOOT_T - HOLE_H >= 0.8,
        "the foot under its magnet is too thin"
    );
    assert!(
        T - HANG_LIP - HANG_HEAD_H - INLAY_D >= 0.6,
        "the panel under the keyhole is too thin"
    );
    assert!(
        HANG_TAPER <= HANG_HEAD_H,
        "the keyhole's room is too shallow to narrow to its slot"
    );
    assert!(
        H - HANG_TOP - HANG_LEN - HANG_HEAD_D / 2.0
            > STOW_Y + FOOT_FRONT + FOOT_BACK + FINGER_UP + FINGER_R + 2.0,
        "the keyhole runs into the pockets"
    );
    assert!(
        JAW_H < MARGIN - URL_SIZE * 0.4,
        "the front jaw would cover the address"
    );
    assert!(
        QR_W + 2.0 * QUIET_W <= W,
        "the code's quiet zone is wider than the panel"
    );
};

/// The sign's colors.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// The panel's, and the feet's.
    pub color: String,
    /// The text's, and the code's: dark on light, for a scanner.
    pub text_color: String,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            color: "white".into(),
            text_color: "black".into(),
        }
    }
}

/// A foot's side is drawn standing: x back along the table, y up from it.
/// The slot leans in it, and has a frame of its own: v from the wall at the
/// panel's face to the one at its back, u up the panel from the slot's
/// floor.
fn slot_xy(v: f64, u: f64) -> DVec2 {
    let (s, c) = LEAN.to_radians().sin_cos();
    dvec2(v * c + u * s, BASE_T + SLOT_W * s - v * s + u * c)
}

/// Each magnet's place in the foot's side, and the turn from the foot's y to
/// the way across the bar it is in.
fn magnets() -> Vec<(DVec2, f64)> {
    let base = MAGNET_BASE.map(|x| (dvec2(x, MAGNET_IN), 0.0));
    let up = MAGNET_UP.map(|u| (slot_xy(SLOT_W + MAGNET_IN, u), 90.0 - LEAN));
    base.into_iter().chain(up).collect()
}

fn rect(lo: DVec2, hi: DVec2) -> Profile {
    Profile::polygon(&[lo, dvec2(hi.x, lo.y), hi, dvec2(lo.x, hi.y)])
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

/// A shape's outline alone, and each of its holes: of a shape all in one.
fn outlines(shape: &Profile) -> Result<(Profile, Vec<Profile>), Failed> {
    let [region] = &shape.regions[..] else {
        return Err(Failed {
            doing: "outlines",
            why: format!("a shape is in {} parts", shape.regions.len()),
        });
    };
    let alone = |outline: &Outline| Profile {
        regions: vec![Region {
            outline: outline.clone(),
            holes: Vec::new(),
        }],
    };
    Ok((
        alone(&region.outline),
        region.holes.iter().map(alone).collect(),
    ))
}

/// A shape `high`, from z = 0, with its edges top and bottom chamfered by
/// `k`: its holes' too. Drawn through its sections, which a chamfer of its
/// edges couldn't do around the feet's bumps.
fn slab(draw: &Draw, shape: &Profile, high: f64, k: f64) -> Result<Solid, Failed> {
    let (outline, holes) = outlines(shape)?;
    let through = |shape: &Profile, by: f64| {
        let ends = shape.spread(by)?;
        draw.loft(&[
            at(&ends, 0.0),
            at(shape, k),
            at(shape, high - k),
            at(&ends, high),
        ])
    };
    let mut tools = Vec::new();
    for hole in &holes {
        tools.push(through(hole, k)?);
    }
    let body = through(&outline, -k)?;
    if tools.is_empty() {
        return Ok(body);
    }
    body.cut_all(&tools)
}

// The feet

/// A foot's side: a jaw ahead of the panel, and a triangle of bars behind
/// it, up its back.
fn side() -> Result<Profile, Failed> {
    let outline = Profile::polygon(&[
        dvec2(-FOOT_FRONT, 0.0),
        dvec2(FOOT_BACK, 0.0),
        dvec2(FOOT_BACK, HEEL_H),
        slot_xy(SLOT_W + BAR, BACK_H),
        slot_xy(SLOT_W, BACK_H),
        slot_xy(SLOT_W, 0.0),
        slot_xy(0.0, 0.0),
        slot_xy(0.0, JAW_H),
        slot_xy(-JAW_W, JAW_H),
        dvec2(-FOOT_FRONT, BASE_T),
    ]);
    let triangle = Profile::polygon(&[
        dvec2(slot_xy(SLOT_W, 0.0).x, 0.0),
        dvec2(FOOT_BACK, 0.0),
        dvec2(FOOT_BACK, HEEL_H),
        slot_xy(SLOT_W + BAR, BACK_H),
        slot_xy(SLOT_W, BACK_H),
    ]);
    // Its convex corners rounded, its concave ones kept sharp.
    let rounded = outline.offset(-ROUND_R)?.offset(ROUND_R)?;
    let mut shape = rounded.difference(&triangle.offset(-BAR - 2.0)?.offset(2.0)?)?;
    // Bumps to hold the panel: a pair near the floor, and one up the back
    // for the panel to lean on.
    let mut round = vec![
        (slot_xy(SLOT_W + BUMP_R - GRIP, 3.5), BUMP_R),
        (slot_xy(SLOT_W + BUMP_R - GRIP, BACK_H - 4.0), BUMP_R),
        (slot_xy(GRIP - BUMP_R, 3.5), BUMP_R),
    ];
    // Around each magnet, should the bars be narrower than it wants.
    round.extend(magnets().into_iter().map(|(at, _)| (at, BOSS_R)));
    for (at, r) in round {
        shape = shape.union(&Profile::circle(at, r))?;
    }
    Ok(shape)
}

/// A magnet's hole, about the origin, and the same with crush ribs down its
/// wall.
fn magnet_hole() -> Result<[Profile; 2], Failed> {
    let hole = Profile::circle(DVec2::ZERO, HOLE_D / 2.0);
    let in_from = MAGNET_D / 2.0 - MAGNET_RIB_PRESS;
    let rib = rect(
        dvec2(in_from, -MAGNET_RIB_W / 2.0),
        dvec2(in_from + 1.0, MAGNET_RIB_W / 2.0),
    );
    let mut ribbed = hole.clone();
    for i in 0..MAGNET_RIBS {
        ribbed = ribbed.difference(&rib.turned(f64::from(i) * 360.0 / f64::from(MAGNET_RIBS)))?;
    }
    Ok([hole, ribbed])
}

/// What cuts a hole for each magnet in a foot's side, put where `to` has
/// the side: its mouth at `mouth`, `deep` up from it, or down for less than
/// nothing. The ribs stop short of the mouth, for the magnet to start in.
/// It reaches out of the mouth, which is open.
fn magnet_holes(
    draw: &Draw,
    to: impl Fn(&Profile) -> Profile,
    mouth: f64,
    deep: f64,
) -> Result<Vec<Solid>, Failed> {
    let [hole, ribbed] = magnet_hole()?;
    let way = deep.signum();
    let out = mouth - way;
    let mut tools = Vec::new();
    for (at, turn) in magnets() {
        let here = |shape: &Profile| to(&shape.turned(turn).moved(at));
        let span = |shape: &Profile, end: f64| {
            let (low, high) = (out.min(end), out.max(end));
            draw.up(&here(shape), low, high - low)
        };
        tools.push(span(&hole, mouth + way * RIB_SHORT)?);
        tools.push(span(&ribbed, mouth + deep)?);
    }
    Ok(tools)
}

/// A foot as it prints, and as it lies in its pocket: the left's magnets go
/// in from the top, which is the side that faces the pocket's floor. The
/// right is the left turned over: its magnets go in from the bottom.
fn foot(draw: &Draw, left: bool) -> Result<Solid, Failed> {
    let body = slab(draw, &side()?, FOOT_T, BED_CHAMFER)?;
    let same = |shape: &Profile| shape.clone();
    let holes = if left {
        magnet_holes(draw, same, FOOT_T, -HOLE_H)?
    } else {
        magnet_holes(draw, same, 0.0, HOLE_H)?
    };
    body.cut_all(&holes)
}

/// A foot's place in the panel's back: side s, heel up, its base to the
/// middle.
fn stowed(s: f64, shape: &Profile) -> Profile {
    let turned = shape.turned(90.0);
    let turned = if s > 0.0 { turned.flipped() } else { turned };
    turned.moved(dvec2(s * STOW_WALL / 2.0, STOW_Y + FOOT_FRONT))
}

// The panel

/// The feet's pockets, which they drop into, the magnets holding them, and
/// the scoop past their heels for a finger to lift them out.
fn pockets() -> Result<Profile, Failed> {
    let pocket = side()?.offset(GAP)?;
    let a = STOW_WALL / 2.0 - GAP;
    let heels = STOW_Y + FOOT_FRONT + FOOT_BACK;
    // The wall between the pockets, its end round, short of the heels. It
    // reaches into the pockets, to be one with them.
    let wall_end = rect(
        dvec2(-a - 0.05, heels - WALL_BACK - a),
        dvec2(a + 0.05, heels),
    )
    .difference(&Profile::circle(dvec2(0.0, heels - WALL_BACK - a), a))?;
    stowed(-1.0, &pocket)
        .union(&stowed(1.0, &pocket))?
        .union(&Profile::circle(dvec2(0.0, heels + FINGER_UP), FINGER_R))?
        .union(&wall_end)
}

/// A slot `d` wide, round at both ends, from where the screw ends up, at
/// the origin, down to where it goes in.
fn keyhole_slot(d: f64) -> Profile {
    let r = d / 2.0;
    let end = |y: f64, side: f64| Segment::Arc {
        to: dvec2(side * r, y),
        center: dvec2(0.0, y),
        clockwise: false,
    };
    let outline = Outline {
        start: dvec2(r, -HANG_LEN),
        segments: vec![
            Segment::Line { to: dvec2(r, 0.0) },
            end(0.0, -1.0),
            Segment::Line {
                to: dvec2(-r, -HANG_LEN),
            },
            end(-HANG_LEN, 1.0),
        ],
    };
    Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    }
}

/// What cuts a hole of this shape in the panel's back, `deep`, its mouth
/// chamfered.
fn mouthed(draw: &Draw, shape: &Profile, deep: f64) -> Result<Solid, Failed> {
    let k = BED_CHAMFER;
    draw.loft(&[at(&shape.spread(k)?, 0.0), at(shape, k), at(shape, deep)])
}

/// What cuts the keyhole, open to the panel's back: a slot for the screw's
/// shank, a hole at its bottom for the head to go in by, and the room
/// behind the lip for the head.
fn keyhole(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    let up = dvec2(0.0, H - HANG_TOP);
    let entry = Profile::circle(up - dvec2(0.0, HANG_LEN), HANG_HEAD_D / 2.0);
    let (shank, head) = (
        keyhole_slot(HANG_SHANK_D).moved(up),
        keyhole_slot(HANG_HEAD_D).moved(up),
    );
    let k = BED_CHAMFER;
    Ok(vec![
        mouthed(draw, &shank.union(&entry)?, HANG_LIP)?,
        draw.up(&entry, k, HANG_LIP + HANG_HEAD_H - k)?,
        // The lip prints as a ceiling, so the room narrows from it at 45
        // degrees. From within the slot, to be one with it.
        draw.loft(&[
            at(&shank, k),
            at(&shank, HANG_LIP),
            at(&head, HANG_LIP + HANG_TAPER),
            at(&head, HANG_LIP + HANG_HEAD_H),
        ])?,
    ])
}

/// Rounded corners, chamfered front and back, its bottom edge centered on
/// the origin; less the pockets, the magnets' holes in them, and the
/// keyhole, their mouths chamfered; and less the inlay.
fn panel(draw: &Draw) -> Result<Solid, Failed> {
    let face = Profile::rounded_rectangle(dvec2(0.0, H / 2.0), dvec2(W, H), CORNER_R);
    let plate = slab(draw, &face, T, EDGE_CHAMFER)?;
    // The pockets, but for what stands in them: the middle of each foot's
    // triangle.
    let (pocket, islands) = outlines(&pockets()?)?;
    let mut standing = Vec::new();
    for island in &islands {
        standing.push(draw.up(island, -1.0, POCKET_D + 2.0)?);
    }
    let mut tools = vec![mouthed(draw, &pocket, POCKET_D)?.cut_all(&standing)?];
    for s in [-1.0, 1.0] {
        tools.extend(magnet_holes(
            draw,
            |shape| stowed(s, shape),
            POCKET_D,
            MAGNET_SINK + HOLE_H,
        )?);
    }
    tools.extend(keyhole(draw)?);
    tools.push(inlay(draw)?);
    plate.cut_all(&tools)
}

// The face

/// The code's dark squares, less the middle ones, left out for the note:
/// each row's runs of them, a hair over to join their neighbors.
fn code() -> Result<Profile, Failed> {
    let lo = (QR_N - CLEAR_N) / 2;
    let dark = |row: usize, col: usize| {
        let cleared = (lo..lo + CLEAR_N).contains(&row) && (lo..lo + CLEAR_N).contains(&col);
        QR[row].as_bytes()[col] == b'1' && !cleared
    };
    let mut all = Profile::default();
    for row in 0..QR_N {
        let mut runs = Vec::new();
        let mut col = 0;
        while col < QR_N {
            if !dark(row, col) {
                col += 1;
                continue;
            }
            let mut end = col;
            while end + 1 < QR_N && dark(row, end + 1) {
                end += 1;
            }
            let corner = dvec2(
                col as f64 * MODULE_W - QR_W / 2.0,
                (QR_N - 1 - row) as f64 * MODULE_W + QR_Y,
            );
            let size = dvec2((end - col + 1) as f64 * MODULE_W + HAIR, MODULE_W + HAIR);
            runs.push(rect(corner, corner + size));
            col = end + 1;
        }
        all = all.union(&apart(runs))?;
    }
    Ok(all)
}

/// The note, `high`, about the origin.
fn note(high: f64) -> Result<Profile, Failed> {
    let shape = svg(NOTE).map_err(|why| Failed { doing: "note", why })?;
    let [lo, hi] = shape.bounds();
    let by = high / (hi.y - lo.y);
    Ok(shape.moved(-(lo + hi) / 2.0).scaled(DVec2::splat(by)))
}

/// Centered on the origin, its baseline on it.
fn set(line: &str, size: f64) -> Result<Profile, Failed> {
    text_on_line(line, size / 0.72, FONT, FontStyle::Bold)
        .map_err(|why| Failed { doing: "text", why })
}

/// The inlay, flush in the face.
fn inlay(draw: &Draw) -> Result<Solid, Failed> {
    let drawn = apart([
        set(TITLE, TITLE_SIZE)?.moved(dvec2(0.0, TITLE_Y)),
        code()?,
        note(NOTE_N * MODULE_W)?.moved(dvec2(0.0, QR_Y + QR_W / 2.0)),
        set(URL, URL_SIZE)?.moved(dvec2(0.0, URL_Y)),
    ]);
    draw.up(&drawn, T - INLAY_D, INLAY_D)
}

// Put together

/// The panel and its inlay, and the feet. Put together, it stands in its
/// feet, its back's bottom edge in their slots. Printed, the panel lies
/// face down, its pockets and keyhole open to the top, and the feet as they
/// lie in it, moved out beside it.
fn pieces(draw: &Draw, params: &Params) -> Result<Vec<Piece>, Failed> {
    let stands = slot_xy(SLOT_CLEAR / 2.0 + T, 0.0);
    let leaning =
        Placement::moved(dvec3(0.0, stands.x, stands.y)) * Placement::turned(DVec3::X, 90.0 - LEAN);
    let face_down = Placement::moved(T * DVec3::Z) * Placement::turned(DVec3::Y, 180.0);
    // A foot's side, drawn in x and y, stands up in y and z.
    let standing = Placement::turned(DVec3::Z, 90.0)
        * Placement::turned(DVec3::X, 90.0)
        * Placement::moved(-FOOT_T / 2.0 * DVec3::Z);
    let beside = Placement::moved(dvec3(W / 2.0 + 50.0, 10.0 - STOW_Y, 0.0));
    // Into its pocket: the right turned over, as it's drawn the other way
    // up.
    let across = Placement::moved((STOW_Y + FOOT_FRONT) * DVec3::Y);
    let lying = |s: f64, lift: f64| {
        Placement::moved(dvec3(s * STOW_WALL / 2.0, 0.0, lift))
            * across
            * Placement::turned(DVec3::Z, 90.0)
    };
    let foot = |name: &str, s: f64, lies: Placement| {
        Ok(Piece::builder()
            .solid(foot(draw, s < 0.0)?)
            .name(name)
            .color(&params.color)
            .at(Placement::moved(s * FEET_X * DVec3::X) * standing)
            .place(beside * lies)
            .build())
    };
    Ok(vec![
        Piece::builder()
            .solid(panel(draw)?)
            .name("sign")
            .color(&params.color)
            .at(leaning)
            .place(face_down)
            .build(),
        Piece::builder()
            .solid(inlay(draw)?)
            .name("text")
            .color(&params.text_color)
            .at(leaning)
            .place(face_down)
            .several(true)
            .build(),
        foot("left foot", -1.0, lying(-1.0, 0.0))?,
        foot(
            "right foot",
            1.0,
            lying(1.0, FOOT_T) * Placement::turned(DVec3::X, 180.0),
        )?,
    ])
}

pub struct Project;

impl Typed for Project {
    type Params = Params;

    fn name(&self) -> &'static str {
        "party-sign"
    }

    fn description(&self) -> &'static str {
        "A table sign with a QR code, on feet that pack into its back"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let params = params.clone();
        Ok(Design {
            objects: vec![Object {
                name: "print".into(),
                description: format!(
                    "The panel face down, and its two feet: {W} x {H:.1} x {T} mm, leaning back \
                     {LEAN} degrees"
                ),
                draw: Box::new(move |draw| pieces(draw, &params)),
                count: 1,
                settings: OrcaSettings::default(),
                tuning: Vec::new(),
                skip_audit: Vec::new(),
            }],
            views: vec![View {
                name: "assembly".into(),
                description: "Standing in its feet, as on a table".into(),
                uses: vec!["print".into()],
                arrange: Box::new(|_, objects| Ok(objects["print"].clone())),
            }],
            ..Design::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// build123d's, of the same shapes.
    #[test]
    fn its_shapes_are_build123ds() {
        let area = |shape: Profile| shape.area().unwrap();
        assert!((area(side().unwrap()) - 698.58487).abs() < 1e-3);
        assert!((area(pockets().unwrap()) - 1739.04099).abs() < 1e-3);
        assert!((area(code().unwrap()) - 2319.3094).abs() < 1e-3);
        assert!((area(note(NOTE_N * MODULE_W).unwrap()) - 82.2395).abs() < 1e-2);
        let title = set(TITLE, TITLE_SIZE).unwrap();
        // Its curves are fitted with arcs, to a thousandth.
        assert!((title.area().unwrap() - 331.60076).abs() < 0.02);
        let [lo, hi] = title.bounds();
        assert!((lo - dvec2(-40.90662, -2.97555)).length() < 1e-4, "{lo}");
        assert!((hi - dvec2(40.8344, 10.64554)).length() < 1e-4, "{hi}");
    }
}
