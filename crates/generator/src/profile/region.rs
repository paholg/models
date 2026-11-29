//! Regions with holes, and their booleans and offsets, on cavalier_contours:
//! lines and arcs only, which stay lines and arcs.
//!
//! cavalier_contours has booleans only between two closed polylines that
//! don't touch themselves, and a `Shape` (outlines and holes) that can only
//! be offset. So this is what is ours to do:
//!
//! * which hole belongs to which outline, across a boolean;
//! * taking apart what cavalier returns as one polyline that touches itself
//!   at a point, since it won't take that back;
//! * dropping what it returns of no area, and the vertices it leaves along
//!   a line or an arc;
//! * offsets, as each loop's own, put together with booleans.
//!
//! Nothing here is checked: cavalier is at times grossly wrong where
//! outlines come within about 1e-5 of each other, and says nothing. `ops`
//! does everything more than one way, and compares.

#[cfg(test)]
use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{
    BooleanOp, BooleanResultInfo, CoincidentSegmentBehavior, PlineBooleanOptions,
    PlineOffsetOptions, PlineSource, PlineSourceMut, PlineVertex, Polyline, TouchingLoopBehavior,
    seg_arc_radius_and_center, seg_midpoint,
};
use cavalier_contours::shape_algorithms::{Shape, ShapeOffsetOptions};

pub(super) type Pl = Polyline<f64>;

/// What went wrong, in words: `ops` says what was being done.
pub(super) type R<T> = Result<T, String>;

/// One outline and the holes in it. All of them counter-clockwise here; the
/// holes are turned clockwise only for cavalier's `Shape`. A hole may touch
/// its outline, or another hole, at a point.
#[derive(Clone, Debug)]
pub(super) struct Island {
    pub outer: Pl,
    pub holes: Vec<Pl>,
}

impl Island {
    fn simple(outer: Pl) -> Self {
        Island {
            outer,
            holes: Vec::new(),
        }
    }
}

/// Islands that don't overlap each other, though they may touch at a point.
#[derive(Clone, Debug, Default)]
pub(super) struct Region {
    pub islands: Vec<Island>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rel {
    Disjoint,
    AInB,
    BInA,
    Same,
    Cross,
}

struct B2 {
    pos: Vec<Pl>,
    neg: Vec<Pl>,
    rel: Rel,
}

/// Below this area a result polyline is dropped. cavalier's default leaves
/// the edge two outlines share in their union, as an outline of no area.
const COLLAPSED: f64 = 1e-8;

/// How far apart two vertices of a result may be and still be one.
const SAME: f64 = 1e-7;

pub(super) fn ccw(mut p: Pl) -> Pl {
    if p.area() < 0.0 {
        p.invert_direction_mut();
    }
    p
}

pub(super) fn pline(vertices: &[PlineVertex<f64>]) -> Pl {
    let mut p = Polyline::new_closed();
    for &v in vertices {
        p.add_vertex(v);
    }
    p
}

/// Each island in turn, as whatever it becomes.
fn each(islands: Vec<Island>, mut f: impl FnMut(Island) -> R<Vec<Island>>) -> R<Vec<Island>> {
    let mut out = Vec::with_capacity(islands.len());
    for island in islands {
        out.extend(f(island)?);
    }
    Ok(out)
}

/// Whether b, between a and c, can go: all three along one line, or one arc
/// of under half a turn. Returns a's new bulge.
fn redundant(a: PlineVertex<f64>, b: PlineVertex<f64>, c: PlineVertex<f64>) -> Option<f64> {
    if a.bulge_is_zero() && b.bulge_is_zero() {
        let (ab, ac) = (b.pos() - a.pos(), c.pos() - a.pos());
        let length = ac.length();
        let along = ab.dot(ac) / length;
        let off = ab.perp_dot(ac) / length;
        return (length > SAME && off.abs() < SAME && along > 0.0 && along < length).then_some(0.0);
    }
    if a.bulge_is_zero() || b.bulge_is_zero() || (a.bulge > 0.0) != (b.bulge > 0.0) {
        return None;
    }
    let (r1, c1) = seg_arc_radius_and_center(a, b);
    let (r2, c2) = seg_arc_radius_and_center(b, c);
    let sweep = 4.0 * (a.bulge.atan() + b.bulge.atan());
    ((r1 - r2).abs() < SAME && (c1 - c2).length() < SAME && sweep.abs() < std::f64::consts::PI)
        .then(|| (sweep / 4.0).tan())
}

/// A loop without the vertices it doesn't need: those along a line or an
/// arc, where the outlines it came of crossed or began. cavalier's own
/// `remove_redundant` takes three points for a line by the area between
/// them, so loses short edges, and panics on a loop of no area.
pub(super) fn tidy(p: Pl) -> Pl {
    let mut out: Vec<PlineVertex<f64>> = Vec::with_capacity(p.vertex_count());
    for x in p.iter_vertexes() {
        if out
            .last()
            .is_some_and(|last| (last.pos() - x.pos()).length() < SAME)
        {
            continue;
        }
        out.push(x);
        while out.len() >= 3 {
            let n = out.len();
            let Some(bulge) = redundant(out[n - 3], out[n - 2], out[n - 1]) else {
                break;
            };
            out[n - 3].bulge = bulge;
            out.remove(n - 2);
        }
    }
    // And across the loop's start.
    loop {
        let n = out.len();
        if n < 3 {
            break;
        }
        if (out[n - 1].pos() - out[0].pos()).length() < SAME {
            out.pop();
        } else if let Some(bulge) = redundant(out[n - 2], out[n - 1], out[0]) {
            out[n - 2].bulge = bulge;
            out.pop();
        } else if let Some(bulge) = redundant(out[n - 1], out[0], out[1]) {
            out[n - 1].bulge = bulge;
            out.remove(0);
        } else {
            break;
        }
    }
    pline(&out)
}

/// A loop that touches itself at points, as the loops it is of: cavalier
/// returns the union of two outlines that touch at a point as one, and an
/// outline less one that touches it from inside, but takes neither back.
fn unpinch(p: Pl, eps: f64) -> Vec<Pl> {
    let mut todo = vec![p.iter_vertexes().collect::<Vec<_>>()];
    let mut out = Vec::new();
    while let Some(v) = todo.pop() {
        let mut order: Vec<usize> = (0..v.len()).collect();
        order.sort_by(|&a, &b| v[a].x.total_cmp(&v[b].x));
        let mut pair = None;
        'find: for (k, &i) in order.iter().enumerate() {
            for &j in &order[k + 1..] {
                if v[j].x - v[i].x > eps {
                    break;
                }
                // Not neighbors: those are an edge too short to matter.
                let between = i.abs_diff(j);
                if (v[j].y - v[i].y).abs() <= eps && between > 1 && between < v.len() - 1 {
                    pair = Some((i.min(j), i.max(j)));
                    break 'find;
                }
            }
        }
        match pair {
            Some((i, j)) => {
                todo.push(v[i..j].to_vec());
                todo.push([&v[j..], &v[..i]].concat());
            }
            None => out.push(pline(&v)),
        }
    }
    out
}

/// What cavalier returned, as loops that don't touch themselves, each
/// counter-clockwise: those that add, and those that take away.
fn loops(returned: Vec<Pl>, eps: f64) -> (Vec<Pl>, Vec<Pl>) {
    let (mut pos, mut neg) = (Vec::new(), Vec::new());
    for p in returned {
        for part in unpinch(ccw(p), eps) {
            let area = part.area();
            if area.abs() <= COLLAPSED || part.vertex_count() < 2 {
                continue;
            }
            // Within a loop that adds, a part the other way around is a
            // hole that touches it.
            if area > 0.0 {
                pos.push(tidy(part));
            } else {
                neg.push(tidy(ccw(part)));
            }
        }
    }
    (pos, neg)
}

pub(super) fn bbox(p: &Pl) -> Option<[f64; 4]> {
    p.extents().map(|e| [e.min_x, e.min_y, e.max_x, e.max_y])
}

fn apart(a: &Pl, b: &Pl) -> bool {
    // An empty one goes to cavalier, which says so.
    let (Some(a), Some(b)) = (bbox(a), bbox(b)) else {
        return false;
    };
    // A margin, so that touching outlines still go to cavalier.
    let m = 1e-3;
    a[2] + m < b[0] || b[2] + m < a[0] || a[3] + m < b[1] || b[3] + m < a[1]
}

/// A boolean of two closed polylines, both counter-clockwise, as cavalier
/// does it; what comes back turned counter-clockwise too.
fn b2(a: &Pl, b: &Pl, op: BooleanOp, eps: f64) -> R<B2> {
    if apart(a, b) {
        let pos = match op {
            BooleanOp::Or => vec![a.clone(), b.clone()],
            BooleanOp::Not => vec![a.clone()],
            _ => Vec::new(),
        };
        return Ok(B2 {
            pos,
            neg: Vec::new(),
            rel: Rel::Disjoint,
        });
    }
    let options = PlineBooleanOptions {
        collapsed_area_eps: Some(COLLAPSED),
        pos_equal_eps: eps,
        ..Default::default()
    };
    let r = a.boolean_opt(b, op, &options);
    let rel = match r.result_info {
        BooleanResultInfo::InvalidInput => {
            return Err("an outline that isn't closed, or is empty".into());
        }
        BooleanResultInfo::Pline1InsidePline2 => Rel::AInB,
        BooleanResultInfo::Pline2InsidePline1 => Rel::BInA,
        BooleanResultInfo::Disjoint => Rel::Disjoint,
        BooleanResultInfo::Overlapping => Rel::Same,
        BooleanResultInfo::Intersected => Rel::Cross,
    };
    if rel != Rel::Cross {
        // The outlines themselves, whole.
        return Ok(B2 {
            pos: r.pos_plines.into_iter().map(|p| ccw(p.pline)).collect(),
            neg: r.neg_plines.into_iter().map(|p| ccw(p.pline)).collect(),
            rel,
        });
    }
    let (mut pos, mut neg) = loops(r.pos_plines.into_iter().map(|p| p.pline).collect(), eps);
    let (more_neg, _) = loops(r.neg_plines.into_iter().map(|p| p.pline).collect(), eps);
    neg.extend(more_neg);
    // Biggest first: the union of two that overlap is the first.
    pos.sort_by(|a, b| b.area().total_cmp(&a.area()));
    Ok(B2 { pos, neg, rel })
}

/// Whether a loop is inside another, given they don't cross: by a point of
/// it that isn't a vertex, as they may touch at those.
fn inside(outer: &Pl, p: &Pl) -> bool {
    outer.winding_number(seg_midpoint(p.at(0), p.at(1))) != 0
}

/// Pieces, each with those of the holes that are in it.
fn pieces(pos: Vec<Pl>, holes: Vec<Pl>) -> Vec<Island> {
    let mut new: Vec<Island> = pos.into_iter().map(Island::simple).collect();
    for h in holes {
        if let Some(n) = new.iter_mut().find(|n| inside(&n.outer, &h)) {
            n.holes.push(h);
        }
    }
    new
}

/// A piece with a hole taken out of it. The hole doesn't cross the holes the
/// piece already has.
fn cut_piece(mut pc: Island, h: &Pl, eps: f64) -> R<Vec<Island>> {
    let r = b2(&pc.outer, h, BooleanOp::Not, eps)?;
    Ok(match r.rel {
        Rel::Disjoint => vec![pc],
        Rel::BInA => {
            pc.holes.push(h.clone());
            vec![pc]
        }
        Rel::AInB | Rel::Same => Vec::new(),
        Rel::Cross => {
            pc.holes.extend(r.neg);
            pieces(r.pos, pc.holes)
        }
    })
}

/// An island with one more hole, which is inside its outline but may cross
/// its holes: it's merged with those it reaches. Where they close around
/// what's left, that is an island of its own.
fn add_hole(isl: Island, p: &Pl, eps: f64) -> R<Vec<Island>> {
    let mut u = p.clone();
    let mut keep = Vec::new();
    let mut pockets: Vec<Island> = Vec::new();
    for h in isl.holes {
        if apart(&u, &h) {
            keep.push(h);
            continue;
        }
        pockets = each(pockets, |k| sub_simple(k, &h, eps))?;
        let r = b2(&u, &h, BooleanOp::Or, eps)?;
        match r.rel {
            Rel::Disjoint => keep.push(h),
            Rel::AInB => u = h,
            Rel::BInA | Rel::Same => {}
            Rel::Cross => {
                let mut pos = r.pos.into_iter();
                u = pos
                    .next()
                    .ok_or("two holes that cross came to nothing together")?;
                // Touching at a point: two holes still.
                keep.extend(pos);
                pockets.extend(r.neg.into_iter().map(Island::simple));
            }
        }
    }
    // A hole kept before a pocket closed around it is the pocket's.
    let (within, mut keep): (Vec<Pl>, Vec<Pl>) = keep
        .into_iter()
        .partition(|h| pockets.iter().any(|k| inside(&k.outer, h)));
    for h in &within {
        pockets = each(pockets, |k| sub_simple(k, h, eps))?;
    }
    keep.push(u);
    let mut out = vec![Island {
        outer: isl.outer,
        holes: keep,
    }];
    out.extend(pockets);
    Ok(out)
}

/// An island less a simple outline.
fn sub_simple(isl: Island, p: &Pl, eps: f64) -> R<Vec<Island>> {
    let r = b2(&isl.outer, p, BooleanOp::Not, eps)?;
    match r.rel {
        Rel::Disjoint => Ok(vec![isl]),
        Rel::AInB | Rel::Same => Ok(Vec::new()),
        Rel::BInA => add_hole(isl, p, eps),
        Rel::Cross => {
            let mut out: Vec<Island> = r.pos.into_iter().map(Island::simple).collect();
            for h in &isl.holes {
                out = each(out, |pc| cut_piece(pc, h, eps))?;
            }
            // What of the outline touches the island's from inside is a
            // hole in it.
            for n in &r.neg {
                out = each(out, |pc| {
                    if inside(&pc.outer, n) {
                        add_hole(pc, n, eps)
                    } else {
                        Ok(vec![pc])
                    }
                })?;
            }
            Ok(out)
        }
    }
}

/// What of an island is inside a simple outline.
fn and_simple(isl: &Island, p: &Pl, eps: f64) -> R<Vec<Island>> {
    let r = b2(&isl.outer, p, BooleanOp::And, eps)?;
    let mut out: Vec<Island> = r.pos.into_iter().map(Island::simple).collect();
    for h in &isl.holes {
        out = each(out, |pc| cut_piece(pc, h, eps))?;
    }
    Ok(out)
}

fn sub_island(a: Island, b: &Island, eps: f64) -> R<Vec<Island>> {
    let mut out = Vec::new();
    for h in &b.holes {
        out.extend(and_simple(&a, h, eps)?);
    }
    out.extend(sub_simple(a, &b.outer, eps)?);
    Ok(out)
}

/// Whether an outline is in one of these holes.
fn in_a_hole(holes: &[Pl], outer: &Pl, eps: f64) -> R<bool> {
    for h in holes {
        if apart(h, outer) {
            continue;
        }
        let shared: f64 = b2(h, outer, BooleanOp::And, eps)?
            .pos
            .iter()
            .map(|p| p.area())
            .sum();
        if shared > outer.area() - 1e-7 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Two islands as one, or None where they stay two.
fn union_islands(a: &Island, b: &Island, eps: f64) -> R<Option<Island>> {
    let r = b2(&a.outer, &b.outer, BooleanOp::Or, eps)?;
    let (outer, mut holes) = match r.rel {
        Rel::Disjoint => return Ok(None),
        Rel::Cross => {
            if r.pos.len() != 1 {
                // Touching at a point: two still.
                return Ok(None);
            }
            (r.pos.into_iter().next().unwrap(), r.neg)
        }
        Rel::BInA => {
            if in_a_hole(&a.holes, &b.outer, eps)? {
                return Ok(None);
            }
            (a.outer.clone(), Vec::new())
        }
        Rel::AInB => {
            if in_a_hole(&b.holes, &a.outer, eps)? {
                return Ok(None);
            }
            (b.outer.clone(), Vec::new())
        }
        Rel::Same => (a.outer.clone(), Vec::new()),
    };
    for h in &a.holes {
        holes.extend(b2(h, &b.outer, BooleanOp::Not, eps)?.pos);
        for hb in &b.holes {
            holes.extend(b2(h, hb, BooleanOp::And, eps)?.pos);
        }
    }
    for hb in &b.holes {
        holes.extend(b2(hb, &a.outer, BooleanOp::Not, eps)?.pos);
    }
    Ok(Some(Island { outer, holes }))
}

impl Region {
    /// From loops that don't cross, whichever way they turn: each hole goes
    /// to the smallest outline around it.
    fn from_loops(outers: Vec<Pl>, holes: Vec<Pl>, eps: f64) -> Self {
        let (outers, _) = loops(outers, eps);
        let (holes, _) = loops(holes, eps);
        let mut islands: Vec<Island> = outers.into_iter().map(Island::simple).collect();
        islands.sort_by(|a, b| a.outer.area().total_cmp(&b.outer.area()));
        for h in holes {
            if let Some(i) = islands.iter_mut().find(|i| inside(&i.outer, &h)) {
                i.holes.push(h);
            }
        }
        Region { islands }
    }

    pub fn union(&self, other: &Region, eps: f64) -> R<Region> {
        let mut islands = self.islands.clone();
        for b in &other.islands {
            let mut cur = b.clone();
            let mut out = Vec::with_capacity(islands.len() + 1);
            for a in islands {
                if apart(&a.outer, &cur.outer) {
                    out.push(a);
                    continue;
                }
                match union_islands(&a, &cur, eps)? {
                    Some(m) => cur = m,
                    None => out.push(a),
                }
            }
            out.push(cur);
            islands = out;
        }
        Ok(Region { islands })
    }

    pub fn difference(&self, other: &Region, eps: f64) -> R<Region> {
        let mut islands = self.islands.clone();
        for b in &other.islands {
            islands = each(islands, |a| sub_island(a, b, eps))?;
        }
        Ok(Region { islands })
    }

    pub fn intersection(&self, other: &Region, eps: f64) -> R<Region> {
        let mut islands = Vec::new();
        for a in &self.islands {
            for b in &other.islands {
                let mut out = and_simple(a, &b.outer, eps)?;
                for h in &b.holes {
                    out = each(out, |pc| sub_simple(pc, h, eps))?;
                }
                islands.extend(out);
            }
        }
        Ok(Region { islands })
    }

    /// One loop, grown or shrunk. Grown, it may close around holes.
    fn offset_loop(p: &Pl, d: f64, eps: f64) -> Region {
        let options = PlineOffsetOptions {
            pos_equal_eps: eps,
            // Where what's left touches itself at a point, or along a line
            // of no width, it comes apart there.
            touching_loop_behavior: TouchingLoopBehavior::Separate,
            coincident_segment_behavior: CoincidentSegmentBehavior::Discard,
            ..Default::default()
        };
        let (mut outers, mut holes) = (Vec::new(), Vec::new());
        for r in p.parallel_offset_opt(-d, &options) {
            if r.area() > 0.0 {
                outers.push(r);
            } else if d > 0.0 {
                holes.push(r);
            }
        }
        Region::from_loops(outers, holes, eps)
    }

    /// Grown by `d`, or shrunk by a negative one, with round joins, the only
    /// kind cavalier has: as each loop's own offset, put together. An island
    /// shrunk is its outline shrunk less its holes grown, and grown the
    /// other way about.
    pub fn offset_by_loops(&self, d: f64, eps: f64) -> R<Region> {
        let mut out = Region::default();
        for island in &self.islands {
            let mut r = Self::offset_loop(&island.outer, d, eps);
            for h in &island.holes {
                r = r.difference(&Self::offset_loop(h, -d, eps), eps)?;
            }
            if d > 0.0 {
                out = out.union(&r, eps)?;
            } else {
                out.islands.extend(r.islands);
            }
        }
        Ok(out)
    }

    /// The same, as cavalier's `Shape` does it, all loops at once.
    pub fn offset_by_shape(&self, d: f64, eps: f64) -> Region {
        let shape = Shape::from_plines(self.islands.iter().flat_map(|i| {
            std::iter::once(i.outer.clone()).chain(i.holes.iter().map(|h| {
                let mut h = h.clone();
                h.invert_direction_mut();
                h
            }))
        }));
        let options = ShapeOffsetOptions {
            pos_equal_eps: eps,
            ..Default::default()
        };
        let r = shape.parallel_offset(-d, &options);
        Region::from_loops(
            r.ccw_plines.into_iter().map(|p| p.polyline).collect(),
            r.cw_plines.into_iter().map(|p| p.polyline).collect(),
            eps,
        )
    }

    pub fn area(&self) -> f64 {
        self.islands
            .iter()
            .map(|i| i.outer.area() - i.holes.iter().map(|h| h.area()).sum::<f64>())
            .sum()
    }

    /// The length of every outline and hole.
    pub fn perimeter(&self) -> f64 {
        self.loops().map(|p| p.path_length()).sum()
    }

    #[cfg(test)]
    pub fn contains(&self, at: Vector2<f64>) -> bool {
        self.islands.iter().any(|i| {
            i.outer.winding_number(at) != 0 && i.holes.iter().all(|h| h.winding_number(at) == 0)
        })
    }

    pub fn loops(&self) -> impl Iterator<Item = &Pl> {
        self.islands
            .iter()
            .flat_map(|i| std::iter::once(&i.outer).chain(i.holes.iter()))
    }
}
