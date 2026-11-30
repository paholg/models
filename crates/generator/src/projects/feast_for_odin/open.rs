//! Open trays: a plain floor and an L-shaped post at each well corner, no
//! walls between. Stacks lift straight out, gripped from the open sides,
//! where the floor is cut back to under the stack's edge.

use glam::{DVec2, DVec3, dvec2};

use super::{FLOOR_T, POST_L, WALL};
use crate::designs::tray::{FILLET_R, rect, round_corners};
use crate::{Draw, Failed, Plane, Profile, Solid};

/// Every edge of the posts and floors rounded by this.
const POST_R: f64 = 0.6;
/// Where a neat stack's well is open at the side, the floor stops this far
/// inside the stack's edge, to get a fingertip under the stack.
const FLOOR_INSET: f64 = WALL;

/// A post's leg from a well's corner, outside the well: along `along`, t
/// thick toward `out`, reaching `back` past the corner to cover the other
/// leg's end. Its free end is one side of a pinch slot: rounded over at the
/// top on a radius of half its reach, leaving a flat on top, and straight
/// down from there, to run on into the side of the floor's notch. On a
/// short post the round-over shrinks to fit. Every edge is rounded, less on
/// a thin leg.
fn post_leg(
    draw: &Draw,
    corner: DVec2,
    along: DVec2,
    out: DVec2,
    h: f64,
    t: f64,
    back: f64,
) -> Result<Solid, Failed> {
    let r = (POST_L / 2.0).min(h - FLOOR_T - 1.0);
    let side = round_corners(&rect(-back, 0.0, POST_L, h), &[dvec2(POST_L, h)], r);
    let plane = Plane {
        origin: corner.extend(0.0),
        x: along.extend(0.0),
        y: DVec3::Z,
    };
    let way = plane.normal().dot(out.extend(0.0)).signum();
    draw.extrude(&side.on(plane), way * t)?
        // But where its top runs on into its round-over, and that into
        // its end.
        .fillet(POST_R.min(t / 2.0 - 0.1), |edge| edge.turn > 1.0)
}

/// A floor `floor` thick, with an L-shaped post round each corner of a well
/// (corner, size), posts thick enough to reach the tray's edges. Between
/// the posts the floor is notched, from the tray's edge to `FLOOR_INSET`
/// inside the stack, which has `clear` round it, the notches' inside
/// corners rounded. The floor's edges are rounded like the posts', so the
/// two run flush.
pub fn open_tray(
    draw: &Draw,
    size: [f64; 2],
    h: f64,
    floor: f64,
    well_at: [f64; 2],
    well_size: [f64; 2],
    clear: [f64; 2],
) -> Result<Solid, Failed> {
    let ([x0, y0], [wx, wy]) = (well_at, well_size);
    let mut plan = rect(0.0, 0.0, size[0], size[1]);
    // A notch in from each edge: along x, then along y, with x and y
    // traded.
    let traded = |shape: &Profile| shape.turned(90.0).flipped();
    for (along, [lo, hi], inset, far) in [
        (
            false,
            [x0, x0 + wx],
            y0 + clear[1] / 2.0 + FLOOR_INSET,
            size[1],
        ),
        (
            true,
            [y0, y0 + wy],
            x0 + clear[0] / 2.0 + FLOOR_INSET,
            size[0],
        ),
    ] {
        for from in [-1.0, far - inset] {
            let (low, high) = (from, from + inset + 1.0);
            // Rounded where it ends in the floor.
            let end = if from < 0.0 { high } else { low };
            let cut = round_corners(
                &rect(lo + POST_L, low, hi - POST_L, high),
                &[dvec2(lo + POST_L, end), dvec2(hi - POST_L, end)],
                FILLET_R,
            );
            plan = plan.difference(&if along { traded(&cut) } else { cut })?;
        }
    }
    let r = POST_R.min(floor / 2.0 - 0.1);
    // Every edge of it, but round the notches' inside corners, which run
    // on.
    let body = draw
        .up(&plan, 0.0, floor)?
        .fillet(r, |edge| edge.turn > 1.0)?;
    let mut all = vec![body];
    for sx in [0.0, 1.0] {
        for sy in [0.0, 1.0] {
            let corner = dvec2(x0 + sx * wx, y0 + sy * wy);
            // Into the well, each way: the legs go along those, outside it.
            let (in_x, in_y) = ((1.0 - 2.0 * sx) * DVec2::X, (1.0 - 2.0 * sy) * DVec2::Y);
            all.push(post_leg(draw, corner, in_x, -in_y, h, y0, x0)?);
            all.push(post_leg(draw, corner, in_y, -in_x, h, x0, y0)?);
        }
    }
    draw.fuse(&all)
}
