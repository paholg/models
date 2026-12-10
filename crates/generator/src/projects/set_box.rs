//! Upright card box for SET: the 81 cards standing on end, with a lift-off
//! lid held on by magnets.
//!
//! The box is `designs::card_box`'s, which has how it's made and printed.
//! This file is what goes in it, its colors, and its art: three cards on the
//! front, and the logo in the lid's top.
//!
//! Five colors, so the body and the lid print apart, each an object of its
//! own: the body in purple, white, green and red, the lid in lavender,
//! purple and white. The view is the box closed.
//!
//! The logo's letters are each set alone, as build123d's had to be, which
//! reads only a font's `kern` table.

use std::rc::Rc;

use glam::{DVec2, dvec2};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::designs::card_box::{Art, CardBox, to_print};
use crate::{
    Design, Failed, FontStyle, Invalid, Outline, Piece, Printer, Profile, Project, Region, Segment,
    View, svg, text,
};

// Traced from a picture of the cards.
const SQUIGGLE: &str = include_str!("../../../../games/set/squiggle.svg");

// Cards

/// A card on the front: its width. Its length is as a real card's.
const CARD_W: f64 = 17.0;
const CARD_H: f64 = CARD_W * 89.0 / 57.0;
const CARD_R: f64 = 1.6;
/// Between cards.
const CARD_GAP: f64 = 2.5;
/// The row of them leans this far, counter-clockwise; their lines on the bed
/// lean with them, to run along the cards.
const CARDS_LEAN: f64 = 12.0;
/// The row's middle, as a share of the front's height below the seam:
/// centered on the panel, as its bounding box is on its middle. No higher,
/// to keep the cards off the magnets' pockets, 10 mm under the seam, where
/// the wall is too thin for an inlay: they clear them by 0.4 mm.
const CARDS_AT: f64 = 0.5;
/// The symbols, as measured off a picture of the cards, in card widths: each
/// one's size, along the card's width and across, and from one to the next.
const DIAMOND_SIZE: [f64; 2] = [0.683, 0.354];
const OVAL_SIZE: [f64; 2] = [0.659, 0.311];
const SQUIGGLE_SIZE: [f64; 2] = [0.634, 0.323];
const SYMBOL_PITCH: f64 = 0.442;
/// The line an open or shaded symbol is drawn in.
const SYMBOL_LINE: f64 = 0.8;
/// A shaded symbol's stripes: their width, and from one to the next.
const SHADE: [f64; 2] = [0.45, 0.9];

// Logo

/// Across the lid's top, all of it.
const LOGO_W: f64 = 52.0;
/// What the letters are set in.
const FONT: &str = "TeX Gyre Termes";

/// A tile's side, with the row of them `LOGO_W` across.
const TILE: f64 = LOGO_W / (2.0 * 1.4 + 1.44);
const TILE_SIZE: [f64; 2] = [TILE, 0.88 * TILE];
const TILE_PITCH: f64 = 1.4 * TILE;
const TILE_EDGE: f64 = 0.06 * TILE;
/// The tiles behind: how far each is from the front one.
const TILE_MID: [f64; 2] = [0.22 * TILE, 0.16 * TILE];
const TILE_FAR: [f64; 2] = [0.44 * TILE, 0.3 * TILE];
const TILE_STRIPES: u32 = 8;

/// What goes in the box, and its colors.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// Dimensions of the sleeved cards: width, length.
    pub sleeve: [f64; 2],
    /// Depth of the full deck.
    pub deck: f64,
    pub box_color: String,
    pub lid_color: String,
    pub card_color: String,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            sleeve: [59.5, 91.0],
            deck: 50.0,
            box_color: "purple".into(),
            lid_color: "lavender".into(),
            card_color: "white".into(),
        }
    }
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

/// All of these as one.
fn all(shapes: impl IntoIterator<Item = Profile>) -> Result<Profile, Failed> {
    let mut one = Profile::default();
    for shape in shapes {
        one = one.union(&shape)?;
    }
    Ok(one)
}

// The cards. Each is drawn upright at the origin, its symbols lying across
// it, one above the next.

fn diamond() -> Profile {
    let (x, y) = (
        CARD_W * DIAMOND_SIZE[0] / 2.0,
        CARD_W * DIAMOND_SIZE[1] / 2.0,
    );
    Profile::polygon(&[dvec2(-x, 0.0), dvec2(0.0, -y), dvec2(x, 0.0), dvec2(0.0, y)])
}

/// A slot, round at both ends.
fn oval() -> Profile {
    let (x, y) = (CARD_W * OVAL_SIZE[0], CARD_W * OVAL_SIZE[1]);
    let (c, r) = ((x - y) / 2.0, y / 2.0);
    let end = |side: f64, to: f64| Segment::Arc {
        to: dvec2(side * c, to * r),
        center: dvec2(side * c, 0.0),
        clockwise: false,
    };
    let outline = Outline {
        start: dvec2(c, -r),
        segments: vec![
            end(1.0, 1.0),
            Segment::Line { to: dvec2(-c, r) },
            end(-1.0, -1.0),
            Segment::Line { to: dvec2(c, -r) },
        ],
    };
    Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    }
}

/// An open symbol: its outline alone, `line` wide. Its corners rounded
/// inside, where the squiggle's traced curves meet.
fn outline(shape: &Profile, line: f64) -> Result<Profile, Failed> {
    shape.difference(&shape.offset(-line)?)
}

/// Traced from the same picture; open, its outline alone.
///
/// Scaled, and then outlined. build123d's had to be outlined first, in the
/// trace's own units, which here would leave it in thousands of sides: an
/// offset's arcs are fitted to a thousandth of a unit, and stretched, each
/// is fitted again.
fn squiggle(open: bool) -> Result<Profile, Failed> {
    let traced = svg(SQUIGGLE).map_err(|why| Failed {
        doing: "squiggle",
        why,
    })?;
    let [lo, hi] = traced.bounds();
    let by = dvec2(
        CARD_W * SQUIGGLE_SIZE[0] / (hi.x - lo.x),
        CARD_W * SQUIGGLE_SIZE[1] / (hi.y - lo.y),
    );
    let shape = traced.scaled(by);
    let shape = if open {
        outline(&shape, SYMBOL_LINE)?
    } else {
        shape
    };
    let [lo, hi] = shape.bounds();
    Ok(shape.moved(-(lo + hi) / 2.0))
}

/// Its outline, and stripes across it, evenly either side of its middle.
fn shaded(shape: &Profile) -> Result<Profile, Failed> {
    let n = (CARD_W / 2.0 / SHADE[1]).floor() as i32;
    let stripes = Profile {
        regions: (-n..=n)
            .flat_map(|k| {
                rect(dvec2(f64::from(k) * SHADE[1], 0.0), dvec2(SHADE[0], CARD_W)).regions
            })
            .collect(),
    };
    outline(shape, SYMBOL_LINE)?.union(&shape.intersection(&stripes)?)
}

/// n of a symbol, as they go on a card: apart, one above the next.
fn symbols(n: u32, shape: &Profile) -> Profile {
    let pitch = SYMBOL_PITCH * CARD_W;
    Profile {
        regions: (0..n)
            .flat_map(|i| {
                let up = (f64::from(i) - f64::from(n - 1) / 2.0) * pitch;
                shape.moved(dvec2(0.0, up)).regions
            })
            .collect(),
    }
}

// The logo: for each letter a white tile, edged in purple, in front of a
// purple one and one striped purple and white, each up and to the right of
// the last.

/// A tile, grown by `grow`.
fn square(grow: f64) -> Profile {
    rect(
        DVec2::ZERO,
        dvec2(TILE_SIZE[0] + 2.0 * grow, TILE_SIZE[1] + 2.0 * grow),
    )
}

/// At letter i's place, the row centered.
fn tile_at(i: usize, shape: &Profile) -> Profile {
    shape.moved(dvec2(
        (i as f64 - 1.0) * TILE_PITCH - TILE_FAR[0] / 2.0,
        -TILE_FAR[1] / 2.0,
    ))
}

/// Centered as OpenSCAD set it: across by its advance, and up and down by
/// its ink. `size` is OpenSCAD's, which is about 0.72 of the font's em.
fn set(line: &str, size: f64, style: FontStyle) -> Result<Profile, Failed> {
    let shape =
        text(line, size / 0.72, FONT, style).map_err(|why| Failed { doing: "text", why })?;
    let [lo, hi] = shape.bounds();
    Ok(shape.moved(dvec2(0.0, -(lo.y + hi.y) / 2.0)))
}

/// The S over twice the others' size, its top level with theirs, and the
/// rest of it hanging out under its tile: far enough for its tail to clear
/// the tile's edge by 0.6 mm.
fn letter(i: usize) -> Result<Profile, Failed> {
    if i > 0 {
        return set(&"SET"[i..=i], 0.58 * TILE, FontStyle::Bold);
    }
    let s = set("S", 1.24 * TILE, FontStyle::BoldItalic)?;
    let high = |shape: &Profile| shape.bounds()[1].y - shape.bounds()[0].y;
    let drop = (high(&s) - high(&letter(1)?)) / 2.0;
    Ok(s.moved(dvec2(-0.06 * TILE, -drop)))
}

/// The striped tile's.
fn bars() -> Profile {
    let pitch = TILE_SIZE[1] / f64::from(TILE_STRIPES);
    Profile {
        regions: (0..TILE_STRIPES)
            .flat_map(|k| {
                let y = -TILE_SIZE[1] / 2.0 + (f64::from(k) + 0.25) * pitch;
                rect(dvec2(0.0, y), dvec2(TILE_SIZE[0], pitch / 2.0)).regions
            })
            .collect(),
    }
}

/// The logo's two layers: the purple, then the white over it.
fn logo() -> Result<[Profile; 2], Failed> {
    let (mid, far) = (DVec2::from(TILE_MID), DVec2::from(TILE_FAR));
    let mut purple = Vec::new();
    let mut fronts = Vec::new();
    let mut faces = Vec::new();
    let mut stripes = Vec::new();
    for i in 0..3 {
        let letter = letter(i)?;
        // The purple: the striped tiles' frames and bars, the middle tiles,
        // and the front tiles' edges and letters, which the white covers but
        // for its edge and letter.
        let striped = square(0.0)
            .difference(&square(-TILE_EDGE))?
            .union(&bars())?;
        purple.push(tile_at(i, &striped.moved(far)));
        for front in [square(0.0).moved(mid), square(TILE_EDGE), letter.clone()] {
            purple.push(tile_at(i, &front));
            fronts.push(tile_at(i, &front));
        }
        // The white: the front tiles, less their letters, and between the
        // striped tiles' bars, where they show past the tiles in front of
        // them: their own, and the next letter's.
        faces.push(tile_at(i, &square(0.0).difference(&letter)?));
        let between = square(-TILE_EDGE).difference(&bars())?;
        stripes.push(tile_at(i, &between.moved(far)));
    }
    let white = all(faces)?.union(&all(stripes)?.difference(&all(fronts)?)?)?;
    Ok([all(purple)?, white])
}

pub struct SetBox;

impl Project for SetBox {
    type Params = Params;

    fn name(&self) -> &'static str {
        "set-box"
    }

    fn description(&self) -> &'static str {
        "A card box for SET, with three cards inlaid in its front and the logo in its lid"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let plain = CardBox {
            sleeve: params.sleeve,
            stack: params.deck,
            color: params.box_color.clone(),
            lid_color: params.lid_color.clone(),
            ..CardBox::default()
        };
        plain.check()?;
        let wrong = |failed: Failed| Invalid {
            field: String::new(),
            why: failed.to_string(),
        };
        // Moved to card i's place, in a leaning row under the seam.
        let row = CARDS_AT * plain.seam()[0];
        let on_card = |i: usize, shape: &Profile| {
            shape
                .moved(dvec2((i as f64 - 1.0) * (CARD_W + CARD_GAP), 0.0))
                .turned(CARDS_LEAN)
                .moved(dvec2(0.0, row))
        };
        // The front, a layer at a time: the cards themselves, then what's
        // on them. The open squiggle is the box showing through its card.
        let card = Profile::rounded_rectangle(DVec2::ZERO, dvec2(CARD_W, CARD_H), CARD_R);
        let cards = Profile {
            regions: (0..3).flat_map(|i| on_card(i, &card).regions).collect(),
        }
        .difference(&on_card(2, &squiggle(true).map_err(wrong)?))
        .map_err(wrong)?;
        let diamonds = on_card(0, &symbols(3, &diamond()));
        let ovals = on_card(1, &symbols(2, &shaded(&oval()).map_err(wrong)?));
        let [logo_purple, logo_white] = logo().map_err(wrong)?;
        let art = |name: &str, color: &str, shape: Profile, turn: f64| {
            Art::builder()
                .name(name)
                .color(color)
                .shape(shape)
                .turn(turn)
                .build()
        };
        let card_box = Rc::new(CardBox {
            front: vec![
                art("cards", &params.card_color, cards, CARDS_LEAN),
                art("diamonds", "green", diamonds, CARDS_LEAN),
                art("ovals", "red", ovals, CARDS_LEAN),
            ],
            top: vec![
                art("logo", &params.box_color, logo_purple, 0.0),
                art("logo white", "white", logo_white, 0.0),
            ],
            ..plain
        });
        let (body, lid, closed) = (card_box.clone(), card_box.clone(), card_box);
        Ok(Design {
            objects: vec![
                to_print(
                    "body",
                    "The body's panels outside down, and the cards",
                    Box::new(move |draw| body.body(draw)),
                ),
                to_print(
                    "lid",
                    "The lid's panels outside down, and the logo",
                    Box::new(move |draw| lid.lid(draw)),
                ),
            ],
            views: vec![View {
                name: "assembly".into(),
                description: "Closed".into(),
                uses: vec!["body".into(), "lid".into()],
                arrange: Box::new(move |draw, objects| {
                    let mut panels: Vec<Piece> = objects["body"].clone();
                    panels.extend(objects["lid"].iter().cloned());
                    closed.closed(draw, &panels)
                }),
            }],
            // Apart: five colors are more than the printer's four heads.
            plates: vec![vec!["body".into()], vec!["lid".into()]],
            ..Design::default()
        })
    }
}
