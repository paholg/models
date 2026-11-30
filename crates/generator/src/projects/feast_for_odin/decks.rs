//! The card trays: a deck stands in each on its cards' long edges, running
//! along the tray and leaning back between two end walls that lean with
//! it. Each end wall has a notch down its middle, to get a thumb on the
//! deck.
//!
//! They are not original to this repository: `deck_tray` redraws, from
//! measurements of its files, "Remixed A Feast for Odin card trays" by
//! DewLeen (@DewLeen_91662 on Printables),
//! https://www.printables.com/model/1145265-remixed-a-feast-for-odin-card-trays,
//! a remix of "A Feast for Odin (+exp) Organizer / Insert" by RiftForge 3D
//! (@RiftForge3D3), shorter and with a lip at each end. That work is
//! licensed CC BY-NC-SA 4.0, and so are `deck_tray` and the trays it draws,
//! as adaptations of it: see games/feast-for-odin/card-trays/README.md,
//! beside the original files.

use glam::{DVec3, dvec2, dvec3};

use super::{CARD_W, DECK_ACROSS, DECK_FLOOR, WALL};
use crate::designs::tray::{RIM_C, rect, round_corners};
use crate::{Draw, Failed, Placement, Plane, Profile, Solid};

/// The side walls and the floor are thinner than the other trays', for the
/// cards' length.
const DECK_WALL: f64 = 1.0;
const DECK_H: f64 = DECK_FLOOR + CARD_W - 0.4;
/// How far the end walls lean back from upright, in degrees.
const DECK_TILT: f64 = 18.0;
/// The thumb notch: what's left of an end wall each side of it, how high
/// its bottom is, and the radius of its corners.
const DECK_FLANGE: f64 = 18.0;
const DECK_NOTCH_Z: f64 = 16.0;
const DECK_NOTCH_R: f64 = 8.0;
/// The side walls' top corners: the front one, which stands clear of the
/// front wall's lean, and the back one, where the back wall's top is.
const DECK_FRONT_R: f64 = 6.0;
const DECK_BACK_R: f64 = 1.0;
/// A lip across the floor at each end, this high over it.
const DECK_LIP: f64 = 4.0;

/// An end wall of a card tray, lying flat: x across the tray, y up the
/// wall from the floor's underside, its outer face on z = 0 and its inner
/// one a wall under it. It runs half way into each side wall. Every edge
/// the notch and the wall's top make is rounded, on both faces.
fn deck_end_wall(draw: &Draw) -> Result<Solid, Failed> {
    let (x0, x1) = (DECK_WALL / 2.0, DECK_ACROSS - DECK_WALL / 2.0);
    let lean = DECK_TILT.to_radians().cos();
    let (top, low) = (DECK_H / lean, DECK_NOTCH_Z / lean);
    let (a, b) = (
        x0 + DECK_WALL / 2.0 + DECK_FLANGE,
        x1 - DECK_WALL / 2.0 - DECK_FLANGE,
    );
    let face = round_corners(
        &Profile::polygon(&[
            dvec2(x0, 0.0),
            dvec2(x1, 0.0),
            dvec2(x1, top),
            dvec2(b, top),
            dvec2(b, low),
            dvec2(a, low),
            dvec2(a, top),
            dvec2(x0, top),
        ]),
        &[dvec2(a, top), dvec2(b, top), dvec2(a, low), dvec2(b, low)],
        DECK_NOTCH_R,
    );
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    // All its faces' edges but the foot's and the sides', which are inside
    // the floor and the side walls.
    draw.up(&face, -WALL, WALL)?.fillet(RIM_C, |edge| {
        near(edge.ends[0].z, edge.ends[1].z)
            && near(edge.ends[0].z, edge.middle.z)
            && edge.middle.y > 1e-6
            && edge.middle.x > x0 + 1e-6
            && edge.middle.x < x1 - 1e-6
    })
}

/// A card tray, from the origin: the cards across x, the deck along y,
/// leaning back towards +y.
///
/// A floor and two side walls, their edges rounded but for the three round
/// the front end, the floor's and the side walls': stood on that end, the
/// tray holds its cards upright, so it's flat to its edges. Between the
/// side walls, two end walls that lean, the front one's outer face from the
/// floor's front edge and the back one's top over the floor's end, and a
/// lip across the floor at each end, from side wall to side wall: something
/// for the next thing in the box to sit against, where the back wall leans
/// away from it.
///
/// The floor, side walls and lips are outlines drawn flat, each run through
/// the tray: from the end, from the side and from above. What they have in
/// common is the tray.
pub fn deck_tray(draw: &Draw, length: f64) -> Result<Solid, Failed> {
    let (x, h, sw, r) = (DECK_ACROSS, DECK_H, DECK_WALL, RIM_C);
    // From the end: the floor and side walls, their foot and tops rounded.
    let trough = round_corners(
        // From an inside corner, which isn't rounded.
        &Profile::polygon(&[
            dvec2(sw, DECK_FLOOR),
            dvec2(sw, h),
            dvec2(0.0, h),
            dvec2(0.0, 0.0),
            dvec2(x, 0.0),
            dvec2(x, h),
            dvec2(x - sw, h),
            dvec2(x - sw, DECK_FLOOR),
        ]),
        &[
            dvec2(0.0, 0.0),
            dvec2(x, 0.0),
            dvec2(0.0, h),
            dvec2(sw, h),
            dvec2(x - sw, h),
            dvec2(x, h),
        ],
        r,
    );
    // From the side: the back foot and the top corners rounded, the front
    // foot square.
    let side = round_corners(&rect(0.0, 0.0, length, h), &[dvec2(length, 0.0)], r);
    let side = round_corners(&side, &[dvec2(0.0, h)], DECK_FRONT_R);
    let side = round_corners(&side, &[dvec2(length, h)], DECK_BACK_R);
    // From above, the floor's back corners are rounded, and each side
    // wall's: what's outside the round of the one at this x, to cut. `out`
    // is the way out of the wall from it.
    let rounding = |at: f64, out: f64| {
        rect(at - out * r, length - r, at + out, length + 3.0)
            .difference(&Profile::circle(dvec2(at - out * r, length - r), r))
    };
    let named = |what: &'static str| {
        move |failed: Failed| Failed {
            doing: what,
            why: failed.why,
        }
    };
    let from_end = Plane {
        origin: -2.0 * DVec3::Y,
        x: DVec3::X,
        y: DVec3::Z,
    };
    let from_side = Plane {
        origin: DVec3::ZERO,
        x: DVec3::Y,
        y: DVec3::Z,
    };
    // The floor and side walls, past both ends: drawn back along y, the
    // other way from the plane's normal.
    let mut trough = draw.extrude(&trough.on(from_end), -(length + 4.0))?;
    // Its back corners, before anything else is on it or off it. The side
    // walls' outside ones from top to bottom: where each meets the rounds
    // along the floor's side and its back, three rounds cross in a point,
    // and brepkit cuts the third only if it's this one's turn last. Their
    // inside ones from within the lip's height, which fills them up to
    // there, before the lips and the end walls are there to cut.
    for (at, out, from) in [
        (sw, 1.0, DECK_FLOOR + 1.0),
        (x - sw, -1.0, DECK_FLOOR + 1.0),
        (0.0, -1.0, -1.0),
        (x, 1.0, -1.0),
    ] {
        let tool = draw.up(&rounding(at, out)?, from, h + 1.0 - from)?;
        trough = trough.cut(&tool).map_err(named("a back corner"))?;
    }
    let mut all = vec![trough];
    // The lips, their tops rounded, well into the side walls, from within
    // the floor, and past the ends.
    let lip_h = DECK_FLOOR + DECK_LIP;
    let low = DECK_FLOOR / 2.0;
    let into = Plane {
        origin: 0.6 * DVec3::X,
        ..from_side
    };
    for front in [true, false] {
        // Its outside top corner is where the tray ends: past that, it's
        // lower, and runs on.
        let lip = if front {
            round_corners(
                &rect(0.0, low, WALL, lip_h),
                &[dvec2(0.0, lip_h), dvec2(WALL, lip_h)],
                r,
            )
            .union(&rect(-2.0, low, r, lip_h - r))?
        } else {
            round_corners(
                &rect(length - WALL, low, length, lip_h),
                &[dvec2(length - WALL, lip_h), dvec2(length, lip_h)],
                r,
            )
            .union(&rect(length - r, low, length + 2.0, lip_h - r))?
        };
        all.push(draw.extrude(&lip.on(into), x - 1.2)?);
    }
    // The end walls, stood up and leaning: the front one's outer face meets
    // the floor's top at y = 0, the back one's top reaches the tray's end.
    let tilt = DECK_TILT.to_radians();
    let front = -DECK_FLOOR * tilt.tan();
    let back = length - h * tilt.tan() - WALL * tilt.cos();
    if back <= WALL / tilt.cos() {
        return Err(Failed {
            doing: "deck tray",
            why: "the tray is too short for its end walls' lean".into(),
        });
    }
    let wall = deck_end_wall(draw).map_err(named("end wall's edges"))?;
    for y in [front, back] {
        let leaning =
            Placement::moved(dvec3(0.0, y, 0.0)) * Placement::turned(DVec3::X, 90.0 - DECK_TILT);
        all.push(wall.placed(&leaning)?);
    }
    let along = draw.extrude(&side.on(from_side), x)?;
    // What of all those is within the tray's side, which takes off what's
    // below the floor and past its ends.
    let tray = draw
        .fuse(&all)
        .map_err(named("fuse"))?
        .common(&along)
        .map_err(named("within its side"))?;
    Ok(tray)
}
