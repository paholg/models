//! The Crew's two inserts, each one piece for the whole box, under the
//! manuals. They're `designs::crew`'s, which has the lay of them; here is
//! what each game has beside its main cards. Each one's view is the insert
//! with what goes in it.

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::designs::crew::{
    BUMP, FLOOR_T, H, MAIN_AT, MAIN_WELL, MANUALS, SIDE_X, SIDE_Y, SIZE, TOKEN_T, WALL, check,
    contents, insert, pieces,
};
use crate::designs::tray::{Slot, pinch, rect, well};
use crate::{
    Design, Draw, Failed, Invalid, Object, OrcaSettings, Outline, Piece, Plane, Printer, Profile,
    Region, Segment, Solid, Typed, View,
};

/// Nothing to set: the inserts are as they are.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {}

/// A game's insert as a design: its own cuts beside the main cards, the
/// main cards' floor raised by `bump`, and what its view adds to the cards
/// and the round tokens, a game's `tokens`.
fn design(
    side: fn(&Draw) -> Result<Vec<Solid>, Failed>,
    bump: f64,
    tokens: &'static str,
    more: fn(&Draw) -> Result<Vec<Piece>, Failed>,
) -> Result<Design, Invalid> {
    check().map_err(|why| Invalid {
        field: String::new(),
        why: why.into(),
    })?;
    Ok(Design {
        objects: vec![Object {
            name: "insert".into(),
            description: "The insert, as it lies in the box".into(),
            draw: Box::new(move |draw| pieces(draw, insert(draw, side(draw)?, bump)?)),
            count: 1,
            settings: OrcaSettings::default(),
            tuning: Vec::new(),
            skip_audit: Vec::new(),
        }],
        views: vec![View {
            name: "assembly".into(),
            description: "The insert, filled".into(),
            uses: vec!["insert".into()],
            arrange: Box::new(move |draw, objects| {
                let mut out = contents(draw, &objects["insert"], tokens, bump)?;
                out.extend(more(draw)?);
                Ok(out)
            }),
        }],
        // Across a slot cut down to the bed the slicer travels without
        // retracting, after infill and inner walls, and leaves a thread each
        // time. The pinch slots go down that far to reach the bottom of a
        // stack.
        settings: OrcaSettings::builder()
            .reduce_infill_retraction(false)
            .build(),
        ..Design::default()
    })
}

/// A section across the box, standing along it at x: its x along the box
/// from y, and its y up from z.
fn across(x: f64, y: f64, z: f64) -> Plane {
    Plane {
        origin: dvec3(x, y, z),
        x: DVec3::Y,
        y: DVec3::Z,
    }
}

// Mission Deep Sea
//
// Beside the main cards the two cardboard tokens stand on edge, together, in
// one slot along the box, against the cards' wall, its floor following the
// two of them, the half round and the oval. They're pinched by their faces:
// through an opening in the cards' wall, once the cards are out, and from a
// finger pocket on their other side.

/// The two cardboard tokens that stand in one slot, side by side, each as
/// thick as a sonar token. Measured off a photo of them by a ruler, but for
/// the half round's length and the oval's width, which are measured.
/// The half round, with a slot in it: along its straight edge, from that to
/// the bottom of its curve, and how full the curve is, as a superellipse's
/// exponent: 2 is half an ellipse.
const HALF_ROUND: [f64; 2] = [56.0, 21.0];
const HALF_ROUND_N: f64 = 2.3;
/// The oval, an ellipse, lying on its side: long, across.
const OVAL: [f64; 2] = [42.0, 28.0];
/// Room round them in their slot.
const TILE_CLEAR: f64 = 0.5;

/// The cardboard tokens' pinch: across it, the round-over of its walls, and
/// how far down from the top it goes.
const TILE_GRIP: f64 = 24.0;
const TILE_GRIP_R: f64 = 3.0;
const TILE_GRIP_D: f64 = 20.0;

/// Their slot, along the box, against the main cards' wall: across it,
/// along it, and its deepest.
const TILE_SLOT: [f64; 2] = [2.0 * TOKEN_T + 0.6, HALF_ROUND[0] + 2.0 * TILE_CLEAR];
const TILE_DEPTH: f64 = OVAL[1] + TILE_CLEAR;
const TILE_X: [f64; 2] = [SIDE_X[0], SIDE_X[0] + TILE_SLOT[0]];

/// The half round's outline, its straight edge on y = 0, centered, and its
/// curve below; grown by `grow`, but for that edge.
fn half_round_outline(grow: f64) -> Profile {
    let (a, b, steps) = (HALF_ROUND[0] / 2.0 + grow, HALF_ROUND[1] + grow, 48);
    let power = 2.0 / HALF_ROUND_N;
    let curve: Vec<DVec2> = (0..=steps)
        .map(|i| {
            let (sin, cos) = (std::f64::consts::PI * f64::from(i) / f64::from(steps)).sin_cos();
            dvec2(
                a * cos.abs().powf(power).copysign(cos),
                -b * sin.max(0.0).powf(power),
            )
        })
        .collect();
    Profile::polygon_wound(&curve).0
}

/// The oval's outline, on its side, its top at y = 0, centered; grown by
/// `grow`.
fn oval_outline(grow: f64) -> Profile {
    let (a, b) = (OVAL[0] / 2.0, OVAL[1] / 2.0);
    Profile::circle(DVec2::ZERO, 1.0)
        .scaled(dvec2(a + grow, b + grow))
        .moved(dvec2(0.0, -b))
}

/// The cardboard tokens' slot, along the box beside the main cards: its
/// floor both of them. And their pinch: a slot through the main cards' wall,
/// and across from it a finger pocket, from the tokens to the insert's side
/// wall.
fn tile_cuts(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    let [w, length] = TILE_SLOT;
    // Both tokens, with room round them, and on up past the top: straight
    // up for the last of it, from where the half round's curve has got to,
    // so that the slot's ends meet the top squarely. The curve would leave
    // a sliver there.
    let straight = 1.0;
    let curve =
        half_round_outline(TILE_CLEAR).intersection(&rect(-length, -H, length, -straight))?;
    // From where it's cut off, straight up past the top: each side of it
    // that lies there goes up, across and down again.
    let cut = |p: DVec2| (p.y + straight).abs() < 1e-6;
    let up = |p: DVec2| dvec2(p.x, 1.0);
    let squared = |outline: &Outline| {
        let mut from = outline.start;
        let mut segments = Vec::new();
        for segment in &outline.segments {
            let Segment::Line { to } = *segment else {
                segments.push(*segment);
                continue;
            };
            if cut(from) && cut(to) {
                segments.push(Segment::Line { to: up(from) });
                segments.push(Segment::Line { to: up(to) });
            }
            segments.push(Segment::Line { to });
            from = to;
        }
        Outline {
            start: outline.start,
            segments,
        }
    };
    let section = Profile {
        regions: curve
            .regions
            .iter()
            .map(|region| Region {
                outline: squared(&region.outline),
                holes: Vec::new(),
            })
            .collect(),
    }
    .union(&oval_outline(TILE_CLEAR))?;
    let floor = H - TILE_GRIP_D;
    let grip = Slot {
        at: dvec2(SIDE_X[0] - WALL, SIDE_Y),
        along: DVec2::X,
        depth: WALL,
        opening: pinch(TILE_GRIP, floor, H, TILE_GRIP_R),
    };
    // The pocket starts inside the slot, which takes its rounded end.
    let x0 = TILE_X[1] - 2.0;
    let pocket = dvec2(x0, SIDE_Y - TILE_GRIP / 2.0);
    let mut cuts = vec![draw.extrude(&section.on(across(TILE_X[0], SIDE_Y, H)), w)?];
    cuts.extend(grip.cuts(draw)?);
    cuts.push(well(
        draw,
        pocket,
        SIDE_X[1] - x0,
        TILE_GRIP,
        floor,
        H,
        0.0,
        0.0,
    )?);
    Ok(cuts)
}

/// The half round and the oval, side by side, standing on the slot's floor.
fn tiles(draw: &Draw) -> Result<Vec<Piece>, Failed> {
    let both = [
        ("half round", half_round_outline(0.0)),
        ("oval", oval_outline(0.0)),
    ];
    let mut out = Vec::new();
    for (k, (name, outline)) in both.into_iter().enumerate() {
        let x = TILE_X[0] + 0.3 + k as f64 * TOKEN_T;
        let tile = draw.extrude(&outline.on(across(x, SIDE_Y, H - TILE_CLEAR)), TOKEN_T)?;
        out.push(
            Piece::builder()
                .solid(tile)
                .name(name)
                .color("steelblue")
                .parent("contents")
                .build(),
        );
    }
    Ok(out)
}

/// The Crew: Mission Deep Sea, with the sonar tokens as its round ones.
pub struct DeepSea;

impl Typed for DeepSea {
    type Params = Params;

    fn name(&self) -> &'static str {
        "the-crew-deep-sea"
    }

    fn description(&self) -> &'static str {
        "A one-piece insert for The Crew: Mission Deep Sea's box, under the manuals"
    }

    fn design(&self, _: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let needs = [
            (
                SIDE_X[1] - TILE_X[1] >= 15.0,
                "no room for a finger beside the cardboard tokens",
            ),
            (
                TILE_SLOT[1] <= MAIN_WELL[1],
                "the cardboard tokens' slot is too long",
            ),
            (
                H - TILE_DEPTH >= FLOOR_T,
                "the cardboard tokens are too tall",
            ),
        ];
        if let Some((_, why)) = needs.iter().find(|(holds, _)| !holds) {
            return Err(Invalid {
                field: String::new(),
                why: why.to_string(),
            });
        }
        design(tile_cuts, BUMP, "sonar", tiles)
    }
}

// Journey to the Ends of the Earth
//
// Beside the main cards is a bin, along the box, for the rectangular tokens
// and the rest: its floor scooped up both its short ends, to slide what's in
// it up and out on.
//
// The logbook lies over the insert with the manuals, its spiral binding
// along the box's end, over the main cards and the bin: the walls are lower
// under it, and it rests on what's in them. So the main cards' floor isn't
// raised, as it is in Mission Deep Sea's.

/// The rectangular tokens, which lie in the bin, along it: across, along,
/// thick, and how many.
const TILE: [f64; 2] = [18.3, 29.9];
const TILE_T: f64 = TOKEN_T;
const TILE_N: u32 = 5;

/// The bin: across, along.
const BIN_WELL: [f64; 2] = [SIDE_X[1] - SIDE_X[0], MAIN_WELL[1]];
/// Its scoops, up its short ends: the most that leaves the rectangular
/// tokens flat floor to lie on.
const SCOOP: f64 = 15.0;

/// The logbook's spiral binding, across.
const SPIRAL: f64 = 13.0;
/// The walls' dip under it: along the box, from its end, down from the top,
/// which is as far as the spiral hangs below the manuals, and a little. The
/// walls rise from it in an S: the fillet at its foot, no more than the
/// spiral's own turn, and the round-over at its top.
const DIP: [f64; 2] = [SPIRAL + 1.0, SPIRAL - MANUALS + 1.0];
const DIP_R: [f64; 2] = [6.0, 4.0];

/// The bin, its floor scooped up both short ends.
fn bin_cuts(draw: &Draw) -> Result<Solid, Failed> {
    let at = dvec2(SIDE_X[0], MAIN_AT[1]);
    well(draw, at, BIN_WELL[0], BIN_WELL[1], FLOOR_T, H, SCOOP, SCOOP)
}

/// The dip under the logbook's spiral, across the whole insert at its end.
fn spiral_cuts(draw: &Draw) -> Result<Solid, Failed> {
    let ([w, d], [foot, top]) = (DIP, DIP_R);
    let line = |x: f64, y: f64| Segment::Line { to: dvec2(x, y) };
    let outline = Outline {
        start: dvec2(-1.0, H - d),
        segments: vec![
            line(w - foot, H - d),
            // Up out of the dip's floor.
            Segment::Arc {
                to: dvec2(w, H - d + foot),
                center: dvec2(w - foot, H - d + foot),
                clockwise: false,
            },
            line(w, H - top),
            // And over, into the top.
            Segment::Arc {
                to: dvec2(w + top, H),
                center: dvec2(w + top, H - top),
                clockwise: true,
            },
            line(w + top, H + 1.0),
            line(-1.0, H + 1.0),
            line(-1.0, H - d),
        ],
    };
    let section = Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    };
    draw.extrude(&section.on(across(-1.0, 0.0, 0.0)), SIZE[0] + 2.0)
}

fn journey_cuts(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    Ok(vec![bin_cuts(draw)?, spiral_cuts(draw)?])
}

/// The rectangular tokens, in the middle of the bin's floor.
fn rectangles(draw: &Draw) -> Result<Vec<Piece>, Failed> {
    let x = (SIDE_X[0] + SIDE_X[1] - TILE[0]) / 2.0;
    let y = MAIN_AT[1] + (BIN_WELL[1] - TILE[1]) / 2.0;
    (0..TILE_N)
        .map(|i| {
            let z = FLOOR_T + f64::from(i) * TILE_T;
            let token = draw.block(dvec3(x, y, z), dvec3(x + TILE[0], y + TILE[1], z + TILE_T))?;
            Ok(Piece::builder()
                .solid(token)
                .name(format!("rectangular token {}", i + 1))
                .color("steelblue")
                .parent("contents/rectangular")
                .build())
        })
        .collect()
}

/// The Crew: Journey to the Ends of the Earth, with the communication
/// tokens as its round ones.
pub struct Journey;

impl Typed for Journey {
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
                DIP_R[0] <= SPIRAL / 2.0 && DIP_R[0] + DIP_R[1] <= DIP[1],
                "the dip's rounds don't fit",
            ),
            (
                TILE[0] + 2.0 <= BIN_WELL[0],
                "the rectangular tokens are too wide for the bin",
            ),
            (
                TILE[1] <= BIN_WELL[1] - 2.0 * SCOOP,
                "the rectangular tokens lie on the scoops",
            ),
        ];
        if let Some((_, why)) = needs.iter().find(|(holds, _)| !holds) {
            return Err(Invalid {
                field: String::new(),
                why: why.to_string(),
            });
        }
        design(journey_cuts, 0.0, "communication", rectangles)
    }
}

/// Each game's own cuts, for a test to measure the stages by.
#[doc(hidden)]
pub fn side_cuts(draw: &Draw, journey: bool) -> Result<Vec<Solid>, Failed> {
    if journey {
        journey_cuts(draw)
    } else {
        tile_cuts(draw)
    }
}
