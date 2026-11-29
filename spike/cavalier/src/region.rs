//! A region with holes, and its booleans and offsets, on top of
//! cavalier_contours: what `generator`'s `Profile` would sit on.
//!
//! cavalier_contours 0.9.0 has booleans only between two closed polylines
//! that don't touch themselves, and a `Shape` (outlines and holes) that can
//! only be offset. So this file is what is ours to do:
//!
//! * which hole belongs to which outline, across a boolean;
//! * taking apart what cavalier returns as one polyline that touches itself
//!   at a point, since it won't take that back;
//! * dropping what it returns of no area, and the vertices it leaves along
//!   a line or an arc;
//! * offsets, as each loop's own, put together with booleans.

use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{
    seg_arc_radius_and_center, seg_midpoint, BooleanOp, BooleanResultInfo,
    CoincidentSegmentBehavior, PlineBooleanOptions, PlineOffsetOptions, PlineSource,
    PlineSourceMut, PlineVertex, Polyline, TouchingLoopBehavior,
};
use cavalier_contours::shape_algorithms::{Shape, ShapeOffsetOptions};

pub type Pl = Polyline<f64>;

/// One outline and the holes in it. All of them counter-clockwise here; the
/// holes are turned clockwise only for cavalier's `Shape`. A hole may touch
/// its outline, or another hole, at a point.
#[derive(Clone, Debug)]
pub struct Island {
    pub outer: Pl,
    pub holes: Vec<Pl>,
}

impl Island {
    pub fn simple(outer: Pl) -> Self {
        Island {
            outer,
            holes: Vec::new(),
        }
    }
}

/// Islands that don't overlap each other, though they may touch at a point.
#[derive(Clone, Debug, Default)]
pub struct Region {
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

thread_local! {
    /// Below this area a result polyline is dropped (cavalier's
    /// `collapsed_area_eps`). None is cavalier's default, which leaves the
    /// edge two outlines share in their union, as an outline of no area.
    pub static COLLAPSED: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(Some(1e-8)) };
    /// How offsets are done: 0 each loop offset alone, as a polyline, and
    /// put together with booleans; 1 by cavalier's `Shape`, all loops at
    /// once; 2 as 0, with cavalier's options to take apart what touches
    /// itself.
    pub static OFFSETS: std::cell::Cell<u8> = const { std::cell::Cell::new(2) };
    /// How results have their redundant vertices removed: 0 not at all, 1
    /// by us, 2 by cavalier's `remove_redundant`.
    pub static TIDY: std::cell::Cell<u8> = const { std::cell::Cell::new(1) };
    /// Whether results that touch themselves at a point are taken apart
    /// there.
    pub static UNPINCH: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    /// cavalier's `pos_equal_eps`, for booleans and offsets alike; 1e-5 is
    /// its default.
    pub static POS_EPS: std::cell::Cell<f64> = const { std::cell::Cell::new(1e-5) };
}

fn ccw(mut p: Pl) -> Pl {
    if p.area() < 0.0 {
        p.invert_direction_mut();
    }
    p
}

fn pline(vertices: &[PlineVertex<f64>]) -> Pl {
    let mut p = Polyline::new_closed();
    for &v in vertices {
        p.add_vertex(v);
    }
    p
}

/// How far apart two vertices of a result may be and still be one.
const SAME: f64 = 1e-7;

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
fn tidy(p: Pl) -> Pl {
    match TIDY.get() {
        0 => return p,
        2 => return p.remove_redundant(POS_EPS.get()).unwrap_or(p),
        _ => {}
    }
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
fn unpinch(p: Pl) -> Vec<Pl> {
    if !UNPINCH.get() {
        return vec![p];
    }
    let eps = POS_EPS.get();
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
fn loops(returned: Vec<Pl>, adds: bool) -> (Vec<Pl>, Vec<Pl>) {
    let eps = COLLAPSED.get().unwrap_or(0.0);
    let (mut pos, mut neg) = (Vec::new(), Vec::new());
    for p in returned {
        for part in unpinch(ccw(p)) {
            let area = part.area();
            if area.abs() <= eps || part.vertex_count() < 2 {
                continue;
            }
            // Within a loop that adds, a part the other way around is a
            // hole that touches it.
            if (area > 0.0) == adds {
                pos.push(tidy(ccw(part)));
            } else {
                neg.push(tidy(ccw(part)));
            }
        }
    }
    (pos, neg)
}

fn bbox(p: &Pl) -> [f64; 4] {
    let e = p.extents().expect("empty polyline");
    [e.min_x, e.min_y, e.max_x, e.max_y]
}

fn apart(a: &Pl, b: &Pl) -> bool {
    let (a, b) = (bbox(a), bbox(b));
    // A margin, so that touching outlines still go to cavalier.
    let m = 1e-3;
    a[2] + m < b[0] || b[2] + m < a[0] || a[3] + m < b[1] || b[3] + m < a[1]
}

/// A boolean of two closed polylines, both counter-clockwise, as cavalier
/// does it; what comes back turned counter-clockwise too.
fn b2(a: &Pl, b: &Pl, op: BooleanOp) -> B2 {
    if apart(a, b) {
        let pos = match op {
            BooleanOp::Or => vec![a.clone(), b.clone()],
            BooleanOp::Not => vec![a.clone()],
            _ => Vec::new(),
        };
        return B2 {
            pos,
            neg: Vec::new(),
            rel: Rel::Disjoint,
        };
    }
    let options = PlineBooleanOptions {
        collapsed_area_eps: COLLAPSED.get(),
        pos_equal_eps: POS_EPS.get(),
        ..Default::default()
    };
    let r = a.boolean_opt(b, op, &options);
    let rel = match r.result_info {
        BooleanResultInfo::InvalidInput => panic!("cavalier: invalid input"),
        BooleanResultInfo::Pline1InsidePline2 => Rel::AInB,
        BooleanResultInfo::Pline2InsidePline1 => Rel::BInA,
        BooleanResultInfo::Disjoint => Rel::Disjoint,
        BooleanResultInfo::Overlapping => Rel::Same,
        BooleanResultInfo::Intersected => Rel::Cross,
    };
    if rel != Rel::Cross {
        // The outlines themselves, whole.
        return B2 {
            pos: r.pos_plines.into_iter().map(|p| ccw(p.pline)).collect(),
            neg: r.neg_plines.into_iter().map(|p| ccw(p.pline)).collect(),
            rel,
        };
    }
    let (mut pos, mut neg) = loops(r.pos_plines.into_iter().map(|p| p.pline).collect(), true);
    let (more_neg, _) = loops(r.neg_plines.into_iter().map(|p| p.pline).collect(), true);
    neg.extend(more_neg);
    // Biggest first: the union of two that overlap is the first.
    pos.sort_by(|a, b| b.area().total_cmp(&a.area()));
    B2 { pos, neg, rel }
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
fn cut_piece(mut pc: Island, h: &Pl) -> Vec<Island> {
    let r = b2(&pc.outer, h, BooleanOp::Not);
    match r.rel {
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
    }
}

/// An island with one more hole, which is inside its outline but may cross
/// its holes: it's merged with those it reaches. Where they close around
/// what's left, that is an island of its own.
fn add_hole(isl: Island, p: &Pl) -> Vec<Island> {
    let mut u = p.clone();
    let mut keep = Vec::new();
    let mut pockets: Vec<Island> = Vec::new();
    for h in isl.holes {
        if apart(&u, &h) {
            keep.push(h);
            continue;
        }
        pockets = pockets
            .into_iter()
            .flat_map(|k| sub_simple(k, &h))
            .collect();
        let r = b2(&u, &h, BooleanOp::Or);
        match r.rel {
            Rel::Disjoint => keep.push(h),
            Rel::AInB => u = h,
            Rel::BInA | Rel::Same => {}
            Rel::Cross => {
                let mut pos = r.pos.into_iter();
                u = pos.next().expect("union of crossing outlines is empty");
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
        pockets = pockets.into_iter().flat_map(|k| sub_simple(k, h)).collect();
    }
    keep.push(u);
    let mut out = vec![Island {
        outer: isl.outer,
        holes: keep,
    }];
    out.extend(pockets);
    out
}

/// An island less a simple outline.
fn sub_simple(isl: Island, p: &Pl) -> Vec<Island> {
    let r = b2(&isl.outer, p, BooleanOp::Not);
    match r.rel {
        Rel::Disjoint => vec![isl],
        Rel::AInB | Rel::Same => Vec::new(),
        Rel::BInA => add_hole(isl, p),
        Rel::Cross => {
            let mut out: Vec<Island> = r.pos.into_iter().map(Island::simple).collect();
            for h in &isl.holes {
                out = out.into_iter().flat_map(|pc| cut_piece(pc, h)).collect();
            }
            // What of the outline touches the island's from inside is a
            // hole in it.
            for n in &r.neg {
                out = out
                    .into_iter()
                    .flat_map(|pc| {
                        if inside(&pc.outer, n) {
                            add_hole(pc, n)
                        } else {
                            vec![pc]
                        }
                    })
                    .collect();
            }
            out
        }
    }
}

/// What of an island is inside a simple outline.
fn and_simple(isl: &Island, p: &Pl) -> Vec<Island> {
    let r = b2(&isl.outer, p, BooleanOp::And);
    let mut out: Vec<Island> = r.pos.into_iter().map(Island::simple).collect();
    for h in &isl.holes {
        out = out.into_iter().flat_map(|pc| cut_piece(pc, h)).collect();
    }
    out
}

fn sub_island(a: Island, b: &Island) -> Vec<Island> {
    let mut out: Vec<Island> = b.holes.iter().flat_map(|h| and_simple(&a, h)).collect();
    out.extend(sub_simple(a, &b.outer));
    out
}

/// Whether an outline is in one of these holes.
fn in_a_hole(holes: &[Pl], outer: &Pl) -> bool {
    holes.iter().any(|h| {
        !apart(h, outer)
            && b2(h, outer, BooleanOp::And)
                .pos
                .iter()
                .map(|p| p.area())
                .sum::<f64>()
                > outer.area() - 1e-7
    })
}

/// Two islands as one, or None where they stay two.
fn union_islands(a: &Island, b: &Island) -> Option<Island> {
    let r = b2(&a.outer, &b.outer, BooleanOp::Or);
    let (outer, mut holes) = match r.rel {
        Rel::Disjoint => return None,
        Rel::Cross => {
            if r.pos.len() != 1 {
                // Touching at a point: two still.
                return None;
            }
            (r.pos.into_iter().next().unwrap(), r.neg)
        }
        Rel::BInA => {
            if in_a_hole(&a.holes, &b.outer) {
                return None;
            }
            (a.outer.clone(), Vec::new())
        }
        Rel::AInB => {
            if in_a_hole(&b.holes, &a.outer) {
                return None;
            }
            (b.outer.clone(), Vec::new())
        }
        Rel::Same => (a.outer.clone(), Vec::new()),
    };
    for h in &a.holes {
        holes.extend(b2(h, &b.outer, BooleanOp::Not).pos);
        for hb in &b.holes {
            holes.extend(b2(h, hb, BooleanOp::And).pos);
        }
    }
    for hb in &b.holes {
        holes.extend(b2(hb, &a.outer, BooleanOp::Not).pos);
    }
    Some(Island { outer, holes })
}

impl Region {
    pub fn of(p: Pl) -> Self {
        Region {
            islands: vec![Island::simple(ccw(p))],
        }
    }

    /// From loops that don't cross, whichever way they turn: each hole goes
    /// to the smallest outline around it.
    pub fn from_loops(outers: Vec<Pl>, holes: Vec<Pl>) -> Self {
        let (outers, _) = loops(outers, true);
        let (holes, _) = loops(holes, true);
        let mut islands: Vec<Island> = outers.into_iter().map(Island::simple).collect();
        islands.sort_by(|a, b| a.outer.area().total_cmp(&b.outer.area()));
        for h in holes {
            if let Some(i) = islands.iter_mut().find(|i| inside(&i.outer, &h)) {
                i.holes.push(h);
            }
        }
        Region { islands }
    }

    pub fn union(&self, other: &Region) -> Region {
        let mut islands = self.islands.clone();
        for b in &other.islands {
            let mut cur = b.clone();
            let mut out = Vec::with_capacity(islands.len() + 1);
            for a in islands {
                if apart(&a.outer, &cur.outer) {
                    out.push(a);
                    continue;
                }
                match union_islands(&a, &cur) {
                    Some(m) => cur = m,
                    None => out.push(a),
                }
            }
            out.push(cur);
            islands = out;
        }
        Region { islands }
    }

    pub fn difference(&self, other: &Region) -> Region {
        let mut islands = self.islands.clone();
        for b in &other.islands {
            islands = islands.into_iter().flat_map(|a| sub_island(a, b)).collect();
        }
        Region { islands }
    }

    pub fn intersection(&self, other: &Region) -> Region {
        let mut islands = Vec::new();
        for a in &self.islands {
            for b in &other.islands {
                let mut out = and_simple(a, &b.outer);
                for h in &b.holes {
                    out = out.into_iter().flat_map(|pc| sub_simple(pc, h)).collect();
                }
                islands.extend(out);
            }
        }
        Region { islands }
    }

    /// Grown by `d`, or shrunk by a negative one, with round joins: the only
    /// kind cavalier has.
    pub fn offset(&self, d: f64) -> Region {
        if OFFSETS.get() == 1 {
            self.offset_by_shape(d)
        } else {
            self.offset_by_loops(d)
        }
    }

    /// One loop, grown or shrunk. Grown, it may close around holes.
    fn offset_loop(p: &Pl, d: f64) -> Region {
        let mut options = PlineOffsetOptions {
            pos_equal_eps: POS_EPS.get(),
            ..Default::default()
        };
        if OFFSETS.get() == 2 {
            // Where what's left touches itself at a point, or along a line
            // of no width, it comes apart there.
            options.touching_loop_behavior = TouchingLoopBehavior::Separate;
            options.coincident_segment_behavior = CoincidentSegmentBehavior::Discard;
        }
        let (mut outers, mut holes) = (Vec::new(), Vec::new());
        for r in p.parallel_offset_opt(-d, &options) {
            if r.area() > 0.0 {
                outers.push(r);
            } else if d > 0.0 {
                holes.push(r);
            }
        }
        Region::from_loops(outers, holes)
    }

    /// The offset as each loop's own, put together: an island shrunk is its
    /// outline shrunk less its holes grown, and grown the other way about.
    pub fn offset_by_loops(&self, d: f64) -> Region {
        let mut out = Region::default();
        for island in &self.islands {
            let mut r = Self::offset_loop(&island.outer, d);
            for h in &island.holes {
                r = r.difference(&Self::offset_loop(h, -d));
            }
            if d > 0.0 {
                out = out.union(&r);
            } else {
                out.islands.extend(r.islands);
            }
        }
        out
    }

    /// The offset as cavalier's `Shape` does it.
    pub fn offset_by_shape(&self, d: f64) -> Region {
        let shape = self.shape();
        let options = ShapeOffsetOptions {
            pos_equal_eps: POS_EPS.get(),
            ..Default::default()
        };
        let r = shape.parallel_offset(-d, &options);
        Region::from_loops(
            r.ccw_plines.into_iter().map(|p| p.polyline).collect(),
            r.cw_plines.into_iter().map(|p| p.polyline).collect(),
        )
    }

    pub fn shape(&self) -> Shape<f64> {
        Shape::from_plines(self.islands.iter().flat_map(|i| {
            std::iter::once(i.outer.clone()).chain(i.holes.iter().map(|h| {
                let mut h = h.clone();
                h.invert_direction_mut();
                h
            }))
        }))
    }

    pub fn area(&self) -> f64 {
        self.islands
            .iter()
            .map(|i| i.outer.area() - i.holes.iter().map(|h| h.area()).sum::<f64>())
            .sum()
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        let p = Vector2::new(x, y);
        self.islands.iter().any(|i| {
            i.outer.winding_number(p) != 0 && i.holes.iter().all(|h| h.winding_number(p) == 0)
        })
    }

    pub fn loops(&self) -> impl Iterator<Item = &Pl> {
        self.islands
            .iter()
            .flat_map(|i| std::iter::once(&i.outer).chain(i.holes.iter()))
    }

    pub fn hole_count(&self) -> usize {
        self.islands.iter().map(|i| i.holes.len()).sum()
    }

    /// Lines, arcs, and the arcs' radii, each once.
    pub fn segments(&self) -> (usize, usize, Vec<f64>) {
        let (mut lines, mut arcs, mut radii) = (0, 0, Vec::<f64>::new());
        for p in self.loops() {
            for (a, b) in p.iter_segments() {
                if a.bulge_is_zero() {
                    lines += 1;
                } else {
                    arcs += 1;
                    let (r, _) = seg_arc_radius_and_center(a, b);
                    if !radii.iter().any(|x| (x - r).abs() < 1e-6) {
                        radii.push(r);
                    }
                }
            }
        }
        radii.sort_by(f64::total_cmp);
        (lines, arcs, radii)
    }

    pub fn bbox(&self) -> [f64; 4] {
        let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for i in &self.islands {
            let b = bbox(&i.outer);
            out = [
                out[0].min(b[0]),
                out[1].min(b[1]),
                out[2].max(b[2]),
                out[3].max(b[3]),
            ];
        }
        out
    }

    /// As an SVG path, arcs as arcs, to look at.
    pub fn svg_path(&self) -> String {
        let mut d = String::new();
        for p in self.loops() {
            let n = p.vertex_count();
            for i in 0..n {
                let (a, b) = (p.at(i), p.at((i + 1) % n));
                if i == 0 {
                    d += &format!("M{:.5},{:.5}", a.x, a.y);
                }
                if a.bulge_is_zero() {
                    d += &format!("L{:.5},{:.5}", b.x, b.y);
                } else {
                    let (r, _) = seg_arc_radius_and_center(a, b);
                    let sweep = if a.bulge > 0.0 { 1 } else { 0 };
                    d += &format!("A{r:.5},{r:.5} 0 0 {sweep} {:.5},{:.5}", b.x, b.y);
                }
            }
            d += "Z";
        }
        d
    }
}
