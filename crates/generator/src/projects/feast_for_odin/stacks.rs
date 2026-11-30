//! Trays of stacks, in wells with pinch slots through their walls: the
//! boats, the VP and penalty tokens, and the mountain strips.

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::{
    BASE_H, BOAT_CLEAR, BOAT_H, BOAT_L, BOAT_SIZE, CARD_CLEAR_Y, CARD_T, DECKS_X, FLOOR_T, FRONT_Y,
    POST_L, SETUP_BLD, SETUP_POST_X, STACK_CLEAR, TILE_T, UNIT, VP_H, VP_SIZE, WALL,
};
use crate::designs::tray::{
    CHAMFER_CORNER, CHAMFER_OUT, FILLET_R, PAST, RIM_C, Slot, TOWARD_MINUS_X, TOWARD_MINUS_Y,
    TOWARD_PLUS_X, block, carve, flare, flare_within, notch_chamfered, octagon, pinch_chamfered,
    rect, rim, round_corners, slab, well,
};
use crate::{Draw, Failed, Plane, Profile, Solid};

/// Where a neat stack's well is open at the side, the floor stops this far
/// inside the stack's edge, to get a fingertip under the stack.
const FLOOR_INSET: f64 = WALL;

fn level(z: f64) -> Plane {
    Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    }
}

/// A well with its rim, and no scoops.
fn stack_well(
    draw: &Draw,
    at: DVec2,
    size: [f64; 2],
    floor: f64,
    h: f64,
) -> Result<[Solid; 2], Failed> {
    Ok([
        well(draw, at, size[0], size[1], floor, h, 0.0, 0.0)?,
        rim(draw, at, size[0], size[1], h, RIM_C, FILLET_R)?,
    ])
}

/// A pinch slot from an outside face through one wall into a well, whose
/// floor it goes down through, and that floor's notch back from it. The
/// slot is `w` wide, about `at` on the outside face, and goes `along`; the
/// wall is `t` thick.
#[allow(clippy::too_many_arguments)]
fn pinched(
    draw: &Draw,
    at: DVec2,
    along: DVec2,
    t: f64,
    w: f64,
    h: f64,
    r: f64,
    floor: f64,
    inset: f64,
) -> Result<Vec<Solid>, Failed> {
    let mut slot = Slot::new(at, along, t, pinch_chamfered(w, -10.0, h, r));
    slot.outside = vec![(0.0, 1.0)];
    slot.inside = vec![(t, -1.0, floor)];
    let mut cuts = slot.cuts(draw)?;
    // The notch's frame: the wall's inside face, the opening from its x = 0,
    // the well in its +y.
    let inside = at + t * along;
    let across = dvec2(-along.y, along.x);
    let (corner, turn) = if along == DVec2::Y {
        (inside - w / 2.0 * DVec2::X, 0.0)
    } else if along == -DVec2::Y {
        (inside + w / 2.0 * DVec2::X, TOWARD_MINUS_Y)
    } else if along == DVec2::X {
        (inside + w / 2.0 * across, TOWARD_PLUS_X)
    } else {
        (inside + w / 2.0 * across, TOWARD_MINUS_X)
    };
    cuts.extend(notch_chamfered(draw, w, t, inset, floor, corner, turn)?);
    Ok(cuts)
}

// Boats: a market of stacks, like mini decks. Each well fits its tile
// lengthwise (long side front to back), with a pinch slot through the front
// and back walls. The slots leave a lip each side to hold the stack in.
// A boat is bigger than the tiles it's named for: the 4-long ones are 46
// long, their widths the tiles', and the 2x3 is 26 x 34. Each one's
// footprint, and how many, left to right.
const BOATS: [([f64; 2], f64); 4] = [
    ([UNIT, BOAT_L], 8.0),
    ([26.0, 34.0], 10.0),
    ([2.0 * UNIT, BOAT_L], 12.0),
    ([2.0 * UNIT, BOAT_L], 10.0),
];
/// Between its sides; the round-overs widen it at the rim.
const BOAT_SLOT_W: f64 = 15.0;
/// The 1x4 well's slot, through the side wall, where there's more room.
const BOAT_SIDE_SLOT_W: f64 = 25.0;
/// Smaller than the usual round-over, to leave more wall between
/// neighboring slots.
const BOAT_SLOT_R: f64 = 2.0;
const BOAT_SLOT_LIP: f64 = 2.0;

fn boat_well(i: usize) -> [f64; 2] {
    BOATS[i].0.map(|side| side + BOAT_CLEAR)
}

/// The walls between wells take up the slack.
fn boat_wall() -> f64 {
    let wells: f64 = (0..BOATS.len()).map(|i| boat_well(i)[0]).sum();
    (BOAT_SIZE[0] - wells) / (BOATS.len() + 1) as f64
}

/// Raised so its full stack comes flush with the top.
fn boat_floor(i: usize) -> f64 {
    FLOOR_T.max(BOAT_H - BOATS[i].1 * TILE_T)
}

fn boat_x(i: usize) -> f64 {
    boat_wall() + (0..i).map(|j| boat_well(j)[0] + boat_wall()).sum::<f64>()
}

/// The boat market. A short well leaves a thick wall front and back, which
/// is cut back to the usual thickness across the well, so its slot is no
/// deeper to reach into than the others': a bite out of the outline. Each
/// well's floor is raised so its full stack comes flush with the top. Pinch
/// slots go through the front and back walls, all the way down, the floor
/// cut back from each; the skinny first well is too narrow for that, so its
/// slot goes through the outer side wall instead.
pub fn boat_tray(draw: &Draw) -> Result<Solid, Failed> {
    let [x, y] = BOAT_SIZE;
    let mut outline = octagon(x, y, CHAMFER_CORNER);
    let mut cuts = Vec::new();
    let inset = BOAT_CLEAR / 2.0 + FLOOR_INSET;
    for i in 0..BOATS.len() {
        let [wx, wy] = boat_well(i);
        // Centered front to back: a short well has thicker walls there.
        let (x0, y0) = (boat_x(i), (y - wy) / 2.0);
        let floor = boat_floor(i);
        cuts.extend(stack_well(draw, dvec2(x0, y0), [wx, wy], floor, BOAT_H)?);
        if i == 0 {
            let at = dvec2(0.0, y0 + wy / 2.0);
            let (w, r) = (BOAT_SIDE_SLOT_W, BOAT_SLOT_R);
            cuts.extend(pinched(
                draw,
                at,
                DVec2::X,
                boat_wall(),
                w,
                BOAT_H,
                r,
                floor,
                inset,
            )?);
            continue;
        }
        let w = BOAT_SLOT_W.min(wx - 2.0 * BOAT_SLOT_LIP);
        let cx = x0 + wx / 2.0;
        let bite = y0 - WALL;
        if bite > 0.01 {
            let c = CHAMFER_CORNER;
            let half = wx / 2.0;
            // At the front, and at the back.
            for side in [|v: f64| v, |v: f64| -v] {
                let far = if side(1.0) > 0.0 { 0.0 } else { y };
                let mouth = Profile::polygon_wound(&[
                    dvec2(cx - half - c, far + side(-1.0)),
                    dvec2(cx + half + c, far + side(-1.0)),
                    dvec2(cx + half + c, far),
                    dvec2(cx + half, far + side(c)),
                    dvec2(cx + half, far + side(bite)),
                    dvec2(cx - half, far + side(bite)),
                    dvec2(cx - half, far + side(c)),
                    dvec2(cx - half - c, far),
                ])
                .0;
                outline = outline.difference(&mouth)?;
            }
        }
        for (start, way) in [(bite.max(0.0), 1.0), (y - bite.max(0.0), -1.0)] {
            let (at, along) = (dvec2(cx, start), way * DVec2::Y);
            cuts.extend(pinched(
                draw,
                at,
                along,
                WALL,
                w,
                BOAT_H,
                BOAT_SLOT_R,
                floor,
                inset,
            )?);
        }
    }
    carve(
        slab(draw, &outline, BOAT_H, CHAMFER_OUT, CHAMFER_OUT)?,
        &cuts,
    )
}

// The VP tray, over the boats. VP tokens, 25 mm square: 2x 4 VP, 6x 3 VP,
// 8x 2 VP, standing on edge in one row, biggest first at the front (x = 0),
// as you only ever need the next one. A well per value, walls as tall as
// the tokens; one pinch slot runs through the front face and every divider,
// to slide the front token up and out. Behind them, in the tray's corner, a
// round well holds the 7 penalty tokens (30 mm round) in a stack, flush with
// the top. The corner itself is open: the quarter of the well's wall that
// faces it is gone, down to the bottom, and the floor there stops short of
// the stack's edge.
const VP_TOKEN: f64 = 25.0;
const VP_COUNTS: [f64; 3] = [2.0, 6.0, 8.0];
/// Per value, so the tokens can lean.
const VP_SLACK: f64 = 1.5;
/// Across.
const VP_CLEAR: f64 = 1.5;
const VP_WALL_H: f64 = VP_TOKEN + 0.5;
const VP_SLOT_W: f64 = 16.0;
const VP_SLOT_BOTTOM: f64 = 4.0;
/// Smaller than the usual round-over, to leave more of the dividers.
const VP_SLOT_R: f64 = 2.0;
const PEN_CLEAR: f64 = 1.5;
const PEN_N: f64 = 7.0;
const PEN_R: f64 = (30.0 + PEN_CLEAR) / 2.0;
const VP_IN_Y: f64 = VP_TOKEN + VP_CLEAR;
/// The stacks' block, front to back; the penalty well shares its back wall.
const VP_BLOCK_Y: f64 = VP_IN_Y + 2.0 * WALL;
/// The 2x5 money, in a stack of its own down the tray's other side, like a
/// boat's.
const MONEY5_N: f64 = 5.0;
const MONEY5_WELL: [f64; 2] = [2.0 * UNIT + 1.0, 5.0 * UNIT + 1.0];
const MONEY5_SLOT_W: f64 = 25.0;
/// From the boats to the zone's top: more than the tokens need, so their
/// wells' floor is thick, and the tokens stand flush with the top.
const VP_FLOOR: f64 = VP_H - VP_WALL_H;
/// The penalty well's middle: a wall's thickness from the tray's side and
/// back.
const PEN_C: [f64; 2] = [WALL + PEN_R, VP_SIZE[1] - WALL - PEN_R];

fn vp_group(i: usize) -> f64 {
    VP_COUNTS[i] * TILE_T + VP_SLACK
}

/// Where each value's well starts, and where one more would.
fn vp_x(i: usize) -> f64 {
    WALL + (0..i).map(|j| vp_group(j) + WALL).sum::<f64>()
}

const _: () = {
    assert!(VP_FLOOR >= FLOOR_T, "the VP tray is too low for its tokens");
    assert!(
        VP_BLOCK_Y + 2.0 * PEN_R + WALL <= VP_SIZE[1],
        "the VP tray is too shallow"
    );
    assert!(
        MONEY5_WELL[1] + 2.0 * WALL <= VP_SIZE[1],
        "the VP tray is too shallow"
    );
};

pub fn vp_tray(draw: &Draw) -> Result<Solid, Failed> {
    let ([x, y], h) = (VP_SIZE, VP_H);
    let values = VP_COUNTS.len();
    if vp_x(values) + MONEY5_WELL[0] + WALL > x {
        return Err(Failed {
            doing: "vp",
            why: "the VP tray is too short".into(),
        });
    }
    let mut cuts = Vec::new();
    for i in 0..values {
        cuts.extend(stack_well(
            draw,
            dvec2(vp_x(i), WALL),
            [vp_group(i), VP_IN_Y],
            VP_FLOOR,
            h,
        )?);
    }
    // The tokens' slot, along x through the front face and every divider.
    let opening = pinch_chamfered(VP_SLOT_W, VP_FLOOR + VP_SLOT_BOTTOM, h, VP_SLOT_R);
    let mut slot = Slot::new(
        dvec2(0.0, VP_BLOCK_Y / 2.0),
        DVec2::X,
        vp_x(values - 1),
        opening,
    );
    slot.outside.push((0.0, 1.0));
    for i in 0..values {
        slot.outside.push((vp_x(i), -1.0));
        if i < values - 1 {
            slot.outside.push((vp_x(i) + vp_group(i), 1.0));
        }
    }
    cuts.extend(slot.cuts(draw)?);
    cuts.extend(penalty_well(draw)?);
    // The 2x5 money: its floor raised so the stack comes flush with the top,
    // and a pinch slot through the outside wall, all the way down. The
    // floor stops short of the stack's edge there.
    let [mx, my] = MONEY5_WELL;
    let floor = h - MONEY5_N * TILE_T;
    cuts.extend(stack_well(
        draw,
        dvec2(x - WALL - mx, (y - my) / 2.0),
        MONEY5_WELL,
        floor,
        h,
    )?);
    let inset = BOAT_CLEAR / 2.0 + FLOOR_INSET;
    let (at, w) = (dvec2(x, y / 2.0), MONEY5_SLOT_W);
    cuts.extend(pinched(
        draw,
        at,
        -DVec2::X,
        WALL,
        w,
        h,
        VP_SLOT_R,
        floor,
        inset,
    )?);
    carve(block(draw, x, y, h, CHAMFER_OUT)?, &cuts)
}

/// The penalty tokens' round well, in the VP tray's back corner at x = 0,
/// and its corner opening: a square, from the corner to the well's middle,
/// so the walls end where the well is nearest them, each end rounded over
/// like a pinch slot's side. Under it the floor is cut away, but for a
/// tongue under the stack, and the cut's edges chamfered.
fn penalty_well(draw: &Draw) -> Result<Vec<Solid>, Failed> {
    let ([_, y], h) = (VP_SIZE, VP_H);
    let [cx, cy] = PEN_C;
    let a = WALL + PEN_R;
    let gap = PEN_CLEAR / 2.0 + FLOOR_INSET;
    // Raised, so the stack comes flush with the top.
    let floor = h - PEN_N * TILE_T;
    let section = round_corners(
        &Profile::polygon(&[
            dvec2(0.0, floor),
            dvec2(PEN_R, floor),
            dvec2(PEN_R, h - RIM_C),
            dvec2(PEN_R + RIM_C, h),
            dvec2(PEN_R + RIM_C, h + 1.0),
            dvec2(0.0, h + 1.0),
        ]),
        &[dvec2(PEN_R, floor)],
        FILLET_R,
    );
    // Turned from where no cut crosses the well: brepkit won't cut along
    // the seam of what's turned.
    let middle = dvec3(cx, cy, 0.0);
    let upright = Plane {
        origin: middle,
        x: dvec3(1.0, -1.0, 0.0).normalize(),
        y: DVec3::Z,
    };
    // The corner, walls and all, but for a tongue under the stack, its
    // corners by the walls rounded from where the floor's fillet ends.
    let r = gap - FILLET_R;
    let square = rect(-5.0, cy, a, y + 5.0);
    let plan = square
        .difference(&Profile::circle(dvec2(cx, cy), PEN_R - gap))?
        .offset(-r)?
        .offset(r)?;
    // The walls' ends' chamfers, each as one side of a pinch slot twice as
    // wide.
    let opening = pinch_chamfered(2.0 * a, -10.0, h, VP_SLOT_R);
    let chamfers = |along: DVec2| {
        let mut slot = Slot::new(dvec2(0.0, y), along, WALL, opening.clone());
        slot.outside = vec![(0.0, 1.0)];
        slot.inside = vec![(WALL, -1.0, floor)];
        slot.through = false;
        slot.cuts(draw)
    };
    let [side_out, side_in] = chamfers(DVec2::X)?.try_into().map_err(|_| Failed {
        doing: "penalty well",
        why: "a wall's end has two chamfers".into(),
    })?;
    let [back_out, back_in] = chamfers(-DVec2::Y)?.try_into().map_err(|_| Failed {
        doing: "penalty well",
        why: "a wall's end has two chamfers".into(),
    })?;
    // The walls' ends rounded over at the top: a hair past it, as their
    // chamfers are.
    let rise = VP_SLOT_R;
    let top = h - rise + PAST;
    let over = |from: f64, to: f64, round: f64| {
        rect(from, top, to, h + 1.0).difference(&Profile::circle(dvec2(round, top), rise))
    };
    let from_side = Plane {
        origin: -DVec3::X,
        x: DVec3::Y,
        y: DVec3::Z,
    };
    let from_back = Plane {
        origin: (y + 1.0) * DVec3::Y,
        x: DVec3::X,
        y: DVec3::Z,
    };
    let reach = WALL + FILLET_R + 1.0;
    let side_over = draw.extrude(&over(cy - rise, cy + 1.0, cy - rise)?.on(from_side), reach)?;
    let back_over = draw.extrude(&over(a - 1.0, a + rise, a + rise)?.on(from_back), reach)?;
    // The well's wall in the corner, and its floor's fillet into that, from
    // the floor up: over the tongue is the well.
    let round = Profile::circle(dvec2(cx, cy), PEN_R - FILLET_R);
    // The tongue's top edge, chamfered: not the floor's cut edges either
    // side of it, which are the walls' ends'.
    let tongue = rect(-4.0, cy, a, y + 4.0);
    // In the one order found that brepkit cuts them all in. The well is
    // round, and touches both walls where they end: so its wall goes before
    // what's cut round the tongue, a chamfer before the round-over it runs
    // into, and one wall's before the other's.
    Ok(vec![
        draw.revolve(&section.on(upright), middle, DVec3::Z, 360.0)?,
        draw.up(&square.difference(&round)?, floor, h + 1.0 - floor)?,
        draw.up(&plan, -1.0, h + 2.0)?,
        flare_within(draw, &plan, RIM_C, level(floor), -1.0, &tongue)?,
        back_out,
        side_over,
        back_over,
        side_out,
        side_in,
        back_in,
        // The floor's foot.
        flare(draw, &plan, CHAMFER_OUT, level(0.0), 1.0)?,
    ])
}

// 9 mountain strips: eight 169 mm ones and a 192 mm one. Under the card
// trays they lie in two stacks, in one solid tray: four short ones in the
// front well, and four with the long one on top in the back well, each
// well's floor as high as brings its stack flush with the top. What room
// the wells leave is between them, and at their ends. The back well is the
// long strip's length, for one strip's depth; under that it's the short
// ones' length, so the long one rests on a ledge past their end.
const STRIP: [f64; 2] = [169.0, 30.0];
const LONG_STRIP: [f64; 2] = [192.0, 30.0];
pub const STRIPS_SIZE: [f64; 2] = [DECKS_X, FRONT_Y];
const STRIPS_N: [f64; 2] = [4.0, 4.0];

/// The mountain strips. A stack is pinched through a slot in its outside
/// wall and one in the wall between the two. Each goes down through the
/// floor, which is cut back from it to just under the stack's edge, to get
/// a fingertip under.
/// The setup buildings' tray stands behind this one, from the box's end,
/// with a post at each front corner and an opening between them. The back
/// wall's slot is that opening exactly: as wide, and its sides rounded over
/// at the top as the posts' ends are, so the two trays' walls run on from
/// each other. The front wall's is the same slot, turned half round with
/// the tray, which can then go in either way round. The wells are set so
/// each slot leaves a post's length of wall at its well's end: the back one
/// from one end of the tray, the front one from the other.
pub fn strips_tray(draw: &Draw) -> Result<Solid, Failed> {
    let ([x, y], h) = (STRIPS_SIZE, BASE_H);
    let short = [STRIP[0] + STACK_CLEAR, STRIP[1] + CARD_CLEAR_Y];
    let long = [LONG_STRIP[0] + STACK_CLEAR, LONG_STRIP[1] + CARD_CLEAR_Y];
    // The wells' corners: the front one's end at the high end of x, the
    // back one's at the low end.
    let xs = [x - SETUP_POST_X - short[0], SETUP_POST_X];
    let ys = [WALL, y - WALL - short[1]];
    let floors = [h - STRIPS_N[0] * CARD_T, h - (STRIPS_N[1] + 1.0) * CARD_T];
    let ledge = h - CARD_T;
    let wrong = |why: &str| Failed {
        doing: "strips",
        why: why.into(),
    };
    if floors[0].min(floors[1]) < FLOOR_T {
        return Err(wrong("the strips' stacks are too tall for their tray"));
    }
    let inset = CARD_CLEAR_Y / 2.0 + FLOOR_INSET;
    // The outside slots: their span at the wall's foot, from the end the
    // setup buildings start at, and the radius their sides round over on at
    // the top. The posts'.
    let slot = [SETUP_POST_X + POST_L, SETUP_BLD[0] - SETUP_POST_X - POST_L];
    let slot_w = slot[1] - slot[0];
    let slot_r = POST_L / 2.0;
    let out_x = [x - (slot[0] + slot[1]) / 2.0, (slot[0] + slot[1]) / 2.0];
    // Between the wells, where both run, less a post's length at each end.
    let mid = [
        xs[0].max(xs[1]) + POST_L,
        xs[0].min(xs[1]) + short[0] - POST_L,
    ];
    let mid_w = mid[1] - mid[0];
    let mid_t = ys[1] - ys[0] - short[1];
    for k in 0..2 {
        if xs[k] + POST_L - 0.01 > out_x[k] - slot_w / 2.0
            || out_x[k] + slot_w / 2.0 > xs[k] + short[0] - POST_L + 0.01
        {
            return Err(wrong("a slot runs past its well"));
        }
    }
    let c = RIM_C;
    // The ledge's edge, where the short strips' well ends.
    let end = xs[1] + short[0];
    let edge = Profile::polygon_wound(&[
        dvec2(end, ledge - c),
        dvec2(end + c, ledge),
        dvec2(end, ledge),
    ])
    .0;
    let across = Plane {
        origin: ys[1] * DVec3::Y,
        x: DVec3::X,
        y: DVec3::Z,
    };
    // The slot between the wells, and the floor's notch into each.
    let mx = (mid[0] + mid[1]) / 2.0;
    let y0 = ys[0] + short[1];
    let opening = pinch_chamfered(mid_w, -10.0, h, slot_r);
    let mut between = Slot::new(dvec2(mx, y0), DVec2::Y, mid_t, opening);
    between.inside = vec![(0.0, 1.0, floors[0]), (mid_t, -1.0, floors[1])];
    let [front_rim, back_rim, through] = between.cuts(draw)?.try_into().map_err(|_| Failed {
        doing: "strips",
        why: "the slot between the wells is three cuts".into(),
    })?;
    let [front, front_edge] = stack_well(draw, dvec2(xs[0], ys[0]), short, floors[0], h)?;
    let [over, over_edge] = stack_well(draw, dvec2(xs[1], ys[1]), long, ledge, h)?;
    // In an order brepkit cuts them in: the slot between the wells before
    // them, and its chamfers after them but before their rims'.
    let mut cuts = vec![
        through,
        front,
        well(
            draw,
            dvec2(xs[1], ys[1]),
            short[0],
            short[1],
            floors[1],
            h,
            0.0,
            0.0,
        )?,
        over,
        front_rim,
        back_rim,
        front_edge,
        over_edge,
        draw.extrude(&edge.on(across), -short[1])?,
    ];
    for (k, (start, way)) in [(0.0, 1.0), (y, -1.0)].into_iter().enumerate() {
        let (at, along) = (dvec2(out_x[k], start), way * DVec2::Y);
        cuts.extend(pinched(
            draw, at, along, WALL, slot_w, h, slot_r, floors[k], inset,
        )?);
    }
    let half = mid_t / 2.0;
    cuts.extend(notch_chamfered(
        draw,
        mid_w,
        half,
        inset,
        floors[0],
        dvec2(mid[1], y0),
        TOWARD_MINUS_Y,
    )?);
    cuts.extend(notch_chamfered(
        draw,
        mid_w,
        half,
        inset,
        floors[1],
        dvec2(mid[0], ys[1]),
        0.0,
    )?);
    carve(block(draw, x, y, h, CHAMFER_OUT)?, &cuts)
}
