//! Spike: does cavalier_contours hold up for our 2D outlines? One line per
//! case: its name, ok or FAIL, the area measured and expected, how far apart
//! they are, the outline's islands, holes, lines, arcs and radii, and the
//! time it took.
//!
//!     ./run.sh            every case
//!     ./run.sh NAME       those whose name has NAME in it
//!     ./run.sh repro      the scratch case in `repro`
//!
//! In the environment: SPIKE_FUZZ=50 for 50 times the fuzzing, and
//! cavalier's and our options, to see what each is for: SPIKE_EPS=1e-6,
//! SPIKE_COLLAPSED=none, SPIKE_TIDY=0 or cavalier, SPIKE_UNPINCH=0,
//! SPIKE_OFFSET=shape or plain. SPIKE_FONTS is the fonts to take glyphs
//! from, colon-separated.

mod fit;
mod region;

use std::f64::consts::PI;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{PlineSource, PlineSourceMut, Polyline};
use kurbo::{Affine, BezPath, Shape as _};

use region::{Pl, Region};

// Shapes

fn poly(pts: &[(f64, f64)]) -> Pl {
    let mut p = Polyline::new_closed();
    for &(x, y) in pts {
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
    let pts: Vec<_> = (0..6)
        .map(|i| {
            let a = PI / 3.0 * i as f64;
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect();
    poly(&pts)
}

/// A rounded rectangle, w by h, centered on (cx, cy), turned by `turn`
/// degrees, its vertices rounded to `grid` if that isn't 0.
fn rrect_at(cx: f64, cy: f64, w: f64, h: f64, r: f64, turn: f64, grid: f64) -> Pl {
    let (x, y) = (w / 2.0, h / 2.0);
    let b = (PI / 8.0).tan();
    let pts = [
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
    for (px, py, bulge) in pts {
        p.add(
            round(cx + px * c - py * s),
            round(cy + px * s + py * c),
            bulge,
        );
    }
    p
}

fn rrect(cx: f64, cy: f64, w: f64, h: f64, r: f64) -> Pl {
    rrect_at(cx, cy, w, h, r, 0.0, 0.0)
}

fn rrect_area(w: f64, h: f64, r: f64) -> f64 {
    w * h - (4.0 - PI) * r * r
}

/// Area two circles share, of radii a and b, their centers d apart.
fn lens(a: f64, b: f64, d: f64) -> f64 {
    if d >= a + b {
        return 0.0;
    }
    if d <= (a - b).abs() {
        return PI * a.min(b).powi(2);
    }
    let x = (d * d + a * a - b * b) / (2.0 * d * a);
    let y = (d * d + b * b - a * a) / (2.0 * d * b);
    let k = (-d + a + b) * (d + a - b) * (d - a + b) * (d + a + b);
    a * a * x.acos() + b * b * y.acos() - 0.5 * k.sqrt()
}

fn r(p: Pl) -> Region {
    Region::of(p)
}

// Cases

struct Tally {
    filter: Option<String>,
    cases: usize,
    failed: Vec<String>,
}

fn write_svg(name: &str, region: &Region) {
    if region.islands.is_empty() {
        return;
    }
    let b = region.bbox();
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let m = 0.05 * w.max(h);
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\">\
         <path fill-rule=\"evenodd\" fill=\"#8ac\" stroke=\"#000\" stroke-width=\"{}\" d=\"{}\"/></svg>\n",
        b[0] - m,
        b[1] - m,
        w + 2.0 * m,
        h + 2.0 * m,
        0.002 * w.max(h),
        region.svg_path()
    );
    let file = name.replace([' ', '/', ','], "_");
    let _ = std::fs::create_dir_all("out");
    let _ = std::fs::write(format!("out/{file}.svg"), svg);
}

fn describe(region: &Region) -> String {
    let (lines, arcs, radii) = region.segments();
    let radii: Vec<String> = radii.iter().take(6).map(|x| format!("{x:.6}")).collect();
    format!(
        "i{} h{} L{} A{} r[{}]",
        region.islands.len(),
        region.hole_count(),
        lines,
        arcs,
        radii.join(",")
    )
}

/// Runs a case and prints its line. `spec` is what its outline should be, of
/// `i` islands, `h` holes, `L` lines and `A` arcs, with arcs of radii `r`,
/// as "i1 h1 L4 A2 r3,10": whichever of them matter.
fn case_tol(
    t: &mut Tally,
    name: &str,
    expected: f64,
    tol: f64,
    spec: &str,
    f: impl FnOnce() -> Region,
) {
    if t.filter
        .as_ref()
        .is_some_and(|x| !name.contains(x.as_str()))
    {
        return;
    }
    t.cases += 1;
    let start = Instant::now();
    let result = catch_unwind(AssertUnwindSafe(f));
    let ms = start.elapsed().as_secs_f64() * 1e3;
    let region = match result {
        Ok(region) => region,
        Err(e) => {
            let why = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            println!("{name:<44} FAIL  panicked: {why}");
            t.failed.push(name.to_string());
            return;
        }
    };
    let area = region.area();
    let rel = (area - expected).abs() / expected.abs().max(1.0);
    let mut why = Vec::new();
    if rel.is_nan() || rel > tol {
        why.push("area".to_string());
    }
    let (lines, arcs, radii) = region.segments();
    for token in spec.split_whitespace() {
        let (key, value) = token.split_at(1);
        let got = match key {
            "i" => region.islands.len(),
            "h" => region.hole_count(),
            "L" => lines,
            "A" => arcs,
            "r" => {
                let want: Vec<f64> = value.split(',').map(|x| x.parse().unwrap()).collect();
                let same = want.len() == radii.len()
                    && want.iter().zip(&radii).all(|(a, b)| (a - b).abs() < 1e-6);
                if !same {
                    why.push(format!("radii, wanted {want:?}"));
                }
                continue;
            }
            _ => panic!("bad spec {token}"),
        };
        if got != value.parse::<usize>().unwrap() {
            why.push(format!("wanted {token}"));
        }
    }
    let ok = if why.is_empty() { "ok  " } else { "FAIL" };
    println!(
        "{name:<44} {ok}  area {area:<16.9} expected {expected:<16.9} rel {rel:<8.1e} {} {ms:.2} ms{}{}",
        describe(&region),
        if why.is_empty() { "" } else { "  <- " },
        why.join("; ")
    );
    if !why.is_empty() {
        t.failed.push(name.to_string());
    }
    write_svg(name, &region);
}

fn case(t: &mut Tally, name: &str, expected: f64, spec: &str, f: impl FnOnce() -> Region) {
    case_tol(t, name, expected, 1e-9, spec, f);
}

fn booleans(t: &mut Tally) {
    println!("\n# Booleans");
    let big = || r(circle(0.0, 0.0, 10.0));
    let a100 = 100.0 * PI;
    case(
        t,
        "circle - circle inside",
        PI * 91.0,
        "i1 h1 L0 A4 r3,10",
        || big().difference(&r(circle(2.0, 1.0, 3.0))),
    );
    case(
        t,
        "circle - circle crossing",
        a100 - lens(10.0, 6.0, 10.0),
        "i1 h0 L0 r6,10",
        || big().difference(&r(circle(10.0, 0.0, 6.0))),
    );
    case(
        t,
        "circle | circle crossing",
        a100 + 36.0 * PI - lens(10.0, 6.0, 10.0),
        "i1 h0 L0 r6,10",
        || big().union(&r(circle(10.0, 0.0, 6.0))),
    );
    case(
        t,
        "circle & circle crossing",
        lens(10.0, 6.0, 10.0),
        "i1 h0 L0 r6,10",
        || big().intersection(&r(circle(10.0, 0.0, 6.0))),
    );
    case(
        t,
        "circle - circle tangent inside",
        PI * 84.0,
        "i1 L0 r4,10",
        || big().difference(&r(circle(6.0, 0.0, 4.0))),
    );
    case(
        t,
        "circle - circle tangent inside, at a vertex",
        PI * 84.0,
        "i1 L0 r4,10",
        || big().difference(&r(circle(-6.0, 0.0, 4.0))),
    );
    case(
        t,
        "circle - circle tangent inside, turned",
        PI * 84.0,
        "i1 L0 r4,10",
        || big().difference(&r(circle(3.6, 4.8, 4.0))),
    );
    case(
        t,
        "circle - circle tangent outside",
        a100,
        "i1 h0 L0 A2 r10",
        || big().difference(&r(circle(14.0, 0.0, 4.0))),
    );
    case(
        t,
        "circle | circle tangent outside",
        PI * 116.0,
        "L0 r4,10",
        || big().union(&r(circle(14.0, 0.0, 4.0))),
    );
    case(t, "circle & circle tangent outside", 0.0, "i0", || {
        big().intersection(&r(circle(14.0, 0.0, 4.0)))
    });
    case(
        t,
        "circle & circle tangent inside",
        PI * 16.0,
        "i1 h0 A2 r4",
        || big().intersection(&r(circle(6.0, 0.0, 4.0))),
    );
    case(
        t,
        "circle | circle tangent inside",
        a100,
        "i1 h0 A2 r10",
        || big().union(&r(circle(6.0, 0.0, 4.0))),
    );
    case(t, "circle - circle identical", 0.0, "i0", || {
        big().difference(&big())
    });
    case(t, "circle | circle identical", a100, "i1 h0 A2 r10", || {
        big().union(&big())
    });
    case(t, "circle & circle identical", a100, "i1 h0 A2 r10", || {
        big().intersection(&big())
    });
    case(t, "circle - circle identical, turned", 0.0, "i0", || {
        // The same circle, its two vertices elsewhere on it.
        let mut p = Polyline::new_closed();
        p.add(6.0, 8.0, 1.0);
        p.add(-6.0, -8.0, 1.0);
        big().difference(&r(p))
    });
    case(
        t,
        "circle | circle identical, turned",
        a100,
        "i1 h0 r10",
        || {
            let mut p = Polyline::new_closed();
            p.add(6.0, 8.0, 1.0);
            p.add(-6.0, -8.0, 1.0);
            big().union(&r(p))
        },
    );

    let rr = || r(rrect(0.0, 0.0, 40.0, 20.0, 5.0));
    let arr = rrect_area(40.0, 20.0, 5.0);
    case(
        t,
        "rrect - circle inside",
        arr - 16.0 * PI,
        "i1 h1 L4 A6 r4,5",
        || rr().difference(&r(circle(0.0, 0.0, 4.0))),
    );
    case(
        t,
        "rrect - circle on its edge",
        arr - 8.0 * PI,
        "i1 h0 L5 A5 r4,5",
        || rr().difference(&r(circle(0.0, 10.0, 4.0))),
    );
    case(
        t,
        "rrect - circle crossing a corner",
        arr - (lens(5.0, 3.0, 5.0)),
        "i1 h0 r3,5",
        || {
            // Centered on the corner's arc, 5 from its center.
            let k = 5.0 / 2f64.sqrt();
            rr().difference(&r(circle(15.0 + k, 5.0 + k, 3.0)))
        },
    );
    case(
        t,
        "rrect - circle that is its corner",
        arr - 25.0 * PI,
        "",
        || rr().difference(&r(circle(15.0, 5.0, 5.0))),
    );
    case(
        t,
        "rrect | rrect crossed",
        2.0 * arr - 400.0,
        "i1 h0 L12 A8 r5",
        || rr().union(&r(rrect(0.0, 0.0, 20.0, 40.0, 5.0))),
    );
    let shifted = 30.0 * 15.0 - 2.0 * (25.0 - 25.0 * PI / 4.0);
    case(
        t,
        "rrect | rrect shifted",
        2.0 * arr - shifted,
        "i1 h0 L6 A6 r5",
        || rr().union(&r(rrect(10.0, 5.0, 40.0, 20.0, 5.0))),
    );
    case(
        t,
        "rrect & rrect shifted",
        shifted,
        "i1 h0 L4 A2 r5",
        || rr().intersection(&r(rrect(10.0, 5.0, 40.0, 20.0, 5.0))),
    );
    case(
        t,
        "rrect - rrect shifted",
        arr - shifted,
        "i1 h0 r5",
        || rr().difference(&r(rrect(10.0, 5.0, 40.0, 20.0, 5.0))),
    );
    case(
        t,
        "rrect | rrect shifted along its edges",
        rrect_area(50.0, 20.0, 5.0),
        "i1 h0 A4 r5",
        || rr().union(&r(rrect(10.0, 0.0, 40.0, 20.0, 5.0))),
    );
    case(
        t,
        "rrect & rrect shifted along its edges",
        rrect_area(30.0, 20.0, 5.0),
        "i1 h0 A4 r5",
        || rr().intersection(&r(rrect(10.0, 0.0, 40.0, 20.0, 5.0))),
    );
    case(
        t,
        "rrect - rrect shifted along its edges",
        arr - rrect_area(30.0, 20.0, 5.0),
        "i1 h0 r5",
        || rr().difference(&r(rrect(10.0, 0.0, 40.0, 20.0, 5.0))),
    );
    case(t, "rrect - rect sharing its corner arcs", 0.0, "i0", || {
        // Less a rounded rectangle a size up, on the same two right corners.
        rr().difference(&r(rrect(-10.0, 0.0, 60.0, 20.0, 5.0)))
    });
    case(
        t,
        "rrect & slot of its corner arcs",
        400.0 - (4.0 - PI) * 12.5,
        "i1 h0 r5",
        || {
            // Its right half, the two right corners kept.
            rr().intersection(
                &r(rrect(10.0, 0.0, 20.0, 20.0, 5.0)).union(&r(rect(0.0, -10.0, 10.0, 10.0))),
            )
        },
    );

    println!("\n# Booleans: shared edges");
    let sq = |x: f64| r(rect(x, 0.0, x + 10.0, 10.0));
    case(t, "rect | rect side by side", 200.0, "i1 h0 A0", || {
        sq(0.0).union(&sq(10.0))
    });
    case(t, "rect & rect side by side", 0.0, "i0", || {
        sq(0.0).intersection(&sq(10.0))
    });
    case(t, "rect - rect side by side", 100.0, "i1 h0 L4", || {
        sq(0.0).difference(&sq(10.0))
    });
    case(
        t,
        "rect | rect side by side, shifted",
        200.0,
        "i1 h0 L8",
        || sq(0.0).union(&r(rect(10.0, 5.0, 20.0, 15.0))),
    );
    case(
        t,
        "rect - rect flush on three edges",
        100.0,
        "i1 h0 L4",
        || r(rect(0.0, 0.0, 20.0, 10.0)).difference(&sq(10.0)),
    );
    case(
        t,
        "rect - rect flush with its edge",
        180.0,
        "i1 h0 L8",
        || r(rect(0.0, 0.0, 20.0, 10.0)).difference(&r(rect(15.0, 3.0, 20.0, 7.0))),
    );
    case(
        t,
        "rect - rect flush with its edge, past it",
        180.0,
        "i1 h0 L8",
        || r(rect(0.0, 0.0, 20.0, 10.0)).difference(&r(rect(15.0, 3.0, 25.0, 7.0))),
    );
    case(
        t,
        "rect - rect flush in its corner",
        175.0,
        "i1 h0 L6",
        || r(rect(0.0, 0.0, 20.0, 10.0)).difference(&r(rect(15.0, 5.0, 20.0, 10.0))),
    );
    case(
        t,
        "rect - rect through its middle",
        100.0,
        "i2 h0 L8",
        || r(rect(0.0, 0.0, 20.0, 10.0)).difference(&r(rect(5.0, 0.0, 15.0, 10.0))),
    );
    case(t, "rect | rect inside, flush", 200.0, "i1 h0 L4", || {
        r(rect(0.0, 0.0, 20.0, 10.0)).union(&r(rect(5.0, 0.0, 15.0, 10.0)))
    });
    case(t, "rect & rect inside, flush", 100.0, "i1 h0 L4", || {
        r(rect(0.0, 0.0, 20.0, 10.0)).intersection(&r(rect(5.0, 0.0, 15.0, 10.0)))
    });
    case(t, "rect | rect touching at a corner", 200.0, "L8", || {
        sq(0.0).union(&r(rect(10.0, 10.0, 20.0, 20.0)))
    });
    case(t, "rect - diamond inscribed", 50.0, "i4 h0 L12", || {
        sq(0.0).difference(&r(poly(&[
            (5.0, 0.0),
            (10.0, 5.0),
            (5.0, 10.0),
            (0.0, 5.0),
        ])))
    });
    case(
        t,
        "rect - circle inscribed",
        100.0 - 25.0 * PI,
        "i4 h0 L8 A4 r5",
        || sq(0.0).difference(&r(circle(5.0, 5.0, 5.0))),
    );
    case(
        t,
        "circle - rect on its diameter",
        50.0 * PI,
        "i1 h0 L1 r10",
        || r(circle(0.0, 0.0, 10.0)).difference(&r(rect(-10.0, 0.0, 10.0, 10.0))),
    );
    case(t, "three rects in a row", 300.0, "i1 h0", || {
        sq(0.0).union(&sq(10.0)).union(&sq(20.0))
    });
    case(t, "3x3 rects, one at a time", 900.0, "i1 h0", || {
        let mut out = Region::default();
        for i in 0..3 {
            for j in 0..3 {
                out = out.union(&r(rect(
                    10.0 * i as f64,
                    10.0 * j as f64,
                    10.0 * i as f64 + 10.0,
                    10.0 * j as f64 + 10.0,
                )));
            }
        }
        out
    });
    case(t, "ring of 8 rects around a hole", 800.0, "i1 h1", || {
        let mut out = Region::default();
        for (i, j) in [
            (0, 0),
            (1, 0),
            (2, 0),
            (2, 1),
            (2, 2),
            (1, 2),
            (0, 2),
            (0, 1),
        ] {
            out = out.union(&r(rect(
                10.0 * i as f64,
                10.0 * j as f64,
                10.0 * i as f64 + 10.0,
                10.0 * j as f64 + 10.0,
            )));
        }
        out
    });

    println!("\n# Booleans: holes");
    let plate = || r(rect(-20.0, -20.0, 20.0, 20.0)).difference(&r(circle(0.0, 0.0, 10.0)));
    let ap = 1600.0 - 100.0 * PI;
    // Of the strip x in -5..5, y in 5..: what is in the hole.
    let in_hole = 5.0 * 75f64.sqrt() + 100.0 * 0.5f64.asin() - 50.0;
    case(
        t,
        "holed - rect across hole and edge",
        ap - (150.0 - in_hole),
        "i1 h0 L7 A3 r10",
        || plate().difference(&r(rect(-5.0, 5.0, 5.0, 25.0))),
    );
    case(
        t,
        "holed - rect across hole's edge",
        ap - (100.0 - in_hole),
        "i1 h1 L7 A3 r10",
        || plate().difference(&r(rect(-5.0, 5.0, 5.0, 15.0))),
    );
    case(
        t,
        "holed - rect through it all",
        ap - (400.0 - (2.0 * in_hole + 100.0)),
        "i2 h0 L10 A2 r10",
        || plate().difference(&r(rect(-5.0, -25.0, 5.0, 25.0))),
    );
    case(t, "holed - rect in the hole", ap, "i1 h1 L4 A2 r10", || {
        plate().difference(&r(rect(-5.0, -5.0, 5.0, 5.0)))
    });
    case(
        t,
        "holed - circle around the hole",
        1600.0 - 144.0 * PI,
        "i1 h1 L4 A2 r12",
        || plate().difference(&r(circle(0.0, 0.0, 12.0))),
    );
    case(
        t,
        "holed & rect across the hole",
        800.0 - 100.0 * PI,
        "",
        || plate().intersection(&r(rect(-10.0, -20.0, 10.0, 20.0))),
    );
    case(
        t,
        "holed & rect across the hole's middle",
        400.0 - (2.0 * in_hole + 100.0),
        "i2 h0 L6 A2 r10",
        || plate().intersection(&r(rect(-5.0, -20.0, 5.0, 20.0))),
    );
    case(
        t,
        "holed | circle across hole's edge",
        ap + lens(10.0, 3.0, 9.0),
        "i1 h1 L4 r3,10",
        || plate().union(&r(circle(9.0, 0.0, 3.0))),
    );
    case(
        t,
        "holed | circle in the hole",
        ap + 9.0 * PI,
        "i2 h1 L4 A4 r3,10",
        || plate().union(&r(circle(0.0, 0.0, 3.0))),
    );
    case(
        t,
        "holed | circle over the hole",
        1600.0,
        "i1 h0 L4 A0",
        || plate().union(&r(circle(0.0, 0.0, 12.0))),
    );
    case(
        t,
        "holed | rect across the hole",
        1600.0 - 100.0 * PI + 2.0 * in_hole + 100.0 + 100.0,
        "i1 h2 L14 A2 r10",
        || plate().union(&r(rect(-5.0, -25.0, 5.0, 25.0))),
    );
    case(
        t,
        "holed | holed, shifted",
        2.0 * ap - (30.0 * 40.0 - 2.0 * 100.0 * PI + lens(10.0, 10.0, 10.0)),
        "i1 h1 A2 r10",
        || {
            let other = r(rect(-10.0, -20.0, 30.0, 20.0)).difference(&r(circle(10.0, 0.0, 10.0)));
            plate().union(&other)
        },
    );
    case(
        t,
        "holed & holed, shifted",
        30.0 * 40.0 - 2.0 * 100.0 * PI + lens(10.0, 10.0, 10.0),
        "r10",
        || {
            let other = r(rect(-10.0, -20.0, 30.0, 20.0)).difference(&r(circle(10.0, 0.0, 10.0)));
            plate().intersection(&other)
        },
    );
    case(
        t,
        "holed - holed, shifted",
        400.0 + 100.0 * PI - lens(10.0, 10.0, 10.0),
        "i2 h0 r10",
        || {
            let other = r(rect(-10.0, -20.0, 30.0, 20.0)).difference(&r(circle(10.0, 0.0, 10.0)));
            plate().difference(&other)
        },
    );
    case(t, "U | bar closing it", 900.0, "i1 h1 L8", || {
        let u = r(rect(0.0, 0.0, 30.0, 30.0)).difference(&r(rect(10.0, 10.0, 20.0, 30.0)));
        u.union(&r(rect(0.0, 25.0, 30.0, 35.0)))
    });
    case(t, "U | bar closing it, flush", 1000.0, "i1 h1 L8", || {
        let u = r(rect(0.0, 0.0, 30.0, 30.0)).difference(&r(rect(10.0, 10.0, 20.0, 30.0)));
        u.union(&r(rect(0.0, 30.0, 30.0, 40.0)))
    });
    case(
        t,
        "ring - ring, crossing twice",
        PI * 36.0 - lens(10.0, 10.0, 10.0) + 2.0 * lens(10.0, 8.0, 10.0) - lens(8.0, 8.0, 10.0),
        "r8,10",
        || {
            let ring = |x: f64| r(circle(x, 0.0, 10.0)).difference(&r(circle(x, 0.0, 8.0)));
            ring(0.0).difference(&ring(10.0))
        },
    );
}

/// Of the strip x in a..b, what is inside the circle of radius r, above the
/// x axis.
fn in_hole_x(a: f64, b: f64, r: f64) -> f64 {
    let f = |x: f64| x / 2.0 * (r * r - x * x).max(0.0).sqrt() + r * r / 2.0 * (x / r).asin();
    (f(a.max(b)) - f(a.min(b))).abs()
}

fn grids(t: &mut Tally) {
    println!("\n# Booleans: 900 holes");
    let plate = || r(rect(0.0, 0.0, 310.0, 310.0));
    let at = |k: usize| (10.0 + 10.0 * (k % 30) as f64, 10.0 + 10.0 * (k / 30) as f64);
    let hex_area = 1.5 * 3f64.sqrt() * 16.0;
    case(
        t,
        "plate - 900 circles, one at a time",
        96100.0 - 900.0 * 9.0 * PI,
        "i1 h900 L4 A1800 r3",
        || {
            (0..900).fold(plate(), |p, k| {
                p.difference(&r(circle(at(k).0, at(k).1, 3.0)))
            })
        },
    );
    case(
        t,
        "plate - (900 circles united)",
        96100.0 - 900.0 * 9.0 * PI,
        "i1 h900 L4 A1800 r3",
        || {
            let holes = (0..900).fold(Region::default(), |p, k| {
                p.union(&r(circle(at(k).0, at(k).1, 3.0)))
            });
            plate().difference(&holes)
        },
    );
    case(
        t,
        "plate - 900 hexagons, one at a time",
        96100.0 - 900.0 * hex_area,
        "i1 h900 L5404 A0",
        || {
            (0..900).fold(plate(), |p, k| {
                p.difference(&r(hexagon(at(k).0, at(k).1, 4.0)))
            })
        },
    );
    case(
        t,
        "plate - (900 hexagons united)",
        96100.0 - 900.0 * hex_area,
        "i1 h900 L5404 A0",
        || {
            let holes = (0..900).fold(Region::default(), |p, k| {
                p.union(&r(hexagon(at(k).0, at(k).1, 4.0)))
            });
            plate().difference(&holes)
        },
    );
    // Circles that overlap their four neighbors: what's left is a frame and
    // 29 x 29 four-pointed islands.
    let united = 900.0 * PI * 5.5 * 5.5 - 1740.0 * lens(5.5, 5.5, 10.0);
    case(
        t,
        "plate - 900 overlapping circles",
        96100.0 - united,
        "i842 h1 L4 r5.5",
        || {
            (0..900).fold(plate(), |p, k| {
                p.difference(&r(circle(at(k).0, at(k).1, 5.5)))
            })
        },
    );
    case(
        t,
        "plate - 900 overlapping circles, shuffled",
        96100.0 - united,
        "i842 h1 L4 r5.5",
        || {
            (0..900).fold(plate(), |p, k| {
                let k = k * 367 % 900;
                p.difference(&r(circle(at(k).0, at(k).1, 5.5)))
            })
        },
    );
    case(
        t,
        "900 overlapping circles united",
        united,
        "i1 h841 L0 r5.5",
        || {
            (0..900).fold(Region::default(), |p, k| {
                p.union(&r(circle(at(k).0, at(k).1, 5.5)))
            })
        },
    );
    case(
        t,
        "900 overlapping circles united, shuffled",
        united,
        "i1 h841 L0 r5.5",
        || {
            (0..900).fold(Region::default(), |p, k| {
                let k = k * 367 % 900;
                p.union(&r(circle(at(k).0, at(k).1, 5.5)))
            })
        },
    );
    // Squares that share their edges exactly.
    case(
        t,
        "900 squares united, edge to edge",
        90000.0,
        "i1 h0 A0",
        || {
            (0..900).fold(Region::default(), |p, k| {
                let (x, y) = at(k);
                p.union(&r(rect(x - 5.0, y - 5.0, x + 5.0, y + 5.0)))
            })
        },
    );
    case(
        t,
        "plate - 900 squares, edge to edge",
        96100.0 - 90000.0,
        "i1 h1 L8",
        || {
            (0..900).fold(plate(), |p, k| {
                let (x, y) = at(k);
                p.difference(&r(rect(x - 5.0, y - 5.0, x + 5.0, y + 5.0)))
            })
        },
    );
    case(
        t,
        "plate - 900 offset by -1",
        308.0 * 308.0 - 900.0 * 16.0 * PI,
        "i1 h900 L4 A1800 r4",
        || {
            let holes = (0..900).fold(Region::default(), |p, k| {
                p.union(&r(circle(at(k).0, at(k).1, 3.0)))
            });
            plate().difference(&holes).offset(-1.0)
        },
    );
}

fn offsets(t: &mut Tally) {
    println!("\n# Offsets");
    let rr = || r(rrect(0.0, 0.0, 40.0, 20.0, 5.0));
    case(
        t,
        "rrect offset -2",
        rrect_area(36.0, 16.0, 3.0),
        "i1 h0 L4 A4 r3",
        || rr().offset(-2.0),
    );
    case(
        t,
        "rrect offset +2",
        rrect_area(44.0, 24.0, 7.0),
        "i1 h0 L4 A4 r7",
        || rr().offset(2.0),
    );
    case(
        t,
        "rrect offset -4.999",
        rrect_area(30.002, 10.002, 0.001),
        "i1 h0 L4 A4 r0.001",
        || rr().offset(-4.999),
    );
    case(
        t,
        "rrect offset -5, its radius",
        300.0,
        "i1 h0 L4 A0",
        || rr().offset(-5.0),
    );
    case(
        t,
        "rrect offset -5.001",
        29.998 * 9.998,
        "i1 h0 L4 A0",
        || rr().offset(-5.001),
    );
    case(
        t,
        "rrect offset -9.999",
        20.002 * 0.002,
        "i1 h0 L4 A0",
        || rr().offset(-9.999),
    );
    case(t, "rrect offset -10, to nothing", 0.0, "i0", || {
        rr().offset(-10.0)
    });
    case(t, "rrect offset -12, to nothing", 0.0, "i0", || {
        rr().offset(-12.0)
    });
    case(
        t,
        "rrect offset +2 then -2",
        rrect_area(40.0, 20.0, 5.0),
        "i1 h0 L4 A4 r5",
        || rr().offset(2.0).offset(-2.0),
    );
    case(
        t,
        "rrect offset -2 then +2",
        rrect_area(40.0, 20.0, 5.0),
        "i1 h0 L4 A4 r5",
        || rr().offset(-2.0).offset(2.0),
    );
    case(t, "circle offset -3", 49.0 * PI, "i1 h0 L0 A2 r7", || {
        r(circle(0.0, 0.0, 10.0)).offset(-3.0)
    });
    case(t, "circle offset +3", 169.0 * PI, "i1 h0 L0 A2 r13", || {
        r(circle(0.0, 0.0, 10.0)).offset(3.0)
    });

    let plate = || r(rect(-20.0, -20.0, 20.0, 20.0)).difference(&r(circle(0.0, 0.0, 10.0)));
    case(
        t,
        "holed offset -2",
        36.0 * 36.0 - 144.0 * PI,
        "i1 h1 L4 A2 r12",
        || plate().offset(-2.0),
    );
    case(
        t,
        "holed offset +2",
        1600.0 + 320.0 + 4.0 * PI - 64.0 * PI,
        "i1 h1 L4 A6 r2,8",
        || plate().offset(2.0),
    );
    case(
        t,
        "holed offset +10, hole to nothing",
        1600.0 + 1600.0 + 100.0 * PI,
        "i1 h0 L4 A4 r10",
        || plate().offset(10.0),
    );
    case(
        t,
        "holed offset +12, hole to nothing",
        1600.0 + 160.0 * 12.0 + 144.0 * PI,
        "i1 h0 L4 A4 r12",
        || plate().offset(12.0),
    );
    // The hole's edge 10 from the plate's: at 5 they meet, at 6 it breaks
    // into four corners.
    let corner = |d: f64| {
        // What is left in one corner: of the square from the corner of the
        // shrunk plate to the axes, what is outside the grown hole.
        let (h, rad) = (20.0 - d, 10.0 + d);
        let x0 = (rad * rad - h * h).sqrt();
        h * (h - x0) - (in_hole_x(x0, h, rad))
    };
    case(
        t,
        "holed offset -6, into four",
        4.0 * corner(6.0),
        "i4 h0 L8 A4 r16",
        || plate().offset(-6.0),
    );
    case(
        t,
        "holed offset -5, touching",
        4.0 * corner(5.0),
        "i4 h0 L8 A4 r15",
        || plate().offset(-5.0),
    );
    case(
        t,
        "holed offset -4.999",
        30.002 * 30.002 - PI * 14.999 * 14.999,
        "i1 h1 L4 A2 r14.999",
        || plate().offset(-4.999),
    );
    case(
        t,
        "holed offset -5.001",
        4.0 * corner(5.001),
        "i4 h0 L8 A4 r15.001",
        || plate().offset(-5.001),
    );

    // Two 20 squares, a neck 10 long and 4 wide between them.
    let dumbbell = || {
        r(poly(&[
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 8.0),
            (30.0, 8.0),
            (30.0, 0.0),
            (50.0, 0.0),
            (50.0, 20.0),
            (30.0, 20.0),
            (30.0, 12.0),
            (20.0, 12.0),
            (20.0, 20.0),
            (0.0, 20.0),
        ]))
    };
    // Each square's, and what reaches into the neck's mouth between the
    // rounds of its two corners.
    let bump = 2.0 * (6.0 - (5f64.sqrt() + 4.5 * (2f64 / 3.0).asin()));
    case(
        t,
        "dumbbell offset -3, into two",
        2.0 * (196.0 + bump),
        "i2 h0 L10 A4 r3",
        || dumbbell().offset(-3.0),
    );
    case(
        t,
        "dumbbell offset -2, neck to nothing",
        2.0 * (256.0 + 8.0 - 2.0 * PI),
        "i2 h0 L10 A4 r2",
        || dumbbell().offset(-2.0),
    );
    case(
        t,
        "dumbbell offset -1",
        676.0 - PI,
        "i1 h0 L12 A4 r1",
        || dumbbell().offset(-1.0),
    );
    case(
        t,
        "dumbbell offset +1",
        840.0 + 172.0 + 8.0 * PI / 4.0 - 4.0,
        "i1 h0 L12 A8 r1",
        || dumbbell().offset(1.0),
    );
    // The squares' rounds meet over the neck, leaving a notch each side.
    let notched = 2.0 * rrect_area(32.0, 32.0, 6.0) - 40.0 - 4.0 * in_hole_x(5.0, 6.0, 6.0);
    case(
        t,
        "dumbbell offset +6, neck filled",
        notched,
        "i1 h0 L6 A8 r6",
        || dumbbell().offset(6.0),
    );
    case(
        t,
        "dumbbell offset +5, rounds touching",
        2.0 * rrect_area(30.0, 30.0, 5.0),
        "i1 h0 L6 A8 r5",
        || dumbbell().offset(5.0),
    );
    case(t, "square offset -6, to nothing", 0.0, "i0", || {
        r(rect(0.0, 0.0, 10.0, 10.0)).offset(-6.0)
    });
    case(t, "square offset -5, to nothing", 0.0, "i0", || {
        r(rect(0.0, 0.0, 10.0, 10.0)).offset(-5.0)
    });

    let side = 20.0;
    let tri = || {
        r(poly(&[
            (0.0, 0.0),
            (side, 0.0),
            (side / 2.0, side * 3f64.sqrt() / 2.0),
        ]))
    };
    let tri_area = 3f64.sqrt() / 4.0 * side * side;
    let inradius = side / (2.0 * 3f64.sqrt());
    case(
        t,
        "triangle offset +2",
        tri_area + 3.0 * side * 2.0 + 4.0 * PI,
        "i1 h0 L3 A3 r2",
        || tri().offset(2.0),
    );
    case(
        t,
        "triangle offset -2",
        tri_area * ((inradius - 2.0) / inradius).powi(2),
        "i1 h0 L3 A0",
        || tri().offset(-2.0),
    );
    // An L: 20 x 20 less its top right 10 x 10. Five convex corners, one
    // concave.
    let l = || {
        r(poly(&[
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 10.0),
            (10.0, 10.0),
            (10.0, 20.0),
            (0.0, 20.0),
        ]))
    };
    case(
        t,
        "L offset +2",
        300.0 + 80.0 * 2.0 + 5.0 * PI - 4.0,
        "i1 h0 L6 A5 r2",
        || l().offset(2.0),
    );
    case(
        t,
        "L offset -2",
        300.0 - 80.0 * 2.0 + 5.0 * 4.0 - PI,
        "i1 h0 L6 A1 r2",
        || l().offset(-2.0),
    );
    // A star: sharp both ways.
    let star = || {
        let pts: Vec<_> = (0..10)
            .map(|i| {
                let a = PI / 5.0 * i as f64;
                let rad = if i % 2 == 0 { 10.0 } else { 4.0 };
                (rad * a.cos(), rad * a.sin())
            })
            .collect();
        r(poly(&pts))
    };
    let star_area = 200.0 * (PI / 5.0).sin();
    let around = 10.0 * (116.0 - 80.0 * (PI / 5.0).cos()).sqrt();
    // A point's angle, and a notch's, inside the star.
    let point = 2.0 * (4.0 * (PI / 5.0).sin()).atan2(10.0 - 4.0 * (PI / 5.0).cos());
    let notch = 1.6 * PI - point;
    let grown = star_area + around + 5.0 * (PI - point) / 2.0 - 5.0 * ((notch - PI) / 2.0).tan();
    let shrunk = star_area - around + 5.0 / (point / 2.0).tan() - 5.0 * (notch - PI) / 2.0;
    case(t, "star offset +1", grown, "i1 h0 L10 A5 r1", || {
        star().offset(1.0)
    });
    case(t, "star offset -1", shrunk, "i1 h0 L10 A5 r1", || {
        star().offset(-1.0)
    });

    println!("\n# Offsets: small, and near a radius");
    for d in [1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-8] {
        for s in [-1.0, 1.0] {
            let d = d * s;
            case(
                t,
                &format!("rrect offset {d:+e}"),
                rrect_area(40.0 + 2.0 * d, 20.0 + 2.0 * d, 5.0 + d),
                "i1 h0 L4 A4",
                || rr().offset(d),
            );
        }
    }
    for e in [1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-8] {
        for s in [-1.0, 1.0] {
            let d = -5.0 + e * s;
            let expected = if d > -5.0 {
                rrect_area(40.0 + 2.0 * d, 20.0 + 2.0 * d, 5.0 + d)
            } else {
                (40.0 + 2.0 * d) * (20.0 + 2.0 * d)
            };
            // To what cavalier takes for one point, 1e-5, around the outline.
            case_tol(
                t,
                &format!("rrect offset -5 {:+e}", e * s),
                expected,
                3e-6,
                "i1 h0 L4",
                || rr().offset(d),
            );
        }
    }
    // A fillet inside a corner: shrunk past its radius it is sharp, grown
    // it's still an arc.
    let filleted = || {
        let mut p = Polyline::new_closed();
        for (x, y, b) in [
            (0.0, 0.0, 0.0),
            (20.0, 0.0, 0.0),
            (20.0, 10.0, 0.0),
            (13.0, 10.0, -(PI / 8.0).tan()),
            (10.0, 13.0, 0.0),
            (10.0, 20.0, 0.0),
            (0.0, 20.0, 0.0),
        ] {
            p.add(x, y, b);
        }
        r(p)
    };
    let fl = 300.0 + 9.0 - 9.0 * PI / 4.0;
    let perimeter = 80.0 - 6.0 + 1.5 * PI;
    for d in [1.0, 2.999, 3.0, 3.001, 4.0] {
        // Growing: the fillet's radius 3 - d, to nothing at 3, then a
        // sharp corner.
        let grown = 300.0 + 80.0 * d + 5.0 * PI * d * d / 4.0 - d * d
            + if d < 3.0 {
                (3.0 - d).powi(2) * (1.0 - PI / 4.0)
            } else {
                0.0
            };
        case(
            t,
            &format!("filleted L offset +{d}"),
            grown,
            "i1 h0",
            || filleted().offset(d),
        );
        let _ = (fl, perimeter);
        let shrunk = 300.0 - 80.0 * d + 5.0 * d * d - d * d + (3.0 + d).powi(2) * (1.0 - PI / 4.0);
        case(
            t,
            &format!("filleted L offset -{d}"),
            shrunk,
            "i1 h0 L6 A1",
            || filleted().offset(-d),
        );
    }
}

fn near(t: &mut Tally) {
    println!("\n# Near tangent");
    let big = || r(circle(0.0, 0.0, 10.0));
    for e in [1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-9, 1e-12] {
        for s in [-1.0, 1.0] {
            let e: f64 = e * s;
            // Inside, e past touching.
            case_tol(
                t,
                &format!("circle - circle inside, tangent {e:+e}"),
                100.0 * PI - lens(10.0, 4.0, 6.0 + e),
                3e-6,
                "L0 r4,10",
                || big().difference(&r(circle(6.0 + e, 0.0, 4.0))),
            );
            case_tol(
                t,
                &format!("circle - circle inside, tangent {e:+e}, turned"),
                100.0 * PI - lens(10.0, 4.0, 6.0 + e),
                3e-6,
                "L0 r4,10",
                || big().difference(&r(circle((6.0 + e) * 0.6, (6.0 + e) * 0.8, 4.0))),
            );
            case_tol(
                t,
                &format!("circle | circle outside, tangent {e:+e}"),
                116.0 * PI - lens(10.0, 4.0, 14.0 + e),
                3e-6,
                "L0 r4,10",
                || big().union(&r(circle((14.0 + e) * 0.6, (14.0 + e) * 0.8, 4.0))),
            );
            // A rectangle's edge e from another's.
            case_tol(
                t,
                &format!("rect - rect, edge {e:+e} from flush"),
                180.0 - 4.0 * e.min(0.0),
                3e-6,
                "",
                || r(rect(0.0, 0.0, 20.0, 10.0)).difference(&r(rect(15.0, 3.0, 20.0 + e, 7.0))),
            );
            case_tol(
                t,
                &format!("rect | rect, gap {e:+e}"),
                200.0 + e.min(0.0) * 10.0,
                3e-6,
                "",
                || r(rect(0.0, 0.0, 10.0, 10.0)).union(&r(rect(10.0 + e, 0.0, 20.0 + e, 10.0))),
            );
            // cavalier's issue 84: a rectangle on part of another's edge,
            // e into it.
            case_tol(
                t,
                &format!("rect | rect on part of its edge, {e:+e} in"),
                1400.0 + 40.0 * e.min(0.0),
                3e-6,
                "",
                || r(rect(0.0, 0.0, 100.0, 10.0)).union(&r(rect(30.0, 10.0 - e, 70.0, 20.0))),
            );
            case_tol(
                t,
                &format!("rect & rect on part of its edge, {e:+e} in"),
                40.0 * e.max(0.0),
                3e-6,
                "",
                || {
                    r(rect(0.0, 0.0, 100.0, 10.0)).intersection(&r(rect(
                        30.0,
                        10.0 - e,
                        70.0,
                        20.0,
                    )))
                },
            );
        }
    }
}

// Fuzzing

/// The last panic, and where.
static PANIC: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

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
                (
                    rect(cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0),
                    format!(
                        "rect({:?}, {:?}, {:?}, {:?})",
                        cx - w / 2.0,
                        cy - h / 2.0,
                        cx + w / 2.0,
                        cy + h / 2.0
                    ),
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
                    (self.range(0.0, 180.0)).round()
                } else {
                    0.0
                };
                (
                    rrect_at(cx, cy, w, h, rad, turn, grid),
                    format!("rrect_at({cx:?}, {cy:?}, {w:?}, {h:?}, {rad:?}, {turn:?}, {grid:?})"),
                )
            }
        }
    }
}

/// How far a point is from a region's outlines.
fn distance(region: &Region, x: f64, y: f64) -> f64 {
    region
        .loops()
        .filter_map(|p| p.closest_point(Vector2::new(x, y), 1e-12))
        .map(|c| c.distance)
        .fold(f64::MAX, f64::min)
}

const OPS: [&str; 3] = ["|", "&", "-"];

fn apply(a: &Region, b: &Region, op: usize) -> Region {
    match op {
        0 => a.union(b),
        1 => a.intersection(b),
        _ => a.difference(b),
    }
}

fn truth(a: bool, b: bool, op: usize) -> bool {
    match op {
        0 => a || b,
        1 => a && b,
        _ => a && !b,
    }
}

/// Random A = s1 op s2, then A or, and, and less C = s3: each checked at 300
/// points against what the shapes themselves say of the point, and by area:
/// |A or C| + |A and C| = |A| + |C|, and |A - C| + |A and C| = |A|, to
/// 1e-4: cavalier takes points 1e-5 apart for one, so the areas are out by
/// that times the way around.
fn fuzz_booleans(t: &mut Tally, grid: f64, turned: bool, n: usize) {
    let name = format!(
        "fuzz booleans, grid {grid}{}",
        if turned { ", turned" } else { "" }
    );
    if t.filter
        .as_ref()
        .is_some_and(|x| !name.contains(x.as_str()))
    {
        return;
    }
    t.cases += 1;
    let start = Instant::now();
    let mut rng = Rng(0x9E3779B97F4A7C15 ^ (grid.to_bits().wrapping_mul(31)) ^ turned as u64);
    let (mut wrong, mut panics, mut shown) = (0, 0, 0);
    for _ in 0..n {
        let shapes: Vec<(Pl, String)> = (0..3).map(|_| rng.shape(grid, turned)).collect();
        let op1 = (rng.next() * 3.0) as usize;
        let points: Vec<(f64, f64)> = (0..300)
            .map(|_| (rng.range(0.0, 40.0), rng.range(0.0, 40.0)))
            .collect();
        let text = format!(
            "A = {} {} {}, C = {}",
            shapes[0].1, OPS[op1], shapes[1].1, shapes[2].1
        );
        let regions: Vec<Region> = shapes.iter().map(|s| r(s.0.clone())).collect();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let ab = apply(&regions[0], &regions[1], op1);
            let c = &regions[2];
            let outs: Vec<Region> = (0..3).map(|op| apply(&ab, c, op)).collect();
            let clear: Vec<(f64, f64, Vec<bool>)> = points
                .iter()
                .filter(|&&(x, y)| regions.iter().all(|s| distance(s, x, y) > 1e-3))
                .map(|&(x, y)| (x, y, regions.iter().map(|s| s.contains(x, y)).collect()))
                .collect();
            let mut bad = Vec::new();
            let misses = clear
                .iter()
                .filter(|(x, y, inside)| ab.contains(*x, *y) != truth(inside[0], inside[1], op1))
                .count();
            if misses > 0 {
                bad.push(format!("A wrong at {misses} of {} points", clear.len()));
            }
            for (op, out) in outs.iter().enumerate() {
                let misses = clear
                    .iter()
                    .filter(|(x, y, inside)| {
                        out.contains(*x, *y)
                            != truth(truth(inside[0], inside[1], op1), inside[2], op)
                    })
                    .count();
                if misses > 0 {
                    bad.push(format!(
                        "A {} C wrong at {misses} of {} points",
                        OPS[op],
                        clear.len()
                    ));
                }
            }
            let (u, i, d) = (outs[0].area(), outs[1].area(), outs[2].area());
            if (u + i - ab.area() - c.area()).abs() > 1e-4 {
                bad.push(format!(
                    "|A or C| + |A and C| - |A| - |C| = {:e}",
                    u + i - ab.area() - c.area()
                ));
            }
            if (d + i - ab.area()).abs() > 1e-4 {
                bad.push(format!(
                    "|A - C| + |A and C| - |A| = {:e}",
                    d + i - ab.area()
                ));
            }
            if !bad.is_empty() {
                bad.push(format!(
                    "A {}, C {}, or {}, and {}, less {}",
                    describe(&ab),
                    describe(c),
                    describe(&outs[0]),
                    describe(&outs[1]),
                    describe(&outs[2])
                ));
            }
            bad
        }));
        let bad = match result {
            Ok(bad) if bad.is_empty() => continue,
            Ok(bad) => {
                wrong += 1;
                bad.join("; ")
            }
            Err(_) => {
                panics += 1;
                format!("panicked: {}", PANIC.lock().unwrap())
            }
        };
        if shown < 6 {
            shown += 1;
            println!("    {text}: {bad}");
        }
    }
    let ok = if wrong + panics == 0 { "ok  " } else { "FAIL" };
    println!(
        "{name:<44} {ok}  {n} cases, {wrong} wrong, {panics} panicked, {:.0} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    if wrong + panics > 0 {
        t.failed.push(name);
    }
}

/// Checks an offset at points: one is in what a region grows to if it's in
/// the region or within d of its outline, and in what it shrinks to if it's
/// in the region and further than d from its outline. Returns the first
/// point that's wrong.
fn check_offset(region: &Region, out: &Region, d: f64, rng: &mut Rng, n: usize) -> Option<String> {
    let b = region.bbox();
    let m = d.abs() + 1.0;
    for _ in 0..n {
        let (x, y) = (rng.range(b[0] - m, b[2] + m), rng.range(b[1] - m, b[3] + m));
        let dist = distance(region, x, y);
        if (dist - d.abs()).abs() < 1e-3 || dist < 1e-3 {
            continue;
        }
        let inside = region.contains(x, y);
        let want = if d > 0.0 {
            inside || dist < d
        } else {
            inside && dist > -d
        };
        if out.contains(x, y) != want {
            return Some(format!(
                "at ({x:.4}, {y:.4}) wanted {want}, {dist:.4} from the outline"
            ));
        }
    }
    None
}

fn fuzz_offsets(t: &mut Tally, grid: f64, turned: bool, n: usize) {
    let name = format!(
        "fuzz offsets, grid {grid}{}",
        if turned { ", turned" } else { "" }
    );
    if t.filter
        .as_ref()
        .is_some_and(|x| !name.contains(x.as_str()))
    {
        return;
    }
    t.cases += 1;
    let start = Instant::now();
    let mut rng = Rng(0xD1B54A32D192ED03 ^ (grid.to_bits().wrapping_mul(31)) ^ turned as u64);
    let (mut wrong, mut panics, mut shown) = (0, 0, 0);
    for _ in 0..n {
        let shapes: Vec<(Pl, String)> = (0..3).map(|_| rng.shape(grid, turned)).collect();
        let (op1, op2) = ((rng.next() * 3.0) as usize, (rng.next() * 3.0) as usize);
        let g = if grid > 0.0 { grid } else { 1e-9 };
        let d = ((rng.range(-4.0, 4.0)) / g).round() * g;
        if d == 0.0 {
            continue;
        }
        let text = format!(
            "(({} {} {}) {} {}).offset({d:?})",
            shapes[0].1, OPS[op1], shapes[1].1, OPS[op2], shapes[2].1
        );
        let regions: Vec<Region> = shapes.iter().map(|s| r(s.0.clone())).collect();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let region = apply(&apply(&regions[0], &regions[1], op1), &regions[2], op2);
            let out = region.offset(d);
            check_offset(&region, &out, d, &mut rng, 300)
        }));
        let bad = match result {
            Ok(None) => continue,
            Ok(Some(bad)) => {
                wrong += 1;
                bad
            }
            Err(_) => {
                panics += 1;
                format!("panicked: {}", PANIC.lock().unwrap())
            }
        };
        if shown < 6 {
            shown += 1;
            println!("    {text}: {bad}");
        }
    }
    let ok = if wrong + panics == 0 { "ok  " } else { "FAIL" };
    println!(
        "{name:<44} {ok}  {n} cases, {wrong} wrong, {panics} panicked, {:.0} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    if wrong + panics > 0 {
        t.failed.push(name);
    }
}

/// The same offsets done both ways, cavalier's `Shape` and each loop alone:
/// how often each is wrong, and how often a wrong one would be caught by
/// the two differing in area.
fn fuzz_offsets_both(t: &mut Tally, grid: f64, turned: bool, n: usize) {
    let name = format!(
        "fuzz offsets both ways, grid {grid}{}",
        if turned { ", turned" } else { "" }
    );
    if t.filter
        .as_ref()
        .is_some_and(|x| !name.contains(x.as_str()))
    {
        return;
    }
    t.cases += 1;
    let start = Instant::now();
    let mut rng = Rng(0xD1B54A32D192ED03 ^ (grid.to_bits().wrapping_mul(31)) ^ turned as u64);
    let was = region::OFFSETS.get();
    // Wrong by loops, by Shape, and by either with the two agreeing.
    let (mut loops, mut shape, mut silent, mut panics, mut shown) = (0, 0, 0, 0, 0);
    for _ in 0..n {
        let shapes: Vec<(Pl, String)> = (0..3).map(|_| rng.shape(grid, turned)).collect();
        let (op1, op2) = ((rng.next() * 3.0) as usize, (rng.next() * 3.0) as usize);
        let g = if grid > 0.0 { grid } else { 1e-9 };
        let d = ((rng.range(-4.0, 4.0)) / g).round() * g;
        if d == 0.0 {
            continue;
        }
        let text = format!(
            "(({} {} {}) {} {}).offset({d:?})",
            shapes[0].1, OPS[op1], shapes[1].1, OPS[op2], shapes[2].1
        );
        let regions: Vec<Region> = shapes.iter().map(|s| r(s.0.clone())).collect();
        let seed = rng.0;
        let result = catch_unwind(AssertUnwindSafe(|| {
            let region = apply(&apply(&regions[0], &regions[1], op1), &regions[2], op2);
            region::OFFSETS.set(2);
            let by_loops = region.offset(d);
            region::OFFSETS.set(1);
            let by_shape = region.offset(d);
            let bad_loops = check_offset(&region, &by_loops, d, &mut Rng(seed), 300);
            let bad_shape = check_offset(&region, &by_shape, d, &mut Rng(seed), 300);
            let agree = (by_loops.area() - by_shape.area()).abs() < 1e-6 * by_loops.area().max(1.0);
            (bad_loops, bad_shape, agree)
        }));
        rng.next();
        match result {
            Ok((bad_loops, bad_shape, agree)) => {
                loops += bad_loops.is_some() as usize;
                shape += bad_shape.is_some() as usize;
                if agree && (bad_loops.is_some() || bad_shape.is_some()) {
                    silent += 1;
                    if shown < 6 {
                        shown += 1;
                        println!("    {text}: both {}", bad_loops.or(bad_shape).unwrap());
                    }
                }
            }
            Err(_) => panics += 1,
        }
    }
    region::OFFSETS.set(was);
    let ok = if silent + panics == 0 { "ok  " } else { "FAIL" };
    println!(
        "{name:<44} {ok}  {n} cases, {loops} wrong by loops, {shape} by Shape, {silent} with the two agreeing, {panics} panicked, {:.0} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    if silent + panics > 0 {
        t.failed.push(name);
    }
}

/// Checks a region at 90,000 points of 0..40 each way against what it
/// should be there, which is None where that is too close to call.
fn case_points(
    t: &mut Tally,
    name: &str,
    f: impl FnOnce() -> Region,
    truth: impl Fn(f64, f64) -> Option<bool>,
) {
    if t.filter
        .as_ref()
        .is_some_and(|x| !name.contains(x.as_str()))
    {
        return;
    }
    t.cases += 1;
    let start = Instant::now();
    let Ok(region) = catch_unwind(AssertUnwindSafe(f)) else {
        println!("{name:<44} FAIL  panicked: {}", PANIC.lock().unwrap());
        t.failed.push(name.to_string());
        return;
    };
    let ms = start.elapsed().as_secs_f64() * 1e3;
    let (mut misses, mut n) = (0, 0);
    for i in 0..300 {
        for j in 0..300 {
            let (x, y) = (
                -2.0 + 44.0 * (i as f64 + 0.37) / 300.0,
                -2.0 + 44.0 * (j as f64 + 0.61) / 300.0,
            );
            if let Some(want) = truth(x, y) {
                n += 1;
                misses += (region.contains(x, y) != want) as usize;
            }
        }
    }
    println!(
        "{name:<44} {}  area {:<16.9} wrong at {misses} of {n} points, {:.1} mm2 {} {ms:.2} ms",
        if misses == 0 { "ok  " } else { "FAIL" },
        region.area(),
        misses as f64 * (44.0f64 / 300.0).powi(2),
        describe(&region),
    );
    if misses > 0 {
        t.failed.push(name.to_string());
    }
    write_svg(name, &region);
}

/// What an offset should be at a point, by how far the point is from the
/// outline it is of.
fn offset_truth(region: &Region, d: f64, x: f64, y: f64) -> Option<bool> {
    let dist = distance(region, x, y);
    if (dist - d.abs()).abs() < 1e-3 || dist < 1e-3 {
        return None;
    }
    let inside = region.contains(x, y);
    Some(if d > 0.0 {
        inside || dist < d
    } else {
        inside && dist > -d
    })
}

/// What fuzzing found, at more cases than a run of this does: each wrong
/// here, with cavalier's options as they are by default.
fn found(t: &mut Tally) {
    println!("\n# Found by fuzzing");
    // A vertex of C, (17.82, 11.01), is 1.6e-5 inside the circle: just over
    // the 1e-5 cavalier takes for touching.
    let a = r(rect(10.535, 17.31, 28.665, 33.71)).union(&r(circle(12.89, 15.2, 6.47)));
    let c = r(rrect_at(19.7, 19.68, 12.24, 17.34, 4.24, 0.0, 0.01));
    for (op, name) in OPS.iter().enumerate() {
        case_points(
            t,
            &format!("(rect | circle) {name} rrect, a vertex 1.6e-5 in"),
            || apply(&a, &c, op),
            |x, y| {
                (distance(&a, x, y) > 1e-3 && distance(&c, x, y) > 1e-3)
                    .then(|| truth(a.contains(x, y), c.contains(x, y), op))
            },
        );
    }
    let was = region::OFFSETS.get();
    for (mode, how) in [(2, "by loops"), (1, "by Shape")] {
        region::OFFSETS.set(mode);
        // A notch 0.006 deep in a straight edge, where two arcs end.
        let notched = r(circle(
            23.759405284421003,
            20.750917369123282,
            2.2770101203398845,
        ))
        .union(&r(circle(
            20.886148286974453,
            27.110626851260754,
            4.989220185028508,
        )))
        .intersection(&r(rect(
            11.482442583886732,
            15.044982944852471,
            23.760277966202104,
            27.942277861337246,
        )));
        let d = 3.8410586770000004;
        case_points(
            t,
            &format!("notched offset +3.84, {how}"),
            || notched.offset(d),
            |x, y| offset_truth(&notched, d, x, y),
        );
        // Two slabs 6 wide, to nothing at 3, where they cross.
        let slabs = r(rrect_at(18.0, 32.0, 18.0, 6.0, 1.0, 0.0, 1.0))
            .union(&r(rrect_at(9.0, 31.0, 6.0, 12.0, 2.0, 0.0, 1.0)));
        case_points(
            t,
            &format!("slabs offset -3, {how}"),
            || slabs.offset(-3.0),
            |x, y| offset_truth(&slabs, -3.0, x, y),
        );
        let bits = r(rect(8.0, 11.5, 24.0, 18.5))
            .difference(&r(circle(14.0, 13.0, 10.0)))
            .union(&r(circle(26.0, 17.0, 5.0)));
        case_points(
            t,
            &format!("bits offset -4, {how}"),
            || bits.offset(-4.0),
            |x, y| offset_truth(&bits, -4.0, x, y),
        );
    }
    region::OFFSETS.set(was);
}

// Béziers

/// What `reference.py` prints: build123d's numbers for the squiggle, in the
/// units it imports the SVG in.
mod reference {
    pub const IMPORT_SIZE: (f64, f64) = (1381.1200564478079, 705.6724278301292);
    pub const IMPORT_AREA: f64 = 704600.8168885364;
    pub const LINE: f64 = 102.66254121445299;
    pub const INNER_AREA: f64 = 357965.09469193354;
    pub const OUTLINED_AREA: f64 = 346666.6064251561;
    pub const SCALED_AREA: f64 = 42.78565493873631;
    pub const SCALED_OUTLINED_AREA: f64 = 21.050724377962176;
    pub const OFFSET_HALF_IN: f64 = 523034.9635672239;
    pub const OFFSET_HALF_OUT: f64 = 902700.5576055973;
    pub const OFFSET_OUT: f64 = 1117354.1419922202;
    /// And GEOS's, of the outline as a polygon of 28,400 points: lines to
    /// offset, and area.
    pub const POLYGON_OFFSETS: [(f64, f64); 4] = [
        (-1.0, 358149.92149712256),
        (-0.5, 523088.9494916375),
        (0.5, 902668.0112775697),
        (1.0, 1117289.2359323867),
    ];
}

/// The squiggle's path, as the SVG has it: potrace's, in tenths of a point,
/// y up.
fn squiggle() -> BezPath {
    let svg =
        std::fs::read_to_string("../../games/set/squiggle.svg").expect("games/set/squiggle.svg");
    let d = svg
        .split(" d=\"")
        .nth(1)
        .expect("a path")
        .split('"')
        .next()
        .unwrap();
    BezPath::from_svg(&d.replace('\n', " ")).expect("path data")
}

fn scaled(path: &BezPath, sx: f64, sy: f64) -> BezPath {
    let b = path.bounding_box();
    let mut out = path.clone();
    out.apply_affine(
        Affine::scale_non_uniform(sx, sy) * Affine::translate((-b.center().x, -b.center().y)),
    );
    out
}

/// Loops as a region: those inside an odd number of others are holes.
fn region_of(plines: &[Pl]) -> Region {
    let (mut outers, mut holes) = (Vec::new(), Vec::new());
    for (i, p) in plines.iter().enumerate() {
        let v = p.at(0);
        let depth = plines
            .iter()
            .enumerate()
            .filter(|&(j, q)| j != i && q.winding_number(Vector2::new(v.x, v.y)) != 0)
            .count();
        if depth % 2 == 0 {
            outers.push(p.clone());
        } else {
            holes.push(p.clone());
        }
    }
    Region::from_loops(outers, holes)
}

fn fit_row(t: &mut Tally, name: &str, path: &BezPath) {
    for tol in [0.01, 0.001, 0.0001] {
        let name = format!("fit {name} to {tol}");
        if t.filter
            .as_ref()
            .is_some_and(|x| !name.contains(x.as_str()))
        {
            continue;
        }
        t.cases += 1;
        let start = Instant::now();
        let (plines, fit) = fit::fit_path(path, tol);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let worst = fit::measure(path, &plines);
        let crossing = plines.iter().any(|p| p.scan_for_self_intersect());
        let ok = worst <= tol * 1.05 && !crossing;
        println!(
            "{name:<44} {}  {} curves + {} lines -> {} arcs + {} lines, {:.2} arcs a curve, furthest {worst:.2e}{} {ms:.2} ms",
            if ok { "ok  " } else { "FAIL" },
            fit.curves,
            fit.lines,
            fit.arcs,
            fit.flats,
            fit.arcs as f64 / fit.curves.max(1) as f64,
            if crossing { ", crosses itself" } else { "" },
        );
        if !ok {
            t.failed.push(name);
        }
    }
}

struct Outline(BezPath);

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((x as f64, y as f64));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((x as f64, y as f64));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to((x1 as f64, y1 as f64), (x as f64, y as f64));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.curve_to(
            (x1 as f64, y1 as f64),
            (x2 as f64, y2 as f64),
            (x as f64, y as f64),
        );
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}

/// A glyph's outline, its em 10 mm.
fn glyph(face: &ttf_parser::Face, c: char) -> Option<BezPath> {
    let mut outline = Outline(BezPath::new());
    face.outline_glyph(face.glyph_index(c)?, &mut outline)?;
    let mut path = outline.0;
    path.apply_affine(Affine::scale(10.0 / face.units_per_em() as f64));
    Some(path)
}

fn beziers(t: &mut Tally) {
    println!("\n# Béziers to arcs (mm)");
    let raw = squiggle();
    let b = raw.bounding_box();
    // As the Set box has it: 17 mm x 0.634 wide, x 0.323 tall.
    let (sx, sy) = (17.0 * 0.634 / b.width(), 17.0 * 0.323 / b.height());
    let mm = scaled(&raw, sx, sy);
    fit_row(t, "squiggle, 10.8 mm", &mm);
    fit_row(t, "squiggle, 108 mm", &scaled(&raw, 10.0 * sx, 10.0 * sy));

    let fonts: Vec<String> = std::env::var("SPIKE_FONTS")
        .map(|s| s.split(':').map(String::from).collect())
        .unwrap_or_default();
    let mut glyphs: Vec<(String, BezPath)> = Vec::new();
    for file in &fonts {
        let Ok(data) = std::fs::read(file) else {
            println!("no font at {file}");
            continue;
        };
        let face = ttf_parser::Face::parse(&data, 0).expect("a font");
        let font = std::path::Path::new(file)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        for c in ['S', 'a', 'g', '8', '&', 'O'] {
            if let Some(path) = glyph(&face, c) {
                fit_row(t, &format!("{font} '{c}', 10 mm em"), &path);
                glyphs.push((format!("{font} '{c}'"), path));
            }
        }
    }
    if fonts.is_empty() {
        println!("no fonts: set SPIKE_FONTS to font files, colon-separated");
    }

    println!("\n# Fitted outlines, offset and cut");
    // In the units build123d imports the squiggle in, to compare.
    let k = reference::IMPORT_SIZE.0 / b.width();
    let ky = reference::IMPORT_SIZE.1 / b.height();
    println!("squiggle: build123d's import is {k:.6} x {ky:.6} the SVG's units");
    let imported = scaled(&raw, k, ky);
    let unit = (sx + sy) / 2.0 / k;
    for tol_mm in [0.01, 0.001, 0.0001] {
        let tol = tol_mm / unit;
        let (plines, _) = fit::fit_path(&imported, tol);
        let shape = region_of(&plines);
        let line = reference::LINE;
        let n = format!("squiggle to {tol_mm}");
        // The fit is to one side of the curve more than the other, so the
        // area is out by a part of the tolerance times the way around: here,
        // by under a tenth of it.
        let rel = tol_mm * 0.1;
        case_tol(
            t,
            &format!("{n}: area"),
            reference::IMPORT_AREA,
            rel,
            "i1 h0",
            || shape.clone(),
        );
        for (k, area) in reference::POLYGON_OFFSETS {
            case_tol(
                t,
                &format!("{n}: offset {k:+} line, to GEOS's"),
                area,
                rel,
                "i1 h0",
                || shape.offset(k * line),
            );
        }
        let outlined = reference::IMPORT_AREA - reference::POLYGON_OFFSETS[0].1;
        case_tol(
            t,
            &format!("{n}: shape - offset -line, to GEOS's"),
            outlined,
            rel,
            "i1 h1",
            || shape.difference(&shape.offset(-line)),
        );
        // OCCT's own, which approximates the offsets of the curves: these
        // differ, and it is OCCT that is out.
        for (name, k, area) in [
            ("offset -1 line", -1.0, reference::INNER_AREA),
            ("offset -0.5 line", -0.5, reference::OFFSET_HALF_IN),
            ("offset +0.5 line", 0.5, reference::OFFSET_HALF_OUT),
            ("offset +1 line", 1.0, reference::OFFSET_OUT),
        ] {
            case_tol(
                t,
                &format!("{n}: {name}, to OCCT's"),
                area,
                1e-3,
                "i1 h0",
                || shape.offset(k * line),
            );
        }
        case_tol(
            t,
            &format!("{n}: shape - offset -line, to OCCT's"),
            reference::OUTLINED_AREA,
            1e-3,
            "i1 h1",
            || shape.difference(&shape.offset(-line)),
        );
    }
    // And as we'd do it: scaled to size, exactly, then fitted, then
    // outlined 0.8 mm. build123d's is outlined before it's scaled, by 0.3%
    // more across than along, so the two differ by about that.
    let (plines, _) = fit::fit_path(&mm, 0.001);
    let shape = region_of(&plines);
    case_tol(
        t,
        "squiggle in mm: area",
        reference::SCALED_AREA,
        2e-5,
        "i1 h0",
        || shape.clone(),
    );
    case_tol(
        t,
        "squiggle in mm: shape - offset -0.8",
        reference::SCALED_OUTLINED_AREA,
        2e-3,
        "i1 h1",
        || shape.difference(&shape.offset(-0.8)),
    );

    // Offsets of fitted outlines, checked at points.
    let mut rng = Rng(0x2545F4914F6CDD1D);
    let mut subjects = vec![("squiggle".to_string(), mm.clone())];
    subjects.extend(glyphs);
    for (name, path) in &subjects {
        for tol in [0.01, 0.001, 0.0001] {
            let (plines, _) = fit::fit_path(path, tol);
            let shape = region_of(&plines);
            for d in [-0.8, -0.4, -0.1, -0.01, 0.01, 0.1, 0.4, 0.8] {
                let n = format!("{name} to {tol}, offset {d}");
                if t.filter.as_ref().is_some_and(|x| !n.contains(x.as_str())) {
                    continue;
                }
                t.cases += 1;
                let start = Instant::now();
                let out = catch_unwind(AssertUnwindSafe(|| shape.offset(d)));
                let ms = start.elapsed().as_secs_f64() * 1e3;
                let (bad, what) = match &out {
                    Ok(out) => (check_offset(&shape, out, d, &mut rng, 4000), describe(out)),
                    Err(_) => (Some("panicked".to_string()), String::new()),
                };
                println!(
                    "{n:<44} {}  {what} {ms:.2} ms{}",
                    if bad.is_none() { "ok  " } else { "FAIL" },
                    bad.as_ref()
                        .map(|b| format!("  <- {b}"))
                        .unwrap_or_default()
                );
                if let Ok(out) = &out {
                    write_svg(&n, out);
                }
                if bad.is_some() {
                    t.failed.push(n);
                }
            }
        }
    }
}

/// Scratch, for looking into a case, with panics left to print: here, the
/// boolean that fuzzing found wrong, at each of cavalier's epsilons.
fn repro() {
    let a = r(rect(10.535, 17.31, 28.665, 33.71)).union(&r(circle(12.89, 15.2, 6.47)));
    let c = r(rrect_at(19.7, 19.68, 12.24, 17.34, 4.24, 0.0, 0.01));
    for eps in [1e-4, 1e-5, 1e-6, 1e-7] {
        region::POS_EPS.set(eps);
        let (u, i, d) = (
            a.union(&c).area(),
            a.intersection(&c).area(),
            a.difference(&c).area(),
        );
        println!(
            "eps {eps:e}: or {u}, and {i}, less {d}; or + and - A - C = {:e}",
            u + i - a.area() - c.area()
        );
    }
}

fn main() {
    let mut t = Tally {
        filter: std::env::args().nth(1),
        cases: 0,
        failed: Vec::new(),
    };
    // cavalier's options, to see what they change.
    if let Ok(eps) = std::env::var("SPIKE_EPS") {
        region::POS_EPS.set(eps.parse().expect("SPIKE_EPS"));
    }
    if let Ok(area) = std::env::var("SPIKE_COLLAPSED") {
        region::COLLAPSED.set(area.parse().ok());
    }
    match std::env::var("SPIKE_OFFSET").as_deref() {
        Ok("shape") => region::OFFSETS.set(1),
        Ok("plain") => region::OFFSETS.set(0),
        _ => {}
    }
    match std::env::var("SPIKE_TIDY").as_deref() {
        Ok("0") => region::TIDY.set(0),
        Ok("cavalier") => region::TIDY.set(2),
        _ => {}
    }
    if std::env::var("SPIKE_UNPINCH").is_ok_and(|v| v == "0") {
        region::UNPINCH.set(false);
    }
    if std::env::args().nth(1).as_deref() == Some("repro") {
        repro();
        return;
    }
    // Panics are caught and reported a case at a time.
    std::panic::set_hook(Box::new(|info| {
        *PANIC.lock().unwrap() = info.to_string().replace('\n', " ");
    }));
    booleans(&mut t);
    grids(&mut t);
    offsets(&mut t);
    near(&mut t);
    println!("\n# Fuzzing");
    // SPIKE_FUZZ=25 for 25 times as many.
    let more: usize = std::env::var("SPIKE_FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    for (grid, turned) in [
        (1.0, false),
        (0.5, false),
        (0.01, false),
        (0.01, true),
        (0.0, true),
    ] {
        fuzz_booleans(&mut t, grid, turned, 2000 * more);
    }
    for (grid, turned) in [
        (1.0, false),
        (0.5, false),
        (0.01, false),
        (0.01, true),
        (0.0, true),
    ] {
        fuzz_offsets(&mut t, grid, turned, 1000 * more);
    }
    for (grid, turned) in [
        (1.0, false),
        (0.5, false),
        (0.01, false),
        (0.01, true),
        (0.0, true),
    ] {
        fuzz_offsets_both(&mut t, grid, turned, 1000 * more);
    }
    found(&mut t);
    beziers(&mut t);
    println!("\n{} cases, {} failed", t.cases, t.failed.len());
    for name in &t.failed {
        println!("  {name}");
    }
}
