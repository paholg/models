//! What the box inserts' trays are made of: wells for stacks, and pinch
//! slots to get the stacks out by.
//!
//! A tray is drawn from its own corner, z up from the bed: a block, less a
//! `well` for each stack, less the `cuts` of a `Slot` through a wall beside
//! it, and a `notch` where that slot goes down through the floor.
//!
//! This is what build123d first drew, as far as the projects here use it.

use glam::{DVec2, DVec3, dvec2, dvec3};

use crate::{
    Draw, Edge, EdgeKind, Failed, Outline, Placement, Plane, Profile, Region, Segment, Solid,
};

/// Well and pocket rims.
pub const RIM_C: f64 = 0.4;
/// Outside top and bottom edges.
pub const CHAMFER_OUT: f64 = 0.6;
/// Outside vertical corners.
pub const CHAMFER_CORNER: f64 = 1.0;
/// Inside corners and floor edges of wells.
pub const FILLET_R: f64 = 1.0;
/// The tops of walls, where `eased` rounds them.
pub const ROUND_TOP: f64 = 0.4;

/// An edge is sharp from this many degrees between its faces' normals, as
/// an audit has it, and if it's this long.
const SHARP: f64 = 65.0;
const SHARP_LENGTH: f64 = 0.01;

// Shapes

/// Corner to corner, either way round.
pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Profile {
    let (x0, x1) = (x0.min(x1), x0.max(x1));
    let (y0, y1) = (y0.min(y1), y0.max(y1));
    Profile::polygon(&[dvec2(x0, y0), dvec2(x1, y0), dvec2(x1, y1), dvec2(x0, y1)])
}

/// A rectangle from the origin, its corners cut off at 45°, c along each
/// side.
pub fn octagon(x: f64, y: f64, c: f64) -> Profile {
    let points = [
        (c, 0.0),
        (x - c, 0.0),
        (x, c),
        (x, y - c),
        (x - c, y),
        (c, y),
        (0.0, y - c),
        (0.0, c),
    ];
    Profile::polygon(&points.map(DVec2::from))
}

/// A shape with its corners at these points rounded by r: each between
/// two straight sides.
pub fn round_corners(shape: &Profile, corners: &[DVec2], r: f64) -> Profile {
    let end = |segment: &Segment| match *segment {
        Segment::Line { to }
        | Segment::Arc { to, .. }
        | Segment::Quadratic { to, .. }
        | Segment::Cubic { to, .. } => to,
    };
    let round = |outline: &Outline| {
        let n = outline.segments.len();
        let mut segments = Vec::new();
        let mut from = outline.start;
        let mut start = outline.start;
        for (i, segment) in outline.segments.iter().enumerate() {
            let to = end(segment);
            let after = &outline.segments[(i + 1) % n];
            let straight = |s: &Segment| matches!(s, Segment::Line { .. });
            let rounded = straight(segment)
                && straight(after)
                && corners.iter().any(|c| c.distance(to) < 1e-6);
            if !rounded {
                segments.push(*segment);
                from = to;
                continue;
            }
            let (back, on) = ((from - to).normalize(), (end(after) - to).normalize());
            let half = back.angle_to(on).abs() / 2.0;
            let reach = r / half.tan();
            let (a, b) = (to + reach * back, to + reach * on);
            segments.push(Segment::Line { to: a });
            segments.push(Segment::Arc {
                to: b,
                center: to + (back + on).normalize() * (r / half.sin()),
                clockwise: (-back).perp_dot(on) < 0.0,
            });
            // The outline's own start is a corner rounded: it starts after
            // it.
            if i == n - 1 {
                start = b;
            }
            from = to;
        }
        Outline { start, segments }
    };
    Profile {
        regions: shape
            .regions
            .iter()
            .map(|region| Region {
                outline: round(&region.outline),
                holes: region.holes.clone(),
            })
            .collect(),
    }
}

/// A plane on a wall's face at (x, y), facing `normal` level, its x across
/// the wall and its y up: so a profile drawn on it is a section across the
/// wall, z up. Across, it reads mirrored from one side to the other.
pub fn wall_plane(x: f64, y: f64, normal: DVec2) -> Plane {
    let normal = normal.extend(0.0);
    Plane {
        origin: dvec3(x, y, 0.0),
        x: DVec3::Z.cross(normal),
        y: DVec3::Z,
    }
}

/// Whether an edge sticks out, sharp.
fn sharp(edge: &Edge) -> bool {
    edge.convex == Some(true) && edge.turn >= SHARP && edge.length >= SHARP_LENGTH
}

/// The closed loops that edges make, end to end: each counter-clockwise,
/// and the widest first. Fails for edges that don't all close into loops, or
/// that are neither straight nor arcs.
fn loops(edges: &[Edge]) -> Result<Vec<Outline>, Failed> {
    let failed = |why: &str| Failed {
        doing: "ease",
        why: why.into(),
    };
    let flat = |p: DVec3| p.truncate();
    // An edge from one end to the other: its segment, drawn that way.
    let drawn = |edge: &Edge, back: bool| -> Result<Vec<Segment>, Failed> {
        let (from, to) = if back {
            (flat(edge.ends[1]), flat(edge.ends[0]))
        } else {
            (flat(edge.ends[0]), flat(edge.ends[1]))
        };
        let middle = flat(edge.middle);
        match edge.kind {
            EdgeKind::Line => Ok(vec![Segment::Line { to }]),
            EdgeKind::Arc if from.distance(to) < 1e-6 => {
                // A whole circle: there and back.
                let center = (from + middle) / 2.0;
                let half = |to| Segment::Arc {
                    to,
                    center,
                    clockwise: false,
                };
                Ok(vec![half(middle), half(to)])
            }
            EdgeKind::Arc => {
                // The circle through its ends and its middle.
                let (a, b) = (middle - from, to - from);
                let d = 2.0 * a.perp_dot(b);
                let center = from
                    + dvec2(
                        b.y * a.length_squared() - a.y * b.length_squared(),
                        a.x * b.length_squared() - b.x * a.length_squared(),
                    ) / d;
                Ok(vec![Segment::Arc {
                    to,
                    center,
                    clockwise: d < 0.0,
                }])
            }
            EdgeKind::Other => Err(failed("a foot's edge is neither straight nor an arc")),
        }
    };
    let mut left: Vec<&Edge> = edges.iter().collect();
    let mut found = Vec::new();
    while let Some(first) = left.pop() {
        let start = flat(first.ends[0]);
        let mut at = flat(first.ends[1]);
        let mut segments = drawn(first, false)?;
        while at.distance(start) > 1e-6 {
            let next = left
                .iter()
                .position(|e| e.ends.iter().any(|&end| flat(end).distance(at) < 1e-6))
                .ok_or_else(|| failed("the foot's edges don't close"))?;
            let edge = left.swap_remove(next);
            let back = flat(edge.ends[1]).distance(at) < 1e-6;
            segments.extend(drawn(edge, back)?);
            at = flat(edge.ends[usize::from(!back)]);
        }
        found.push(Outline { start, segments });
    }
    let mut found: Vec<(f64, Outline)> = found
        .into_iter()
        .map(|outline| {
            let whole = Profile {
                regions: vec![Region {
                    outline,
                    holes: Vec::new(),
                }],
            };
            // Its area as drawn says which way round it goes.
            let area = signed_area(&whole.regions[0].outline);
            let outline = if area < 0.0 {
                reversed(&whole.regions[0].outline)
            } else {
                whole
                    .regions
                    .into_iter()
                    .next()
                    .map(|r| r.outline)
                    .unwrap_or_else(|| unreachable!())
            };
            (area.abs(), outline)
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(found.into_iter().map(|(_, outline)| outline).collect())
}

fn end(segment: &Segment) -> DVec2 {
    match *segment {
        Segment::Line { to }
        | Segment::Arc { to, .. }
        | Segment::Quadratic { to, .. }
        | Segment::Cubic { to, .. } => to,
    }
}

/// An outline of lines and arcs' area: below zero if it runs clockwise.
fn signed_area(outline: &Outline) -> f64 {
    let mut area = 0.0;
    let mut from = outline.start;
    for segment in &outline.segments {
        let to = end(segment);
        area += from.perp_dot(to) / 2.0;
        if let Segment::Arc {
            center, clockwise, ..
        } = *segment
        {
            // The sliver between the arc and its chord.
            let (a, b) = (from - center, to - center);
            let mut sweep = a.perp_dot(b).atan2(a.dot(b));
            if clockwise && sweep > 0.0 {
                sweep -= std::f64::consts::TAU;
            } else if !clockwise && sweep < 0.0 {
                sweep += std::f64::consts::TAU;
            }
            area += a.length_squared() * (sweep - sweep.sin()) / 2.0;
        }
        from = to;
    }
    area
}

/// The same outline, the other way round.
fn reversed(outline: &Outline) -> Outline {
    let mut corners = vec![outline.start];
    corners.extend(outline.segments.iter().map(end));
    let segments = outline
        .segments
        .iter()
        .enumerate()
        .rev()
        .map(|(i, segment)| match *segment {
            Segment::Arc {
                center, clockwise, ..
            } => Segment::Arc {
                to: corners[i],
                center,
                clockwise: !clockwise,
            },
            _ => Segment::Line { to: corners[i] },
        })
        .collect();
    Outline {
        start: outline.start,
        segments,
    }
}

/// What to cut to chamfer round a body's foot by `c`: for each loop of the
/// foot's edges, at height `low`, a wedge all the way round it, outside its
/// outline and inside each of its holes. A kernel's own chamfer may not
/// manage a face with holes in it.
fn foot_cuts(draw: &Draw, edges: &[Edge], low: f64, c: f64) -> Result<Vec<Solid>, Failed> {
    let on = |outline: &Outline, z: f64| {
        let profile = Profile {
            regions: vec![Region {
                outline: outline.clone(),
                holes: Vec::new(),
            }],
        };
        profile.on(Plane {
            origin: z * DVec3::Z,
            ..Plane::XY
        })
    };
    let grown = |outline: &Outline, by: f64| -> Result<Outline, Failed> {
        let profile = Profile {
            regions: vec![Region {
                outline: outline.clone(),
                holes: Vec::new(),
            }],
        };
        match &profile.offset(by)?.regions[..] {
            [one] => Ok(one.outline.begun_near(outline.start)),
            _ => Err(Failed {
                doing: "ease",
                why: "a foot's outline doesn't keep its shape, chamfered".into(),
            }),
        }
    };
    let mut cuts = Vec::new();
    for (i, outline) in loops(edges)?.iter().enumerate() {
        if i == 0 {
            // Outside it: a ring, less what the chamfer leaves.
            let kept = draw.loft(&[on(&grown(outline, -c)?, low), on(outline, low + c)])?;
            let ring = draw.extrude(&on(&grown(outline, 1.0)?, low), c)?;
            cuts.push(ring.cut(&kept)?);
        } else {
            cuts.push(draw.loft(&[on(&grown(outline, c)?, low), on(outline, low + c)])?);
        }
    }
    Ok(cuts)
}

/// Edges in lots, each of those that join end to end, however far round:
/// rounded a lot at a time, they meet as one. A lot in parts doesn't go, as
/// one part's rounds end in stubs the next trips on.
fn joined(edges: &[Edge]) -> Vec<Vec<Edge>> {
    let touch = |a: &Edge, b: &Edge| {
        let ends = |e: &Edge| e.ends;
        ends(a)
            .iter()
            .any(|p| ends(b).iter().any(|q| p.distance(*q) < 1e-6))
    };
    let mut lots: Vec<Vec<Edge>> = Vec::new();
    for edge in edges {
        let (with, apart): (Vec<_>, Vec<_>) = lots
            .into_iter()
            .partition(|lot| lot.iter().any(|other| touch(edge, other)));
        let mut lot: Vec<Edge> = with.into_iter().flatten().collect();
        lot.push(*edge);
        lots = apart;
        lots.push(lot);
    }
    lots
}

/// A body with these edges of it, sharp ones that stick out, rounded by r:
/// all at once, or, should the kernel not manage that, a lot of joined ones
/// at a time. Held to how much rounding them should take off: a kernel has
/// handed back a solid that looked sound and wasn't.
fn rounded(body: &Solid, edges: &[Edge], r: f64) -> Result<Solid, Failed> {
    // Each is found again by its middle: a solid's edges are its own.
    let among = |lot: &[Edge]| {
        let middles: Vec<DVec3> = lot.iter().map(|e| e.middle).collect();
        move |edge: &Edge| middles.iter().any(|m| m.distance(edge.middle) < 1e-6)
    };
    let done = match body.fillet(r, among(edges)) {
        Ok(done) => done,
        Err(_) => {
            let mut done = body.clone();
            for lot in joined(edges) {
                done = done.fillet(r, among(&lot)).map_err(|failed| Failed {
                    doing: "ease",
                    why: format!(
                        "the {} edges joined to the one at {:.1} wouldn't round: {}",
                        lot.len(),
                        lot[0].middle,
                        failed.why
                    ),
                })?;
            }
            done
        }
    };
    // Between faces that turn by t, a round takes r² (tan(t/2) - t/2) off
    // its edge's length: a little less where rounds meet at a corner.
    let taken: f64 = edges
        .iter()
        .map(|edge| {
            let half = edge.turn.to_radians() / 2.0;
            r * r * (half.tan() - half) * edge.length
        })
        .sum();
    let took = body.measure()?.volume - done.measure()?.volume;
    if (took - taken).abs() > 0.05 * taken + 0.2 {
        return Err(Failed {
            doing: "ease",
            why: format!("rounding took {took:.3} mm³ off, not about {taken:.3}"),
        });
    }
    Ok(done)
}

/// A body cut square, with every sharp edge that sticks out eased, so that
/// they meet as one: those round its foot chamfered by `foot`, as a round
/// there would overhang, and the rest rounded by `top`. For a body whose
/// cuts make no chamfers of their own: with both, there are edges where the
/// two disagree.
///
/// But for the edges `own` picks, which whoever asks rounds some other way:
/// one a kernel can't.
///
/// The rounds are made first, and the foot cut after, by wedges drawn from
/// the square body's own foot: so a round runs down to the bed, and is cut
/// off with the rest. A kernel's own chamfer may not manage a foot with
/// holes in it.
pub fn eased(
    draw: &Draw,
    body: &Solid,
    top: f64,
    foot: f64,
    own: impl Fn(&Edge) -> bool,
) -> Result<Solid, Failed> {
    let low = body.bounds()?[0].z;
    let under = |edge: &Edge| {
        let points = edge.ends.iter().chain([&edge.middle]);
        points.into_iter().all(|p| p.z < low + 1e-4)
    };
    let (feet, rest): (Vec<Edge>, Vec<Edge>) = body
        .edges()?
        .into_iter()
        .filter(sharp)
        .partition(|edge| under(edge));
    let wedges = foot_cuts(draw, &feet, low, foot)?;
    let round: Vec<Edge> = rest.into_iter().filter(|edge| !own(edge)).collect();
    rounded(body, &round, top)?.cut_all(&wedges)
}

// Wells

/// A rectangular well, x by y from `at`, from its floor up past top: its
/// vertical corners and floor edges rounded by `FILLET_R`, and its floor's
/// front edge (y = 0) rounded by `front` instead where that's more, a scoop
/// to slide tiles up and out on, and the back one by `back`.
#[allow(clippy::too_many_arguments)]
pub fn well(
    draw: &Draw,
    at: DVec2,
    x: f64,
    y: f64,
    floor: f64,
    top: f64,
    front: f64,
    back: f64,
) -> Result<Solid, Failed> {
    scooped(draw, at, [x, y], floor, top, [front, back], false)
}

/// The same with x and y traded: y by x from `at`, scooped up its left
/// wall (x = 0) by `front` and its right by `back`.
#[allow(clippy::too_many_arguments)]
pub fn well_across(
    draw: &Draw,
    at: DVec2,
    x: f64,
    y: f64,
    floor: f64,
    top: f64,
    front: f64,
    back: f64,
) -> Result<Solid, Failed> {
    scooped(draw, at, [x, y], floor, top, [front, back], true)
}

/// A well, drawn as its section across its scoops and along `size[0]`:
/// which is along x, or `across`, along y.
fn scooped(
    draw: &Draw,
    at: DVec2,
    size: [f64; 2],
    floor: f64,
    top: f64,
    scoops: [f64; 2],
    across: bool,
) -> Result<Solid, Failed> {
    let ([x, y], [front, back]) = (size, scoops);
    let r = FILLET_R;
    let h = top + 1.0 - floor;
    let mut section = rect(0.0, 0.0, y, h);
    for (side, scoop) in [(0.0, front), (y, back)] {
        if scoop > r {
            section = round_corners(&section, &[dvec2(side, 0.0)], scoop);
        }
    }
    // Along x, the section's own x is y; across, it's x, and it's drawn
    // back along y, the other way from its plane's normal.
    let origin = dvec3(at.x, at.y, floor);
    let tool = if across {
        let plane = Plane {
            origin,
            x: DVec3::X,
            y: DVec3::Z,
        };
        draw.extrude(&section.on(plane), -x)?
    } else {
        let plane = Plane {
            origin,
            x: DVec3::Y,
            y: DVec3::Z,
        };
        draw.extrude(&section.on(plane), x)?
    };
    // As the well is along x: a point of one across, from its corner.
    let own = |p: DVec3| {
        let p = p - at.extend(0.0);
        if across { dvec3(p.y, p.x, p.z) } else { p }
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    // The ends' edges, and any floor edge along x that isn't a scoop.
    tool.fillet(r, |edge| {
        let (ends, middle) = (edge.ends.map(own), own(edge.middle));
        let in_end = [0.0, x]
            .iter()
            .any(|&end| near(middle.x, end) && ends.iter().all(|p| near(p.x, end)));
        let along = near(ends[0].y, ends[1].y) && near(ends[0].z, ends[1].z);
        let floor_edge = [(0.0, front), (y, back)].iter().any(|&(side, scoop)| {
            scoop <= r && along && near(middle.y, side) && near(middle.z, floor)
        });
        (in_end && middle.z < top) || floor_edge
    })
}

/// At a height, to draw from.
fn level(shape: &Profile, z: f64) -> crate::Placed {
    shape.clone().on(Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    })
}

/// An outline, h tall from z = 0, its edges chamfered round its foot and its
/// top: each side leaning in to them, corner to corner.
pub fn slab(draw: &Draw, outline: &Profile, h: f64, foot: f64, top: f64) -> Result<Solid, Failed> {
    draw.loft(&[
        level(&outline.spread(-foot)?, 0.0),
        level(outline, foot),
        level(outline, h - top),
        level(&outline.spread(-top)?, h),
    ])
}

/// A tray's body, from the origin: every outside edge chamfered, its top
/// ones by `top`.
pub fn block(draw: &Draw, x: f64, y: f64, h: f64, top: f64) -> Result<Solid, Failed> {
    slab(draw, &octagon(x, y, CHAMFER_CORNER), h, CHAMFER_OUT, top)
}

/// The body less each of the cuts in turn: one that fails says which it
/// was.
pub fn carve(body: Solid, cuts: &[Solid]) -> Result<Solid, Failed> {
    let mut body = body;
    for (i, cut) in cuts.iter().enumerate() {
        body = body.cut(cut).map_err(|failed| Failed {
            doing: failed.doing,
            why: format!("{}, of cut {i} of {}", failed.why, cuts.len()),
        })?;
    }
    Ok(body)
}

/// A 45° chamfer's cut round the edge of a hole whose outline, `face`, is
/// on a face of the part, which `plane` lies on: the part on the side its
/// normal points to, or for a `way` of -1, the other. The outline grown by
/// c, drawn in closing to the outline itself c in. It starts a little
/// outside the face, so as to cross it rather than lie on it. Each side
/// leans in, and they meet corner to corner.
pub fn flare(draw: &Draw, face: &Profile, c: f64, plane: Plane, way: f64) -> Result<Solid, Failed> {
    flared(draw, face, c, plane, way, None, false)
}

/// How round a slot's flare takes its opening's sharp corners to be, to
/// go round them as a cone, where a kernel's loft wants an arc at both ends
/// of it: where its round-over ends, an arc and a line moved apart don't
/// meet. Those corners are outside the part: in it, so small a cone would
/// be a sliver.
const FLARE_CORNER: f64 = 1e-3;

/// A flare, of no more than is `within` a shape on its face, which cuts
/// the outline square across.
pub fn flare_within(
    draw: &Draw,
    face: &Profile,
    c: f64,
    plane: Plane,
    way: f64,
    within: &Profile,
) -> Result<Solid, Failed> {
    flared(draw, face, c, plane, way, Some(within), false)
}

#[allow(clippy::too_many_arguments)]
fn flared(
    draw: &Draw,
    face: &Profile,
    c: f64,
    plane: Plane,
    way: f64,
    within: Option<&Profile>,
    round: bool,
) -> Result<Solid, Failed> {
    let out = 0.5;
    let at = |shape: &Profile, along: f64| {
        shape.clone().on(Plane {
            origin: plane.origin + way * along * plane.normal(),
            ..plane
        })
    };
    // Each side leaning in to its corners: or going round them, each
    // rounded a hair.
    let mut narrow = if round {
        face.offset(-FLARE_CORNER)?.offset(FLARE_CORNER)?
    } else {
        face.clone()
    };
    let mut wide = narrow.spread(c + out)?;
    if let Some(within) = within {
        wide = wide.intersection(within)?;
        narrow = narrow.intersection(within)?;
    }
    let (wide, narrow) = (at(&wide, -out), at(&narrow, c));
    // From the lower: a loft goes along its sections' normal.
    if way > 0.0 {
        draw.loft(&[wide, narrow])
    } else {
        draw.loft(&[narrow, wide])
    }
}

/// The chamfer round a well's rim, x by y from `at`, its corners rounded by
/// r, at the top of a body `top` high.
pub fn rim(
    draw: &Draw,
    at: DVec2,
    x: f64,
    y: f64,
    top: f64,
    c: f64,
    r: f64,
) -> Result<Solid, Failed> {
    let outline = Profile::rounded_rectangle(at + dvec2(x, y) / 2.0, dvec2(x, y), r);
    let plane = Plane {
        origin: top * DVec3::Z,
        ..Plane::XY
    };
    flare(draw, &outline, c, plane, -1.0)
}

// Pinch slots

/// The usual pinch slot's round-over at the top, and its floor's fillets.
pub const PINCH_TOP_R: f64 = 4.0;
const PINCH_FILLET: f64 = 3.0;

/// A pinch slot's opening, as a section across its wall, centered on x = 0:
/// w wide, from `bottom` up past `top`, where the wall rounds over into it
/// on a radius of r, which leaves it w + 2r wide at the top. Above the
/// part's foot, its floor's corners are filleted.
pub fn pinch(w: f64, bottom: f64, top: f64, r: f64) -> Profile {
    let half = w / 2.0;
    let over = |side: f64, to: DVec2| Segment::Arc {
        to,
        center: dvec2(side * (half + r), top - r),
        clockwise: true,
    };
    let line = |x: f64, y: f64| Segment::Line { to: dvec2(x, y) };
    let outline = Outline {
        start: dvec2(-half, bottom),
        segments: vec![
            line(half, bottom),
            line(half, top - r),
            over(1.0, dvec2(half + r, top)),
            line(half + r, top + 1.0),
            line(-half - r, top + 1.0),
            line(-half - r, top),
            over(-1.0, dvec2(-half, top - r)),
            line(-half, bottom),
        ],
    };
    let opening = Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    };
    if bottom > 0.0 {
        let corners = [dvec2(-half, bottom), dvec2(half, bottom)];
        round_corners(&opening, &corners, PINCH_FILLET)
    } else {
        opening
    }
}

/// How far past the top a chamfered slot's round-overs go.
pub const PAST: f64 = 0.002;

/// A pinch slot's opening whose faces are chamfered: the same, but that
/// its round-overs' arcs come a hair past `top`, to cross it. Where they
/// only touch it, the chamfer round them only touches the chamfer of the
/// wall's own top, all along a line, and brepkit can't cut there.
pub fn pinch_chamfered(w: f64, bottom: f64, top: f64, r: f64) -> Profile {
    pinch(w, bottom - PAST, top, r).moved(dvec2(0.0, PAST))
}

/// A pinch slot through one or more walls along a line: from `at`, along
/// `along`, a unit vector, for `depth`. The faces it crosses are each
/// (distance along it, which way the wall is from there: 1 on, -1 back),
/// chamfered by `CHAMFER_OUT` where they're `outside`, or by `RIM_C`, where
/// they're `inside` a well whose floor is at the third number, from the top
/// of its fillet into the wall up.
pub struct Slot {
    pub at: DVec2,
    pub along: DVec2,
    pub depth: f64,
    pub opening: Profile,
    pub outside: Vec<(f64, f64)>,
    pub inside: Vec<(f64, f64, f64)>,
    /// Without, only its faces' chamfers: something else cuts the opening.
    pub through: bool,
}

impl Slot {
    /// With no chamfers: for a body whose edges are `eased`.
    pub fn new(at: DVec2, along: DVec2, depth: f64, opening: Profile) -> Self {
        Self {
            at,
            along,
            depth,
            opening,
            outside: Vec::new(),
            inside: Vec::new(),
            through: true,
        }
    }

    fn plane(&self, d: f64, way: f64) -> Plane {
        let at = self.at + d * self.along;
        wall_plane(at.x, at.y, way * self.along)
    }

    /// What to cut for it, in this order: its faces' chamfers, and then
    /// its opening, through the wall and a little out of both its faces.
    /// brepkit won't cut a chamfer round an opening that's there.
    pub fn cuts(&self, draw: &Draw) -> Result<Vec<Solid>, Failed> {
        let mut out = Vec::new();
        for &(d, way) in &self.outside {
            let plane = self.plane(d, way);
            out.push(flared(
                draw,
                &self.opening,
                CHAMFER_OUT,
                plane,
                1.0,
                None,
                true,
            )?);
        }
        let [low, high] = self.opening.bounds();
        for &(d, way, floor) in &self.inside {
            // From where the floor's fillet into the wall ends: lower, it
            // would cut into that fillet beside the slot. A notch chamfers
            // the edge from there down. The opening's sides are upright
            // there, so the chamfer of what's above is it.
            let above = rect(low.x - 2.0, floor + FILLET_R, high.x + 2.0, high.y + 2.0);
            let plane = self.plane(d, way);
            out.push(flared(
                draw,
                &self.opening,
                RIM_C,
                plane,
                1.0,
                Some(&above),
                true,
            )?);
        }
        if self.through {
            let opening = self.opening.clone().on(self.plane(-0.5, 1.0));
            out.push(draw.extrude(&opening, self.depth + 1.0)?);
        }
        Ok(out)
    }
}

/// Where a pinch slot goes down through a well's floor, the floor is cut
/// back from it to inset inside the well, to get a fingertip under the
/// stack. In its own frame, the wall's inside face is y = 0, the well in +y,
/// the wall `through` thick, the opening from x = 0 to length: it's turned
/// by `turn` degrees, and moved to `at`. The notch's corners start where the
/// floor's fillet into the wall ends; it takes that fillet with it. Its
/// edges are left for `eased`.
pub fn notch(
    draw: &Draw,
    length: f64,
    through: f64,
    inset: f64,
    floor: f64,
    at: DVec2,
    turn: f64,
) -> Result<Solid, Failed> {
    let plan = round_corners(
        &rect(0.0, -through - 1.0, length, inset),
        &[dvec2(0.0, inset), dvec2(length, inset)],
        inset - FILLET_R,
    );
    draw.up(&plan.turned(turn).moved(at), -1.0, 1.0 + floor + FILLET_R)
}

/// The same notch, and the chamfers of its edges: its bottom edge, and the
/// floor's new top edge, as far as its fillet into the wall, and on up that
/// fillet at each end, to the wall, where the chamfer of the slot's own
/// edge begins (see `Slot`).
pub fn notch_chamfered(
    draw: &Draw,
    length: f64,
    through: f64,
    inset: f64,
    floor: f64,
    at: DVec2,
    turn: f64,
) -> Result<Vec<Solid>, Failed> {
    let plan = round_corners(
        &rect(0.0, -through - 1.0, length, inset),
        &[dvec2(0.0, inset), dvec2(length, inset)],
        inset - FILLET_R,
    );
    let level = |z: f64| Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    };
    // The floor's new edge, as far as its fillet into the wall: cut off
    // there, as the chamfer's own end would go on round the corner, into
    // that fillet beside the notch.
    let inner = rect(-inset, FILLET_R, length + inset, 2.0 * inset);
    // From there the edge goes up the fillet at each end, and the chamfer
    // with it: its section, running on a little out of the part, turned
    // about the fillet's axis.
    let (c, out) = (RIM_C, 0.5);
    let across = Plane {
        origin: FILLET_R * DVec3::Y,
        x: DVec3::X,
        y: DVec3::Z,
    };
    let axis = dvec3(0.0, FILLET_R, floor + FILLET_R);
    let mut cuts = vec![
        draw.up(&plan, -1.0, 1.0 + floor + FILLET_R)?,
        flare(draw, &plan, CHAMFER_OUT, level(0.0), 1.0)?,
        flared(draw, &plan, RIM_C, level(floor), -1.0, Some(&inner), false)?,
    ];
    for (x, way) in [(0.0, 1.0), (length, -1.0)] {
        let section = Profile::polygon_wound(&[
            dvec2(x - way * (c + out), floor + out),
            dvec2(x + way * out, floor + out),
            dvec2(x + way * out, floor - c - out),
        ])
        .0;
        cuts.push(draw.revolve(&section.on(across), axis, -DVec3::X, 90.0)?);
    }
    let place = Placement::moved(at.extend(0.0)) * Placement::turned(DVec3::Z, turn);
    cuts.iter().map(|cut| cut.placed(&place)).collect()
}

/// Turning a notch's frame: the well in -y, in +x, and in -x.
pub const TOWARD_MINUS_Y: f64 = 180.0;
pub const TOWARD_PLUS_X: f64 = -90.0;
pub const TOWARD_MINUS_X: f64 = 90.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinch_slot_opens_as_build123ds_does() {
        // Open at the bottom, and with a floor.
        let low = pinch(20.0, -10.0, 34.0, PINCH_TOP_R);
        assert!((low.area().unwrap() - 914.867).abs() < 1e-3);
        let [lo, hi] = low.bounds();
        assert!(lo.distance(dvec2(-14.0, -10.0)) < 1e-6 && hi.distance(dvec2(14.0, 35.0)) < 1e-6);
        let high = pinch(20.0, 22.0, 34.0, 4.0);
        assert!(
            (high.area().unwrap() - 271.004).abs() < 1e-3,
            "{:?}",
            high.area()
        );
    }

    #[test]
    fn corners_are_rounded_in_or_out() {
        let square = rect(0.0, 0.0, 4.0, 4.0);
        let round = round_corners(&square, &[dvec2(4.0, 4.0), dvec2(0.0, 0.0)], 1.0);
        let lost = 2.0 * (1.0 - std::f64::consts::FRAC_PI_4);
        assert!((round.area().unwrap() - (16.0 - lost)).abs() < 1e-9);
        assert_eq!(round_corners(&square, &[dvec2(9.0, 9.0)], 1.0), square);
    }
}
