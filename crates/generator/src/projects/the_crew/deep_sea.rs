//! The Crew: Mission Deep Sea.
//!
//! Beside the main cards the two cardboard tokens stand on edge, together, in
//! one slot along the box, against the cards' wall, its floor following the
//! two of them, the half round and the oval. They're pinched by their faces:
//! through an opening in the cards' wall, once the cards are out, and from a
//! finger pocket on their other side.

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::insert::{BUMP, FLOOR_T, H, Lay, MAIN_WELL, SIDE_X, TOKEN_T, WALL};
use super::{Params, design};
use crate::designs::tray::{Slot, pinch, rect, well};
use crate::{
    Design, Draw, Failed, Invalid, Outline, Piece, Plane, Printer, Profile, Project, Region,
    Segment, Solid,
};

/// A section across the box, standing along it at x: its x along the box
/// from y, and its y up from z.
fn across(x: f64, y: f64, z: f64) -> Plane {
    Plane {
        origin: dvec3(x, y, z),
        x: DVec3::Y,
        y: DVec3::Z,
    }
}

/// The main cards at the box's end, on a raised floor.
const DEEP_SEA: Lay = Lay {
    inward: false,
    bump: BUMP,
    low: 0.0,
    near: None,
    far: 0.0,
};
const SIDE_Y: f64 = DEEP_SEA.side_y();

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
    let grip = Slot::new(
        dvec2(SIDE_X[0] - WALL, SIDE_Y),
        DVec2::X,
        WALL,
        pinch(TILE_GRIP, floor, H, TILE_GRIP_R),
    );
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

impl Project for DeepSea {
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
        design(tile_cuts, DEEP_SEA, "sonar", tiles)
    }
}
