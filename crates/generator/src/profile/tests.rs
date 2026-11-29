//! The 2D operations, on cases with known answers, and on random ones held
//! to what the shapes they're of say of points.
//!
//! The random ones are few, to be quick: `FUZZ=50 cargo test -p generator
//! --release fuzz -- --nocapture` runs fifty times as many, and prints what
//! it counted.

use std::f64::consts::PI;

use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{PlineSource, PlineSourceMut, Polyline};
use glam::DVec2;

use super::ops::{self, Op};
use super::region::{Island, Pl, Region};
use super::{Outline, Profile, Segment};

fn poly(points: &[(f64, f64)]) -> Pl {
    let mut p = Polyline::new_closed();
    for &(x, y) in points {
        p.add(x, y, 0.0);
    }
    p
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Pl {
    poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

fn circle(cx: f64, cy: f64, r: f64) -> Pl {
    let mut p = Polyline::new_closed();
    p.add(cx - r, cy, 1.0);
    p.add(cx + r, cy, 1.0);
    p
}

fn hexagon(cx: f64, cy: f64, r: f64) -> Pl {
    let points: Vec<_> = (0..6)
        .map(|i| {
            let a = PI / 3.0 * i as f64;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect();
    poly(&points)
}

/// A rounded rectangle, w by h, centered on (cx, cy), turned by `turn`
/// degrees, its vertices rounded to `grid` if that isn't 0.
fn rrect(cx: f64, cy: f64, w: f64, h: f64, r: f64, turn: f64, grid: f64) -> Pl {
    let (x, y) = (w / 2.0, h / 2.0);
    let b = (PI / 8.0).tan();
    let points = [
        (-x + r, -y, 0.0),
        (x - r, -y, b),
        (x, -y + r, 0.0),
        (x, y - r, b),
        (x - r, y, 0.0),
        (-x + r, y, b),
        (-x, y - r, 0.0),
        (-x, -y + r, b),
    ];
    let (s, c) = turn.to_radians().sin_cos();
    let round = |v: f64| {
        if grid > 0.0 {
            (v / grid).round() * grid
        } else {
            v
        }
    };
    let mut p = Polyline::new_closed();
    for (px, py, bulge) in points {
        p.add(
            round(cx + px * c - py * s),
            round(cy + px * s + py * c),
            bulge,
        );
    }
    p
}

fn r(outer: Pl) -> Region {
    Region {
        islands: vec![Island {
            outer,
            holes: Vec::new(),
        }],
    }
}

fn square(x: f64, y: f64, side: f64) -> Profile {
    Profile::polygon(&[
        DVec2::new(x, y),
        DVec2::new(x + side, y),
        DVec2::new(x + side, y + side),
        DVec2::new(x, y + side),
    ])
}

fn disc(center: DVec2, radius: f64) -> Profile {
    let start = center + DVec2::X * radius;
    Profile {
        regions: vec![super::Region {
            outline: Outline {
                start,
                segments: vec![Segment::Arc {
                    to: start,
                    center,
                    clockwise: false,
                }],
            },
            holes: Vec::new(),
        }],
    }
}

fn arcs(profile: &Profile) -> usize {
    profile
        .regions
        .iter()
        .flat_map(|r| std::iter::once(&r.outline).chain(&r.holes))
        .flat_map(|o| &o.segments)
        .filter(|s| matches!(s, Segment::Arc { .. }))
        .count()
}

#[track_caller]
fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-6, "{got} isn't {want}");
}

#[test]
fn squares_that_overlap() {
    let (a, b) = (square(0.0, 0.0, 10.0), square(5.0, 5.0, 10.0));
    close(a.union(&b).unwrap().area().unwrap(), 175.0);
    close(a.difference(&b).unwrap().area().unwrap(), 75.0);
    close(a.intersection(&b).unwrap().area().unwrap(), 25.0);
}

#[test]
fn squares_side_by_side_are_one_rectangle() {
    let both = square(0.0, 0.0, 10.0)
        .union(&square(10.0, 0.0, 10.0))
        .unwrap();
    assert_eq!(both.regions.len(), 1);
    assert_eq!(both.regions[0].outline.segments.len(), 4);
    close(both.area().unwrap(), 200.0);
}

#[test]
fn a_hole_is_a_hole() {
    let holed = square(0.0, 0.0, 10.0)
        .difference(&disc(DVec2::new(5.0, 5.0), 2.0))
        .unwrap();
    assert_eq!(holed.regions.len(), 1);
    assert_eq!(holed.regions[0].holes.len(), 1);
    close(holed.area().unwrap(), 100.0 - 4.0 * PI);
    // And through it, the square is two.
    let split = holed.difference(
        &square(4.5, -1.0, 1.0)
            .union(&square(4.5, 0.0, 1.0))
            .unwrap(),
    );
    assert!(split.is_ok());
}

#[test]
fn a_circle_either_way_round() {
    let center = DVec2::new(3.0, 4.0);
    let mut clockwise = disc(center, 5.0);
    let Segment::Arc { clockwise: way, .. } = &mut clockwise.regions[0].outline.segments[0] else {
        unreachable!()
    };
    *way = true;
    close(disc(center, 5.0).area().unwrap(), 25.0 * PI);
    close(clockwise.area().unwrap(), 25.0 * PI);
}

#[test]
fn an_arc_over_half_a_turn() {
    // A circle of radius 5 about the origin, less what's under y = -3.
    let outline = Outline {
        start: DVec2::new(4.0, -3.0),
        segments: vec![
            Segment::Arc {
                to: DVec2::new(-4.0, -3.0),
                center: DVec2::ZERO,
                clockwise: false,
            },
            Segment::Line {
                to: DVec2::new(4.0, -3.0),
            },
        ],
    };
    let profile = Profile {
        regions: vec![super::Region {
            outline,
            holes: Vec::new(),
        }],
    };
    let cap = 25.0 * (4.0f64 / 5.0).asin() - 12.0;
    close(profile.area().unwrap(), 25.0 * PI - cap);
}

#[test]
fn offsets_keep_arcs() {
    let grown = square(0.0, 0.0, 10.0).offset(2.0).unwrap();
    close(grown.area().unwrap(), 100.0 + 4.0 * 20.0 + 4.0 * PI);
    assert_eq!(arcs(&grown), 4);
    let shrunk = grown.offset(-2.0).unwrap();
    close(shrunk.area().unwrap(), 100.0);
    assert_eq!(arcs(&shrunk), 0);
    let ring = disc(DVec2::ZERO, 10.0)
        .difference(&disc(DVec2::ZERO, 5.0))
        .unwrap()
        .offset(-1.0)
        .unwrap();
    close(ring.area().unwrap(), (81.0 - 36.0) * PI);
    assert!(
        square(0.0, 0.0, 10.0)
            .offset(-6.0)
            .unwrap()
            .regions
            .is_empty()
    );
}

#[test]
fn beziers_become_arcs() {
    // A circle as four cubics, the usual way: within 0.03% of round.
    let k = 0.5522847498;
    let quarter = |from: DVec2, to: DVec2| Segment::Cubic {
        control: [from + from.perp() * k, to - to.perp() * k],
        to,
    };
    let points = [DVec2::X, DVec2::Y, -DVec2::X, -DVec2::Y].map(|p| p * 10.0);
    let outline = Outline {
        start: points[0],
        segments: (0..4)
            .map(|i| quarter(points[i], points[(i + 1) % 4]))
            .collect(),
    };
    let profile = Profile {
        regions: vec![super::Region {
            outline,
            holes: Vec::new(),
        }],
    };
    let area = profile.area().unwrap();
    assert!((area - 100.0 * PI).abs() < 0.1, "{area}");
    let grown = profile.offset(1.0).unwrap();
    assert!((grown.area().unwrap() - 121.0 * PI).abs() < 0.1);
    assert!(arcs(&grown) >= 4);
}

#[test]
fn what_cant_be_an_outline() {
    let open = Profile {
        regions: vec![super::Region {
            outline: Outline {
                start: DVec2::ZERO,
                segments: vec![Segment::Line { to: DVec2::X }],
            },
            holes: Vec::new(),
        }],
    };
    let failed = open.offset(1.0).unwrap_err();
    assert_eq!(failed.doing, "offset");
    assert!(failed.why.contains("ends at"), "{}", failed.why);
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }

    fn pick(&mut self) -> Op {
        [Op::Union, Op::Intersection, Op::Difference][(self.next() * 3.0) as usize]
    }

    /// A shape in 0..40, its numbers on `grid`, and how to draw it again.
    fn shape(&mut self, grid: f64, turned: bool) -> (Pl, String) {
        let g = |v: f64| {
            if grid > 0.0 {
                (v / grid).round() * grid
            } else {
                v
            }
        };
        let (cx, cy) = (g(self.range(8.0, 32.0)), g(self.range(8.0, 32.0)));
        match (self.next() * 4.0) as usize {
            0 => {
                let rad = g(self.range(2.0, 10.0)).max(1.0);
                (
                    circle(cx, cy, rad),
                    format!("circle({cx:?}, {cy:?}, {rad:?})"),
                )
            }
            1 => {
                let (w, h) = (
                    g(self.range(2.0, 20.0)).max(1.0),
                    g(self.range(2.0, 20.0)).max(1.0),
                );
                let (x0, y0, x1, y1) = (cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0);
                (
                    rect(x0, y0, x1, y1),
                    format!("rect({x0:?}, {y0:?}, {x1:?}, {y1:?})"),
                )
            }
            2 => {
                let rad = g(self.range(2.0, 10.0)).max(1.0);
                (
                    hexagon(cx, cy, rad),
                    format!("hexagon({cx:?}, {cy:?}, {rad:?})"),
                )
            }
            _ => {
                let (w, h) = (
                    g(self.range(4.0, 20.0)).max(2.0),
                    g(self.range(4.0, 20.0)).max(2.0),
                );
                let rad =
                    g(self.range(0.5, w.min(h) / 2.0 - 0.25)).clamp(0.25, w.min(h) / 2.0 - 0.25);
                let turn = if turned {
                    self.range(0.0, 180.0).round()
                } else {
                    0.0
                };
                (
                    rrect(cx, cy, w, h, rad, turn, grid),
                    format!("rrect({cx:?}, {cy:?}, {w:?}, {h:?}, {rad:?}, {turn:?}, {grid:?})"),
                )
            }
        }
    }
}

/// How far a point is from a region's outlines.
fn distance(region: &Region, at: Vector2<f64>) -> f64 {
    region
        .loops()
        .filter_map(|p| p.closest_point(at, 1e-12))
        .map(|c| c.distance)
        .fold(f64::MAX, f64::min)
}

fn truth(a: bool, b: bool, op: Op) -> bool {
    match op {
        Op::Union => a || b,
        Op::Intersection => a && b,
        Op::Difference => a && !b,
    }
}

/// What an offset should be at a point, by how far the point is from the
/// outline it is of: None where that is too close to call.
fn offset_truth(region: &Region, d: f64, at: Vector2<f64>) -> Option<bool> {
    let far = distance(region, at);
    if (far - d.abs()).abs() < 1e-3 || far < 1e-3 {
        return None;
    }
    let inside = region.contains(at);
    Some(if d > 0.0 {
        inside || far < d
    } else {
        inside && far > -d
    })
}

/// The kinds of numbers shapes are drawn with: on a grid, where edges land
/// on edges, and off one.
const GRIDS: [(f64, bool); 5] = [
    (1.0, false),
    (0.5, false),
    (0.01, false),
    (0.01, true),
    (0.0, true),
];

fn more() -> usize {
    std::env::var("FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
}

#[derive(Default, Debug)]
struct Count {
    /// Operations done.
    done: usize,
    /// Those that failed, rather than answer.
    refused: usize,
    /// Those that answered wrong.
    wrong: usize,
    /// Those cavalier's own answer, unchecked, was wrong for.
    unchecked: usize,
}

/// Random A = s1 op s2, then A or, and, and less C = s3: each checked at 300
/// points against what the shapes themselves say of the point.
#[test]
fn fuzz_booleans() {
    for (grid, turned) in GRIDS {
        let mut rng = Rng(0x9E3779B97F4A7C15 ^ grid.to_bits().wrapping_mul(31) ^ turned as u64);
        let mut count = Count::default();
        for _ in 0..400 * more() {
            let shapes: Vec<(Pl, String)> = (0..3).map(|_| rng.shape(grid, turned)).collect();
            let op1 = rng.pick();
            let points: Vec<Vector2<f64>> = (0..300)
                .map(|_| Vector2::new(rng.range(0.0, 40.0), rng.range(0.0, 40.0)))
                .collect();
            let regions: Vec<Region> = shapes.iter().map(|s| r(s.0.clone())).collect();
            let clear: Vec<(Vector2<f64>, Vec<bool>)> = points
                .into_iter()
                .filter(|&at| regions.iter().all(|s| distance(s, at) > 1e-3))
                .map(|at| (at, regions.iter().map(|s| s.contains(at)).collect()))
                .collect();
            let misses = |out: &Region, want: &dyn Fn(&[bool]) -> bool| {
                clear
                    .iter()
                    .filter(|(at, inside)| out.contains(*at) != want(inside))
                    .count()
            };
            let first = |inside: &[bool]| truth(inside[0], inside[1], op1);
            count.done += 1;
            let Ok(ab) = ops::boolean(&regions[0], &regions[1], op1) else {
                count.refused += 1;
                continue;
            };
            let text = format!("{} {op1:?} {}", shapes[0].1, shapes[1].1);
            if misses(&ab, &first) > 0 {
                count.wrong += 1;
                println!("wrong: {text}");
                continue;
            }
            for op in [Op::Union, Op::Intersection, Op::Difference] {
                let want = |inside: &[bool]| truth(first(inside), inside[2], op);
                count.done += 1;
                if ops::apply(&ab, &regions[2], op, 1e-5).is_ok_and(|out| misses(&out, &want) > 0) {
                    count.unchecked += 1;
                }
                match ops::boolean(&ab, &regions[2], op) {
                    Err(why) => {
                        count.refused += 1;
                        println!("refused: ({text}) {op:?} {}: {why}", shapes[2].1);
                    }
                    Ok(out) => {
                        if misses(&out, &want) > 0 {
                            count.wrong += 1;
                            println!("wrong: ({text}) {op:?} {}", shapes[2].1);
                        }
                    }
                }
            }
        }
        println!("booleans, grid {grid}, turned {turned}: {count:?}");
        assert_eq!(count.wrong, 0);
        assert!(count.refused * 1000 <= count.done, "{count:?}");
    }
}

/// Random (s1 op s2) op s3, offset, and checked at 300 points.
#[test]
fn fuzz_offsets() {
    for (grid, turned) in GRIDS {
        let mut rng = Rng(0xD1B54A32D192ED03 ^ grid.to_bits().wrapping_mul(31) ^ turned as u64);
        let mut count = Count::default();
        for _ in 0..400 * more() {
            let shapes: Vec<(Pl, String)> = (0..3).map(|_| rng.shape(grid, turned)).collect();
            let (op1, op2) = (rng.pick(), rng.pick());
            let step = if grid > 0.0 { grid } else { 1e-9 };
            let d = (rng.range(-4.0, 4.0) / step).round() * step;
            if d == 0.0 {
                continue;
            }
            let regions: Vec<Region> = shapes.iter().map(|s| r(s.0.clone())).collect();
            let Ok(region) = ops::boolean(&regions[0], &regions[1], op1)
                .and_then(|ab| ops::boolean(&ab, &regions[2], op2))
            else {
                continue;
            };
            let text = format!(
                "(({} {op1:?} {}) {op2:?} {}).offset({d:?})",
                shapes[0].1, shapes[1].1, shapes[2].1
            );
            let b = region.loops().filter_map(super::region::bbox).fold(
                [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
                |a, b| {
                    [
                        a[0].min(b[0]),
                        a[1].min(b[1]),
                        a[2].max(b[2]),
                        a[3].max(b[3]),
                    ]
                },
            );
            let m = d.abs() + 1.0;
            let points: Vec<(Vector2<f64>, bool)> = (0..300)
                .map(|_| Vector2::new(rng.range(b[0] - m, b[2] + m), rng.range(b[1] - m, b[3] + m)))
                .filter_map(|at| Some((at, offset_truth(&region, d, at)?)))
                .collect();
            let misses = |out: &Region| {
                points
                    .iter()
                    .filter(|(at, want)| out.contains(*at) != *want)
                    .count()
            };
            count.done += 1;
            if region
                .offset_by_loops(d, 1e-5)
                .is_ok_and(|out| misses(&out) > 0)
            {
                count.unchecked += 1;
            }
            match ops::offset(&region, d) {
                Err(why) => {
                    count.refused += 1;
                    println!("refused: {text}: {why}");
                }
                Ok(out) => {
                    if misses(&out) > 0 {
                        count.wrong += 1;
                        println!("wrong: {text}");
                    }
                }
            }
        }
        println!("offsets, grid {grid}, turned {turned}: {count:?}");
        assert_eq!(count.wrong, 0);
        // Mostly outlines that touch themselves at a point, which no way of
        // offsetting holds up at: about 1 in 1,500 of those on a grid.
        assert!(count.refused * 500 <= count.done, "{count:?}");
    }
}

/// What fuzzing cavalier alone found: each wrong as it does them by default.
#[test]
fn found_by_fuzzing() {
    // A vertex of C, (17.82, 11.01), is 1.6e-5 inside the circle: just over
    // the 1e-5 cavalier takes for touching.
    let a = ops::boolean(
        &r(rect(10.535, 17.31, 28.665, 33.71)),
        &r(circle(12.89, 15.2, 6.47)),
        Op::Union,
    )
    .unwrap();
    let c = r(rrect(19.7, 19.68, 12.24, 17.34, 4.24, 0.0, 0.01));
    let grid = |f: &dyn Fn(Vector2<f64>) -> Option<bool>, out: &Region| {
        let mut misses = 0;
        for i in 0..200 {
            for j in 0..200 {
                let at = Vector2::new(
                    -2.0 + 44.0 * (i as f64 + 0.37) / 200.0,
                    -2.0 + 44.0 * (j as f64 + 0.61) / 200.0,
                );
                if let Some(want) = f(at) {
                    misses += (out.contains(at) != want) as usize;
                }
            }
        }
        misses
    };
    for op in [Op::Union, Op::Intersection, Op::Difference] {
        let want = |at| {
            (distance(&a, at) > 1e-3 && distance(&c, at) > 1e-3)
                .then(|| truth(a.contains(at), c.contains(at), op))
        };
        assert_eq!(grid(&want, &ops::boolean(&a, &c, op).unwrap()), 0, "{op:?}");
    }
    // Wrong alone, that is.
    let alone = ops::apply(&a, &c, Op::Union, 1e-5).unwrap();
    assert!(grid(&|at| Some(a.contains(at) || c.contains(at)), &alone) > 0);

    let both = |a: Pl, b: Pl, op| ops::boolean(&r(a), &r(b), op).unwrap();
    // A notch 0.006 deep in a straight edge, where two arcs end.
    let notched = ops::boolean(
        &both(
            circle(23.759405284421003, 20.750917369123282, 2.2770101203398845),
            circle(20.886148286974453, 27.110626851260754, 4.989220185028508),
            Op::Union,
        ),
        &r(rect(
            11.482442583886732,
            15.044982944852471,
            23.760277966202104,
            27.942277861337246,
        )),
        Op::Intersection,
    )
    .unwrap();
    // Two slabs 6 wide, to nothing at 3, where they cross.
    let slabs = both(
        rrect(18.0, 32.0, 18.0, 6.0, 1.0, 0.0, 1.0),
        rrect(9.0, 31.0, 6.0, 12.0, 2.0, 0.0, 1.0),
        Op::Union,
    );
    let bits = ops::boolean(
        &both(
            rect(8.0, 11.5, 24.0, 18.5),
            circle(14.0, 13.0, 10.0),
            Op::Difference,
        ),
        &r(circle(26.0, 17.0, 5.0)),
        Op::Union,
    )
    .unwrap();
    for (name, region, d) in [
        ("notched", notched, 3.8410586770000004),
        ("slabs", slabs, -3.0),
        ("bits", bits, -4.0),
    ] {
        // Right, or refused: never wrong.
        match ops::offset(&region, d) {
            Ok(out) => assert_eq!(grid(&|at| offset_truth(&region, d, at), &out), 0, "{name}"),
            Err(why) => println!("{name}: refused: {why}"),
        }
    }
}
