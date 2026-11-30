//! A ghost, of its sheet, its eyes and its mouth.
//!
//! The ghost faces -y, standing on z = 0, its axis the z axis. Its face is
//! white with black eyes and a black mouth inlaid, flush with it.

use glam::{DVec3, dvec2};

use super::face::{MOUTHS, mouth};
use super::sheet::{D, H, R, Skin, Style, eye_outlines, flats, inside, lift, seen};
use super::slot::{MAG_OVER, SlotAt};
use super::wand::{PRESS, socket};
use crate::{Draw, Failed, Piece, Placement, Plane, Profile, Solid};

const EYE_DEPTH: f64 = 0.8;
/// About how thick the mouth's black is: its back is round the axis, where
/// the face is nearly. It's thick enough to hold the slot's rounds.
const MOUTH_BACK: f64 = 5.5;
/// Black round the slot's opening, at the least.
const MOUTH_RIM: f64 = 0.5;
/// How near the mouth's flats keep to its outline.
const MOUTH_WITHIN: f64 = 0.01;

/// An outline on the face, cut into it straight out from y = 0.
fn into_face(draw: &Draw, outline: &Profile) -> Result<Solid, Failed> {
    let front = Plane {
        origin: DVec3::ZERO,
        x: DVec3::X,
        y: DVec3::Z,
    };
    draw.extrude(&outline.clone().on(front), D)
}

/// Each part of a shape on its own.
fn parts(shape: &Profile) -> impl Iterator<Item = Profile> + '_ {
    shape.regions.iter().map(|region| Profile {
        regions: vec![region.clone()],
    })
}

/// A solid less these, which needn't touch: cut by them all as one, if
/// they fuse to one that brepkit will cut with, or one after another.
fn cut_by(draw: &Draw, solid: &Solid, tools: &[Solid]) -> Result<Solid, Failed> {
    if tools.len() > 1
        && let Ok(cut) = draw.fuse(tools).and_then(|tool| solid.cut(&tool))
    {
        return Ok(cut);
    }
    tools
        .iter()
        .try_fold(solid.clone(), |cut, tool| cut.cut(tool))
}

/// The magnets go in once the print is past their pocket's top: the same
/// height for every mouth, the highest of them, so that ghosts with
/// different mouths print together, each pocket open straight up to it.
pub fn pause() -> Result<f64, Failed> {
    let mut high: f64 = 0.0;
    for name in MOUTHS {
        high = high.max(SlotAt::new(&mouth(name)?, lift(name)?).magnet_top());
    }
    Ok(high + MAG_OVER)
}

/// Where a ghost holds its vote, face up, from where the vote is drawn.
pub fn holds(style: &Style) -> Result<Placement, Failed> {
    Ok(SlotAt::new(&mouth(&style.mouth)?, lift(&style.mouth)?).holds())
}

/// The ghost as it prints, standing: pausing at `pause` for its magnets.
pub fn ghost(draw: &Draw, style: &Style, pause: f64) -> Result<Vec<Piece>, Failed> {
    let named = |what: &'static str| {
        move |failed: Failed| Failed {
            doing: what,
            why: format!("{}: {}", failed.doing, failed.why),
        }
    };
    let skin = Skin::new(style)?;
    let whole = skin.solid(draw).map_err(named("skin"))?;
    // The white and the black are each cut from the same shapes, not one
    // from the other: they meet face on face. Nor does anything cut from
    // either meet its faces face on face: each reaches past what it leaves.
    //
    // The eyes: each cut into the face, as far as the skin so far in,
    // which is the skin shrunk about the shoulder's middle.
    let inner = whole.scaled(1.0 - EYE_DEPTH / R, skin.middle())?;
    let mut eyes = Vec::new();
    let mut cuts = Vec::new();
    for outline in eye_outlines(&style.eyes, &style.mouth)? {
        for part in parts(&outline) {
            // Where a corner of an eye is right over an edge of the skin's
            // flats, brepkit won't cut it: so it's nudged, by less than
            // shows, the first of these it will.
            let mut made = Err(Failed {
                doing: "eye",
                why: "not tried".into(),
            });
            for nudge in [0.0, 0.013, -0.013, 0.031] {
                let prism = into_face(draw, &part.clone().moved(nudge * dvec2(1.0, 0.7)))?;
                made = prism
                    .cut(&inner)
                    .and_then(|cut| Ok((whole.common(&cut)?, cut)))
                    .map_err(named("eye"));
                if made.is_ok() {
                    break;
                }
            }
            let (eye, cut) = made?;
            eyes.push(eye);
            cuts.push(cut);
        }
    }
    // The mouth: cut in to a back that's round the axis, where the face is
    // nearly, and the slot's lining.
    let mouth = mouth(&style.mouth)?;
    let at = SlotAt::new(&mouth, skin.taller);
    let rim = seen(&mouth.outline.regions[0].outline, &|p| p);
    if let Some(out) = at
        .opening()
        .into_iter()
        .find(|&p| inside(&rim, p) < MOUTH_RIM)
    {
        return Err(Failed {
            doing: "mouth",
            why: format!(
                "{}: the slot's opening isn't in the mouth, at {out}",
                style.mouth
            ),
        });
    }
    let back = draw.up(
        &Profile::circle(glam::DVec2::ZERO, at.face_r() - MOUTH_BACK),
        0.0,
        2.0 * H,
    )?;
    // Its outline in flats, as the skin's is in flats, within a hundredth
    // of a millimeter of it: brepkit won't cut the frown's as the curve
    // it's drawn as, whose corners turn tightly. And no more of them than
    // that takes: each is a face to cut the skin with, twice.
    let outline = flats(&mouth.outline.regions[0].outline, MOUTH_WITHIN);
    let deep = into_face(draw, &Profile::polygon(&outline))?
        .cut(&back)
        .map_err(named("mouth"))?;
    let tube = at.lining_tube(draw)?;
    let magnets = at.magnet_pocket(draw, pause)?;
    // Each cut into the skin is slow, of so many flats: so what cuts it
    // is put together first, as far as it's in one piece, which brepkit
    // wants of what it cuts with. The slot is within its lining and the
    // mouth's black, so the white needn't be cut by it too.
    let both = draw
        .fuse(&[deep, tube])
        .map_err(named("mouth and lining"))?;
    let mut white = whole.clone();
    for (what, group) in [
        ("eyes", cuts),
        ("mouth", vec![both.clone(), magnets.clone()]),
        ("socket", socket(draw, PRESS)?),
    ] {
        white = cut_by(draw, &white, &group).map_err(named(what))?;
    }
    // The mouth's black, less the slot, whose rounds cross the face by a
    // little, not to end on it: by how much is no matter, and brepkit
    // won't cut every slot at every one, so by the first of these it will.
    // It's kept to the skin first: brepkit is slower to, once it's cut.
    let mut black = Err(Failed {
        doing: "slot",
        why: "not tried".into(),
    });
    let mouth = both.common(&whole).map_err(named("mouth in the skin"))?;
    for past in [0.4, 0.45, 0.35, 0.5] {
        let slot = at.slot(draw, past).map_err(named("slot's shape"))?;
        black = mouth
            .cut(&slot)
            .and_then(|black| black.cut(&magnets))
            .map_err(named("slot"));
        if black.is_ok() {
            break;
        }
    }
    let black = black?;
    let piece = |solid: Solid, name: &str, color: &str| {
        Piece::builder()
            .solid(solid)
            .name(name)
            .color(color)
            .parent("ghost")
    };
    Ok(vec![
        piece(white, "sheet", "white").build(),
        piece(draw.fuse(&eyes)?, "eyes", "black")
            .several(true)
            .build(),
        piece(black, "mouth", "black").build(),
    ])
}
