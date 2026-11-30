//! Each of the kernel's operations, against volumes worked out by hand.

use std::collections::HashMap;
use std::f64::consts::PI;

use generator::{
    Edge, EdgeKind, Kernel, Outline, Placed, Placement, Plane, Profile, Region, Segment, SolidId,
};
use glam::{DVec2, DVec3, dvec2, dvec3};
use kernel_brepkit::Brepkit;

/// A plane that's none of the axes'.
fn tilted() -> Plane {
    Plane {
        origin: dvec3(3.0, -2.0, 5.0),
        x: dvec3(1.0, 1.0, 0.0).normalize(),
        y: dvec3(-1.0, 1.0, 1.0).normalize(),
    }
}

#[track_caller]
fn assert_near(actual: f64, expect: f64, within: f64) {
    let off = (actual - expect).abs() / expect.abs();
    assert!(off < within, "{actual} isn't {expect}: off by {off:.2e}");
}

fn volume(kernel: &Brepkit, solid: SolidId) -> f64 {
    kernel.measure(solid).unwrap().volume
}

fn line(to: DVec2) -> Segment {
    Segment::Line { to }
}

fn arc(to: DVec2, center: DVec2) -> Segment {
    Segment::Arc {
        to,
        center,
        clockwise: false,
    }
}

fn polygon(points: &[(f64, f64)]) -> Outline {
    let points: Vec<DVec2> = points.iter().map(|&(x, y)| dvec2(x, y)).collect();
    Outline {
        start: points[0],
        segments: points[1..]
            .iter()
            .chain(&points[..1])
            .map(|&p| line(p))
            .collect(),
    }
}

fn rectangle(center: (f64, f64), size: (f64, f64)) -> Outline {
    let ((x, y), (w, h)) = (center, (size.0 / 2.0, size.1 / 2.0));
    polygon(&[
        (x - w, y - h),
        (x + w, y - h),
        (x + w, y + h),
        (x - w, y + h),
    ])
}

/// As two half turns.
fn circle(center: DVec2, radius: f64) -> Outline {
    let (east, west) = (center + radius * DVec2::X, center - radius * DVec2::X);
    Outline {
        start: east,
        segments: vec![arc(west, center), arc(east, center)],
    }
}

fn rounded(w: f64, h: f64, r: f64) -> Outline {
    let (x, y) = (w / 2.0, h / 2.0);
    Outline {
        start: dvec2(x - r, -y),
        segments: vec![
            arc(dvec2(x, r - y), dvec2(x - r, r - y)),
            line(dvec2(x, y - r)),
            arc(dvec2(x - r, y), dvec2(x - r, y - r)),
            line(dvec2(r - x, y)),
            arc(dvec2(-x, y - r), dvec2(r - x, y - r)),
            line(dvec2(-x, r - y)),
            arc(dvec2(r - x, -y), dvec2(r - x, r - y)),
            line(dvec2(x - r, -y)),
        ],
    }
}

fn region(outline: Outline) -> Region {
    Region {
        outline,
        holes: Vec::new(),
    }
}

fn on(plane: Plane, regions: Vec<Region>) -> Placed {
    Profile { regions }.on(plane)
}

/// Corner to corner.
fn block(kernel: &mut Brepkit, lo: [f64; 3], hi: [f64; 3]) -> SolidId {
    let outline = polygon(&[
        (lo[0], lo[1]),
        (hi[0], lo[1]),
        (hi[0], hi[1]),
        (lo[0], hi[1]),
    ]);
    let plane = Plane {
        origin: dvec3(0.0, 0.0, lo[2]),
        ..Plane::XY
    };
    kernel
        .extrude(&on(plane, vec![region(outline)]), hi[2] - lo[2])
        .unwrap()
}

/// An outline's area, by the shoelace formula over many points of it.
fn area(outline: &Outline) -> f64 {
    const STEPS: usize = 20_000;
    let mut points = Vec::new();
    let mut from = outline.start;
    for segment in &outline.segments {
        let (at, to): (Box<dyn Fn(f64) -> DVec2>, DVec2) = match *segment {
            Segment::Line { to } => (Box::new(move |t| from.lerp(to, t)), to),
            Segment::Quadratic { control, to } => (
                Box::new(move |t| from.lerp(control, t).lerp(control.lerp(to, t), t)),
                to,
            ),
            Segment::Cubic {
                control: [a, b],
                to,
            } => (
                Box::new(move |t| {
                    let (p, q, r) = (from.lerp(a, t), a.lerp(b, t), b.lerp(to, t));
                    p.lerp(q, t).lerp(q.lerp(r, t), t)
                }),
                to,
            ),
            Segment::Arc { .. } => unreachable!("worked out by hand instead"),
        };
        points.extend((0..STEPS).map(|i| at(i as f64 / STEPS as f64)));
        from = to;
    }
    let next = points.iter().cycle().skip(1);
    points
        .iter()
        .zip(next)
        .map(|(a, b)| a.perp_dot(*b))
        .sum::<f64>()
        / 2.0
}

// Extruding

#[test]
fn extrudes_a_polygon() {
    let mut kernel = Brepkit::new();
    let ell = polygon(&[
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 3.0),
        (3.0, 3.0),
        (3.0, 7.0),
        (0.0, 7.0),
    ]);
    let solid = kernel
        .extrude(&on(tilted(), vec![region(ell)]), 5.0)
        .unwrap();
    assert_near(volume(&kernel, solid), (8.0 * 3.0 + 3.0 * 4.0) * 5.0, 1e-12);
    // From its plane, along its normal.
    let [lo, hi] = kernel.measure(solid).unwrap().bounds;
    let plane = tilted();
    let far = plane.at(dvec2(8.0, 0.0)) + 5.0 * plane.normal();
    assert!(lo.x <= far.x + 1e-9 && far.x <= hi.x + 1e-9);
    assert!((hi.x - far.x).abs() < 1e-9, "{hi} {far}");
}

#[test]
fn extrudes_the_other_way_for_a_depth_below_zero() {
    let mut kernel = Brepkit::new();
    let square = on(Plane::XY, vec![region(rectangle((0.0, 0.0), (2.0, 2.0)))]);
    let solid = kernel.extrude(&square, -3.0).unwrap();
    let measure = kernel.measure(solid).unwrap();
    assert_near(measure.volume, 12.0, 1e-12);
    assert!(measure.bounds[0].distance(dvec3(-1.0, -1.0, -3.0)) < 1e-9);
    assert!(measure.bounds[1].distance(dvec3(1.0, 1.0, 0.0)) < 1e-9);
    assert!(kernel.extrude(&square, 0.0).is_err());
}

#[test]
fn extrudes_a_circle_to_one_round_face() {
    let mut kernel = Brepkit::new();
    let profile = on(tilted(), vec![region(circle(dvec2(1.0, 2.0), 3.0))]);
    let solid = kernel.extrude(&profile, 4.0).unwrap();
    assert_near(volume(&kernel, solid), PI * 9.0 * 4.0, 1e-9);
    // Two rims and a seam: its two arcs were made one circle.
    let edges = kernel.edges(solid).unwrap();
    let rims: Vec<&Edge> = edges.iter().filter(|e| e.kind == EdgeKind::Arc).collect();
    assert_eq!((edges.len(), rims.len()), (3, 2));
    for rim in rims {
        assert_near(rim.length, 6.0 * PI, 1e-12);
        assert_eq!(rim.convex, Some(true));
    }
}

#[test]
fn extrudes_a_rounded_rectangle() {
    let mut kernel = Brepkit::new();
    let profile = on(tilted(), vec![region(rounded(50.0, 70.0, 6.0))]);
    let solid = kernel.extrude(&profile, 2.0).unwrap();
    let expect = (50.0 * 70.0 - (4.0 - PI) * 36.0) * 2.0;
    assert_near(volume(&kernel, solid), expect, 1e-9);
    let edges = kernel.edges(solid).unwrap();
    let arcs = edges.iter().filter(|e| e.kind == EdgeKind::Arc).count();
    assert_eq!((edges.len(), arcs), (24, 8));
}

#[test]
fn a_round_walls_area_is_across_times_along() {
    let mut kernel = Brepkit::new();
    let (w, h, r, deep) = (20.0, 12.0, 3.0, 5.0);
    let solid = kernel
        .extrude(&on(tilted(), vec![region(rounded(w, h, r))]), deep)
        .unwrap();
    let faces = kernel.faces(solid).unwrap();
    let all: f64 = faces.iter().map(|f| f.area).sum();
    let end = w * h - (4.0 - PI) * r * r;
    let round = 2.0 * (w + h) - (8.0 - 2.0 * PI) * r;
    assert_near(all, 2.0 * end + round * deep, 1e-9);
    // Each corner's wall, a quarter of a cylinder.
    let corners = faces
        .iter()
        .filter(|f| (f.area - PI / 2.0 * r * deep).abs() < 1e-9);
    assert_eq!(corners.count(), 4);
}

#[test]
fn skins_sections_smoothly_to_a_point_and_scales() {
    let mut kernel = Brepkit::new();
    // Rings of a ball of radius 5, each of 48 corners, and its top.
    let ring = |z: f64| {
        let r = (25.0 - z * z).sqrt();
        let corners: Vec<(f64, f64)> = (0..48)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / 48.0;
                (r * a.cos(), r * a.sin())
            })
            .collect();
        let level = Plane {
            origin: z * DVec3::Z,
            ..Plane::XY
        };
        on(level, vec![region(polygon(&corners))])
    };
    let sections: Vec<Placed> = (0..10).map(|k| ring(f64::from(k) * 0.5)).collect();
    let dome = kernel.skin(&sections, Some(dvec3(0.0, 0.0, 5.0))).unwrap();
    // Half a ball, about: its rings have corners, and its top is a point.
    assert_near(volume(&kernel, dome), 2.0 / 3.0 * PI * 125.0, 0.03);
    let half = kernel.scaled(dome, 0.5, dvec3(0.0, 0.0, 5.0)).unwrap();
    assert_near(volume(&kernel, half), volume(&kernel, dome) / 8.0, 1e-9);
    let bounds = kernel.measure(half).unwrap().bounds;
    // To within how loosely brepkit bounds a curved face.
    assert!(
        (bounds[0].z - 2.5).abs() < 1e-3 && (bounds[1].z - 5.0).abs() < 1e-3,
        "{bounds:?}"
    );
    assert!(kernel.scaled(dome, 0.0, DVec3::ZERO).is_err());
}

#[test]
fn facets_close_to_a_solid() {
    let mut kernel = Brepkit::new();
    // A pyramid on a square of 2, 3 high.
    let points = [
        dvec3(0.0, 0.0, 0.0),
        dvec3(2.0, 0.0, 0.0),
        dvec3(2.0, 2.0, 0.0),
        dvec3(0.0, 2.0, 0.0),
        dvec3(1.0, 1.0, 3.0),
    ];
    let triangles = [
        [0, 2, 1],
        [0, 3, 2],
        [0, 1, 4],
        [1, 2, 4],
        [2, 3, 4],
        [3, 0, 4],
    ];
    let pyramid = kernel.facets(&points, &triangles).unwrap();
    assert_near(volume(&kernel, pyramid), 4.0, 1e-9);
    // Cut like any other.
    let top = block(&mut kernel, [-1.0, -1.0, 1.5], [3.0, 3.0, 4.0]);
    let frustum = kernel.cut(pyramid, &[top]).unwrap();
    assert_near(volume(&kernel, frustum), 4.0 - 0.5, 1e-9);
    // Open, it's no solid.
    assert!(kernel.facets(&points, &triangles[..5]).is_err());
}

#[test]
fn revolves_a_profile_about_an_axis() {
    let mut kernel = Brepkit::new();
    // A rectangle up the z axis, from 1 to 2 out of it, 3 high.
    let upright = Plane {
        origin: DVec3::ZERO,
        x: DVec3::X,
        y: DVec3::Z,
    };
    let section = on(upright, vec![region(rectangle((1.5, 1.5), (1.0, 3.0)))]);
    let tube = kernel
        .revolve(&section, DVec3::ZERO, DVec3::Z, 360.0)
        .unwrap();
    assert_near(volume(&kernel, tube), PI * 3.0 * 3.0, 1e-9);
    let quarter = kernel
        .revolve(&section, DVec3::ZERO, DVec3::Z, 90.0)
        .unwrap();
    assert_near(volume(&kernel, quarter), PI * 3.0 * 3.0 / 4.0, 1e-9);
    // Counter-clockwise from the profile, seen from the axis's tip.
    let bounds = kernel.measure(quarter).unwrap().bounds;
    assert!(bounds[0].y > -1e-6 && bounds[1].y > 1.9, "{bounds:?}");
    let back = kernel
        .revolve(&section, DVec3::ZERO, DVec3::Z, -90.0)
        .unwrap();
    assert!(kernel.measure(back).unwrap().bounds[0].y < -1.9);
}

#[test]
fn extrudes_a_clockwise_arc_as_a_bite() {
    let mut kernel = Brepkit::new();
    // A square, its right side bitten by a half circle.
    let outline = Outline {
        start: dvec2(0.0, 0.0),
        segments: vec![
            line(dvec2(10.0, 0.0)),
            line(dvec2(10.0, 2.0)),
            Segment::Arc {
                to: dvec2(10.0, 8.0),
                center: dvec2(10.0, 5.0),
                clockwise: true,
            },
            line(dvec2(10.0, 10.0)),
            line(dvec2(0.0, 10.0)),
            line(dvec2(0.0, 0.0)),
        ],
    };
    let solid = kernel
        .extrude(&on(tilted(), vec![region(outline)]), 3.0)
        .unwrap();
    assert_near(volume(&kernel, solid), (100.0 - PI * 9.0 / 2.0) * 3.0, 1e-9);
}

#[test]
fn extrudes_a_region_with_holes() {
    let mut kernel = Brepkit::new();
    let holed = Region {
        outline: rectangle((0.0, 0.0), (40.0, 30.0)),
        holes: vec![
            circle(dvec2(-8.0, 0.0), 5.0),
            rectangle((10.0, 2.0), (6.0, 8.0)),
        ],
    };
    let solid = kernel.extrude(&on(tilted(), vec![holed]), 3.0).unwrap();
    let expect = (40.0 * 30.0 - PI * 25.0 - 48.0) * 3.0;
    assert_near(volume(&kernel, solid), expect, 1e-9);
    assert_closed(&kernel, solid);
}

#[test]
fn extrudes_regions_apart_as_one_solid() {
    let mut kernel = Brepkit::new();
    let regions = vec![
        region(rectangle((0.0, 0.0), (4.0, 4.0))),
        region(circle(dvec2(10.0, 0.0), 2.0)),
    ];
    let solid = kernel.extrude(&on(tilted(), regions), 3.0).unwrap();
    assert_near(volume(&kernel, solid), (16.0 + PI * 4.0) * 3.0, 1e-9);
    assert_closed(&kernel, solid);
}

#[test]
fn extrudes_beziers() {
    let mut kernel = Brepkit::new();
    let leaf = Outline {
        start: dvec2(0.0, 0.0),
        segments: vec![
            line(dvec2(10.0, 0.0)),
            Segment::Cubic {
                control: [dvec2(16.0, 4.0), dvec2(6.0, 9.0)],
                to: dvec2(10.0, 12.0),
            },
            Segment::Quadratic {
                control: dvec2(4.0, 16.0),
                to: dvec2(0.0, 12.0),
            },
            line(dvec2(0.0, 0.0)),
        ],
    };
    let expect = area(&leaf) * 2.5;
    assert!(expect > 300.0, "{expect}");
    let solid = kernel
        .extrude(&on(tilted(), vec![region(leaf)]), 2.5)
        .unwrap();
    assert_near(volume(&kernel, solid), expect, 1e-6);
    let edges = kernel.edges(solid).unwrap();
    let curved = edges.iter().filter(|e| e.kind == EdgeKind::Other).count();
    assert_eq!((edges.len(), curved), (12, 4));
    assert_closed(&kernel, solid);
}

/// Outlines are counter-clockwise, but one that isn't is no worse a solid.
#[test]
fn extrudes_outlines_wound_either_way() {
    let clockwise = |mut outline: Outline| {
        let mut points = vec![outline.start];
        points.extend(outline.segments.iter().map(|segment| match *segment {
            Segment::Line { to } => to,
            _ => unreachable!(),
        }));
        points.pop();
        points.reverse();
        outline.start = points[0];
        outline.segments = points[1..]
            .iter()
            .chain(&points[..1])
            .map(|&p| line(p))
            .collect();
        outline
    };
    let outline = rectangle((0.0, 0.0), (10.0, 10.0));
    let hole = rectangle((2.0, 2.0), (2.0, 2.0));
    let round = |clockwise| {
        let (center, east, west) = (dvec2(-2.0, -2.0), dvec2(-1.0, -2.0), dvec2(-3.0, -2.0));
        let arc = |to| Segment::Arc {
            to,
            center,
            clockwise,
        };
        Outline {
            start: east,
            segments: vec![arc(west), arc(east)],
        }
    };
    for outline in [outline.clone(), clockwise(outline)] {
        for holes in [
            vec![hole.clone(), round(false)],
            vec![clockwise(hole.clone()), round(true)],
        ] {
            let mut kernel = Brepkit::new();
            let holed = Region {
                outline: outline.clone(),
                holes,
            };
            let solid = kernel.extrude(&on(tilted(), vec![holed]), 2.0).unwrap();
            assert_near(volume(&kernel, solid), (100.0 - 4.0 - PI) * 2.0, 1e-9);
            assert_closed(&kernel, solid);
            // The square hole's corners, and nothing else, are valleys.
            let edges = kernel.edges(solid).unwrap();
            let valleys = edges.iter().filter(|e| e.convex == Some(false)).count();
            assert_eq!(valleys, 4);
        }
    }
}

#[test]
fn refuses_what_is_no_profile() {
    let mut kernel = Brepkit::new();
    let square = rectangle((0.0, 0.0), (2.0, 2.0));
    let skewed = Plane {
        y: dvec3(1.0, 1.0, 0.0),
        ..Plane::XY
    };
    assert!(
        kernel
            .extrude(&on(skewed, vec![region(square.clone())]), 1.0)
            .is_err()
    );
    let open = Outline {
        start: dvec2(0.0, 0.0),
        segments: vec![line(dvec2(1.0, 0.0)), line(dvec2(1.0, 1.0))],
    };
    assert!(
        kernel
            .extrude(&on(Plane::XY, vec![region(open)]), 1.0)
            .is_err()
    );
    let off = Outline {
        start: dvec2(1.0, 0.0),
        segments: vec![arc(dvec2(-2.0, 0.0), DVec2::ZERO), line(dvec2(1.0, 0.0))],
    };
    assert!(
        kernel
            .extrude(&on(Plane::XY, vec![region(off)]), 1.0)
            .is_err()
    );
    assert!(kernel.extrude(&on(Plane::XY, Vec::new()), 1.0).is_err());
}

// Lofting

#[test]
fn lofts_a_frustum() {
    let mut kernel = Brepkit::new();
    let section = |side: f64, z: f64| {
        let plane = Plane {
            origin: tilted().origin + z * tilted().normal(),
            ..tilted()
        };
        on(plane, vec![region(rectangle((0.0, 0.0), (side, side)))])
    };
    let solid = kernel
        .loft(&[section(6.0, 0.0), section(4.0, 3.0)])
        .unwrap();
    // A square frustum's: h (a² + ab + b²) / 3.
    assert_near(volume(&kernel, solid), 36.0 + 24.0 + 16.0, 1e-12);
    // And on, straight up: three sections.
    let sections = [section(6.0, 0.0), section(4.0, 3.0), section(4.0, 5.0)];
    let solid = kernel.loft(&sections).unwrap();
    assert_near(volume(&kernel, solid), 76.0 + 32.0, 1e-12);
    assert_closed(&kernel, solid);
}

#[test]
fn lofts_round_things() {
    let mut kernel = Brepkit::new();
    let at = |z: f64| Plane {
        origin: dvec3(0.0, 0.0, z),
        ..Plane::XY
    };
    // A cone's frustum: π h (a² + ab + b²) / 3.
    let disc = |r: f64, z: f64| on(at(z), vec![region(circle(dvec2(1.0, 2.0), r))]);
    let solid = kernel.loft(&[disc(3.0, 0.0), disc(2.0, 3.0)]).unwrap();
    assert_near(volume(&kernel, solid), PI * 19.0, 1e-9);
    assert_closed(&kernel, solid);
    // A square with round corners, to one whose sides are 1 further in, its
    // corners as round: a prismatoid, h (A0 + 4 Am + A1) / 6.
    let rounded = |half: f64, z: f64| {
        let (r, s) = (1.0, half - 1.0);
        let corner = |x: f64, y: f64, to: (f64, f64)| Segment::Arc {
            to: dvec2(to.0, to.1),
            center: dvec2(x, y),
            clockwise: false,
        };
        let line = |x: f64, y: f64| Segment::Line { to: dvec2(x, y) };
        let outline = Outline {
            start: dvec2(s, -half),
            segments: vec![
                corner(s, -s, (half, -s)),
                line(half, s),
                corner(s, s, (s, half)),
                line(-s, half),
                corner(-s, s, (-half, s)),
                line(-half, -s),
                corner(-s, -s, (-s, -half)),
                line(s, -half),
            ],
        };
        let _ = r;
        on(at(z), vec![region(outline)])
    };
    let area = |half: f64| 4.0 * half * half - (4.0 - PI);
    let solid = kernel
        .loft(&[rounded(5.0, 0.0), rounded(4.0, 1.0)])
        .unwrap();
    let expect = (area(5.0) + 4.0 * area(4.5) + area(4.0)) / 6.0;
    assert_near(volume(&kernel, solid), expect, 1e-6);
    assert_closed(&kernel, solid);
}

#[test]
fn lofts_only_like_polygons() {
    let mut kernel = Brepkit::new();
    let up = Plane {
        origin: dvec3(0.0, 0.0, 2.0),
        ..Plane::XY
    };
    let square = on(Plane::XY, vec![region(rectangle((0.0, 0.0), (2.0, 2.0)))]);
    let triangle = on(
        up,
        vec![region(polygon(&[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]))],
    );
    let round = on(up, vec![region(circle(DVec2::ZERO, 1.0))]);
    assert!(kernel.loft(&[square.clone(), triangle]).is_err());
    assert!(kernel.loft(&[square.clone(), round]).is_err());
    assert!(kernel.loft(&[square]).is_err());
}

// Booleans

#[test]
fn fuses_two() {
    let mut kernel = Brepkit::new();
    let a = block(&mut kernel, [0.0, 0.0, 0.0], [4.0, 4.0, 4.0]);
    let b = block(&mut kernel, [2.0, 1.0, 1.0], [6.0, 3.0, 3.0]);
    let fused = kernel.fuse(&[a, b]).unwrap();
    assert_near(volume(&kernel, fused), 64.0 + 16.0 - 8.0, 1e-12);
    // And they're as they were.
    assert_near(volume(&kernel, a), 64.0, 1e-12);
    assert_near(volume(&kernel, b), 16.0, 1e-12);
    assert_eq!(kernel.edges(a).unwrap().len(), 12);
}

#[test]
fn fuses_several() {
    let mut kernel = Brepkit::new();
    // A lattice: three bars each way, crossing, their tops and bottoms level.
    let mut bars = Vec::new();
    for k in 0..3 {
        let c = 5.0 + 10.0 * f64::from(k);
        bars.push(block(
            &mut kernel,
            [0.0, c - 1.0, 0.0],
            [30.0, c + 1.0, 3.0],
        ));
        bars.push(block(
            &mut kernel,
            [c - 1.0, 0.0, 0.0],
            [c + 1.0, 30.0, 3.0],
        ));
    }
    let fused = kernel.fuse(&bars).unwrap();
    assert_near(
        volume(&kernel, fused),
        6.0 * 30.0 * 2.0 * 3.0 - 9.0 * 4.0 * 3.0,
        1e-12,
    );
    assert_closed(&kernel, fused);
    // One alone is a copy.
    let copy = kernel.fuse(&bars[..1]).unwrap();
    assert_ne!(copy, bars[0]);
    assert_near(volume(&kernel, copy), 180.0, 1e-12);
    assert!(kernel.fuse(&[]).is_err());
}

#[test]
fn cuts_by_one() {
    let mut kernel = Brepkit::new();
    let a = block(&mut kernel, [0.0, 0.0, 0.0], [4.0, 4.0, 4.0]);
    let b = block(&mut kernel, [2.0, 1.0, 1.0], [6.0, 3.0, 3.0]);
    let cut = kernel.cut(a, &[b]).unwrap();
    assert_near(volume(&kernel, cut), 64.0 - 8.0, 1e-12);
    assert_near(volume(&kernel, a), 64.0, 1e-12);
    assert_near(volume(&kernel, b), 16.0, 1e-12);
    // A round hole through.
    let hole = on(Plane::XY, vec![region(circle(dvec2(2.0, 2.0), 1.0))]);
    let hole = kernel.extrude(&hole, 10.0).unwrap();
    let drilled = kernel.cut(a, &[hole]).unwrap();
    assert_near(volume(&kernel, drilled), 64.0 - PI * 4.0, 1e-9);
    assert_closed(&kernel, drilled);
    assert!(kernel.cut(a, &[]).is_err());
}

#[test]
fn cuts_by_several_at_once() {
    let mut kernel = Brepkit::new();
    let plate = block(&mut kernel, [0.0, 0.0, 0.0], [40.0, 40.0, 3.0]);
    let mut tools = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            let at = dvec2(5.0 + 10.0 * f64::from(i), 5.0 + 10.0 * f64::from(j));
            let plane = Plane {
                origin: dvec3(0.0, 0.0, -1.0),
                ..Plane::XY
            };
            // Round holes and square ones, turn about.
            let outline = if (i + j) % 2 == 0 {
                circle(at, 3.0)
            } else {
                rectangle((at.x, at.y), (4.0, 4.0))
            };
            tools.push(
                kernel
                    .extrude(&on(plane, vec![region(outline)]), 5.0)
                    .unwrap(),
            );
        }
    }
    let cut = kernel.cut(plate, &tools).unwrap();
    let expect = 40.0 * 40.0 * 3.0 - 8.0 * PI * 9.0 * 3.0 - 8.0 * 16.0 * 3.0;
    assert_near(volume(&kernel, cut), expect, 1e-9);
    assert_closed(&kernel, cut);
    assert_near(volume(&kernel, plate), 4800.0, 1e-12);
    assert_near(volume(&kernel, tools[1]), 80.0, 1e-12);
}

#[test]
fn cuts_by_tools_that_touch() {
    let mut kernel = Brepkit::new();
    let plate = block(&mut kernel, [0.0, 0.0, 0.0], [20.0, 10.0, 4.0]);
    // Two pockets, face to face, the second deeper; and a third that
    // overlaps the second.
    let tools = [
        block(&mut kernel, [2.0, 2.0, 2.0], [8.0, 8.0, 5.0]),
        block(&mut kernel, [8.0, 3.0, 1.0], [12.0, 7.0, 5.0]),
        block(&mut kernel, [11.0, 4.0, 3.0], [16.0, 6.0, 5.0]),
    ];
    let cut = kernel.cut(plate, &tools).unwrap();
    let expect = 800.0 - 6.0 * 6.0 * 2.0 - 4.0 * 4.0 * 3.0 - 4.0 * 2.0 * 1.0;
    assert_near(volume(&kernel, cut), expect, 1e-12);
    assert_closed(&kernel, cut);
}

#[test]
fn takes_what_two_share() {
    let mut kernel = Brepkit::new();
    let a = block(&mut kernel, [0.0, 0.0, 0.0], [4.0, 4.0, 4.0]);
    let b = block(&mut kernel, [2.0, 1.0, 1.0], [6.0, 3.0, 3.0]);
    let common = kernel.common(a, b).unwrap();
    assert_near(volume(&kernel, common), 8.0, 1e-12);
    assert_near(volume(&kernel, a), 64.0, 1e-12);
    assert_near(volume(&kernel, b), 16.0, 1e-12);
    // A block's corner, rounded by a cylinder.
    let round = on(Plane::XY, vec![region(circle(DVec2::ZERO, 3.0))]);
    let round = kernel.extrude(&round, 2.0).unwrap();
    let quarter = kernel.common(a, round).unwrap();
    assert_near(volume(&kernel, quarter), PI * 9.0 / 4.0 * 2.0, 1e-9);
}

#[test]
fn fails_where_nothing_is_left() {
    let mut kernel = Brepkit::new();
    let a = block(&mut kernel, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    let apart = block(&mut kernel, [5.0, 0.0, 0.0], [6.0, 1.0, 1.0]);
    let around = block(&mut kernel, [-1.0, -1.0, -1.0], [2.0, 2.0, 2.0]);
    assert!(kernel.common(a, apart).is_err());
    assert!(kernel.cut(a, &[around]).is_err());
}

// Edges, and easing them

fn by_ends(edges: &[Edge], pick: impl Fn(DVec3, DVec3) -> bool) -> Vec<generator::EdgeId> {
    let picked = edges.iter().filter(|e| pick(e.ends[0], e.ends[1]));
    picked.map(|e| e.id).collect()
}

/// A 60 by 40 by 20 block with a pocket 5 from its sides and 2 from its
/// foot, as spike/brepkit/fillets.py draws it for build123d's volumes.
fn tray(kernel: &mut Brepkit) -> SolidId {
    let block_ = block(kernel, [0.0, 0.0, 0.0], [60.0, 40.0, 20.0]);
    let pocket = block(kernel, [5.0, 5.0, 2.0], [55.0, 35.0, 22.0]);
    kernel.cut(block_, &[pocket]).unwrap()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn in_pocket(p: DVec3) -> bool {
    1.0 < p.x && p.x < 59.0 && 1.0 < p.y && p.y < 39.0
}

fn upright(a: DVec3, b: DVec3) -> bool {
    near(a.x, b.x) && near(a.y, b.y) && !near(a.z, b.z)
}

fn pocket_corners(a: DVec3, b: DVec3) -> bool {
    upright(a, b) && in_pocket(a)
}

fn outside_corners(a: DVec3, b: DVec3) -> bool {
    upright(a, b) && !in_pocket(a)
}

fn top_rim(a: DVec3, b: DVec3) -> bool {
    near(a.z, 20.0) && near(b.z, 20.0)
}

fn pocket_floor(a: DVec3, b: DVec3) -> bool {
    near(a.z, 2.0) && near(b.z, 2.0) && in_pocket(a) && in_pocket(b)
}

fn foot(a: DVec3, b: DVec3) -> bool {
    near(a.z, 0.0) && near(b.z, 0.0)
}

#[test]
fn tells_ridges_from_valleys() {
    let mut kernel = Brepkit::new();
    let tray = tray(&mut kernel);
    let edges = kernel.edges(tray).unwrap();
    assert_eq!(edges.len(), 24);
    for edge in &edges {
        let [a, b] = edge.ends;
        assert_eq!(edge.kind, EdgeKind::Line);
        assert_near(edge.length, a.distance(b), 1e-12);
        // Valleys: the pocket's corners, and round its floor.
        let valley = pocket_corners(a, b) || pocket_floor(a, b);
        assert_eq!(edge.convex, Some(!valley), "{a} {b}");
    }
    // A hole's rims are ridges, and its seam is neither.
    let block_ = block(&mut kernel, [0.0, 0.0, 0.0], [10.0, 10.0, 4.0]);
    let hole = on(Plane::XY, vec![region(circle(dvec2(5.0, 5.0), 2.0))]);
    let hole = kernel.extrude(&hole, 10.0).unwrap();
    let drilled = kernel.cut(block_, &[hole]).unwrap();
    let edges = kernel.edges(drilled).unwrap();
    let rims: Vec<&Edge> = edges.iter().filter(|e| e.kind == EdgeKind::Arc).collect();
    assert!(!rims.is_empty());
    assert_near(rims.iter().map(|e| e.length).sum(), 8.0 * PI, 1e-9);
    assert!(rims.iter().all(|e| e.convex == Some(true)));
    let seams = edges.iter().filter(|e| e.convex.is_none()).count();
    assert_eq!(seams, edges.len() - rims.len() - 12);
    // A blind one's floor is a valley.
    let blind = on(Plane::XY, vec![region(circle(dvec2(5.0, 5.0), 2.0))]);
    let blind = kernel.extrude(&blind, 2.0).unwrap();
    let blind = kernel
        .placed(blind, &Placement::moved(dvec3(0.0, 0.0, 3.0)))
        .unwrap();
    let sunk = kernel.cut(block_, &[blind]).unwrap();
    let edges = kernel.edges(sunk).unwrap();
    let rims = edges.iter().filter(|e| e.kind == EdgeKind::Arc);
    let bends: HashMap<bool, f64> = rims.fold(HashMap::new(), |mut bends, e| {
        *bends.entry(near(e.ends[0].z, 4.0)).or_default() += if e.convex.unwrap() {
            e.length
        } else {
            -e.length
        };
        bends
    });
    assert_near(bends[&true], 4.0 * PI, 1e-9);
    assert_near(bends[&false], -4.0 * PI, 1e-9);
}

#[test]
fn chamfers() {
    let mut kernel = Brepkit::new();
    let box_ = block(&mut kernel, [0.0, 0.0, 0.0], [30.0, 20.0, 10.0]);
    // One edge: a triangular prism off it.
    let edges = kernel.edges(box_).unwrap();
    let one = by_ends(&edges, |a, b| {
        near(a.z, 10.0) && near(b.z, 10.0) && near(a.y, 0.0) && near(b.y, 0.0)
    });
    assert_eq!(one.len(), 1);
    let eased = kernel.chamfer(box_, &one, 2.0).unwrap();
    assert_near(volume(&kernel, eased), 6000.0 - 2.0 * 30.0, 1e-12);
    assert_near(volume(&kernel, box_), 6000.0, 1e-12);
    assert_eq!(kernel.edges(box_).unwrap().len(), 12);
    // Every edge: a prism off each, which overlap at the corners.
    let all: Vec<_> = edges.iter().map(|e| e.id).collect();
    let eased = kernel.chamfer(box_, &all, 1.0).unwrap();
    // Off each edge of length l a prism 0.5 (l - 2), and off each corner
    // what's under x + y + z < 2 in its cube of side 1: 5/6.
    let expect = 6000.0 - 0.5 * 4.0 * (28.0 + 18.0 + 8.0) - 8.0 * 5.0 / 6.0;
    assert_near(volume(&kernel, eased), expect, 1e-12);
    assert_closed(&kernel, eased);
    // Another solid's edges aren't this one's.
    assert!(kernel.chamfer(eased, &one, 1.0).is_err());
    assert!(kernel.chamfer(box_, &[], 1.0).is_err());
}

#[test]
fn fillets_every_edge_of_a_box() {
    let mut kernel = Brepkit::new();
    let box_ = block(&mut kernel, [0.0, 0.0, 0.0], [30.0, 20.0, 10.0]);
    let all: Vec<_> = kernel.edges(box_).unwrap().iter().map(|e| e.id).collect();
    let round = kernel.fillet(box_, &all, 2.0).unwrap();
    let (x, y, z, r) = (26.0, 16.0, 6.0, 2.0);
    let expect = x * y * z
        + 2.0 * r * (x * y + y * z + z * x)
        + PI * r * r * (x + y + z)
        + 4.0 / 3.0 * PI * r * r * r;
    assert_near(volume(&kernel, round), expect, 1e-6);
    assert_near(volume(&kernel, box_), 6000.0, 1e-12);
    assert_closed(&kernel, round);
}

/// Chains of fillets and chamfers on the tray, against build123d's volumes.
#[test]
fn eases_a_tray_as_build123d_does() {
    // Whether to fillet, not chamfer; which edges; by how much; how many.
    type Step = (bool, fn(DVec3, DVec3) -> bool, f64, usize);
    type Chain = (&'static str, &'static [Step], f64);
    // But for one. With both rims rounded while the corners are sharp, the
    // outside's fillets meet in mitres, as build123d's do. So do the
    // pocket's in build123d, for 20922.743338760207, where brepkit rolls
    // the ball round each corner's edge instead. So by hand: a fillet takes
    // a sliver, 1 - π/4 in section and 5/6 - π/4 in moment about its wall,
    // from each side, less a mitre's worth at each outside corner, and with
    // a quarter turn of it at each of the pocket's.
    let (sliver, moment) = (1.0 - PI / 4.0, 5.0 / 6.0 - PI / 4.0);
    let outside = 200.0 * sliver - 8.0 * moment;
    let pocket = 160.0 * sliver + 4.0 * PI / 2.0 * moment;
    let rims = 21000.0 - outside - pocket;
    let chains: [Chain; 7] = [
        (
            "pocket corners",
            &[(true, pocket_corners, 3.0, 4)],
            21139.06199011845,
        ),
        (
            "outside corners",
            &[(true, outside_corners, 3.0, 4)],
            20845.486677646164,
        ),
        ("top rim", &[(true, top_rim, 1.0, 8)], rims),
        (
            "pocket floor",
            &[(true, pocket_floor, 2.0, 4)],
            21134.27732486672,
        ),
        (
            "all corners, then top rim",
            &[
                (true, pocket_corners, 3.0, 4),
                (true, outside_corners, 3.0, 4),
                (true, top_rim, 1.0, 16),
            ],
            20909.502596104805,
        ),
        (
            "pocket corners, then floor",
            &[(true, pocket_corners, 3.0, 4), (true, pocket_floor, 2.0, 8)],
            21269.57650206635,
        ),
        (
            "corners, foot chamfer, rim, floor",
            &[
                (true, pocket_corners, 3.0, 4),
                (true, outside_corners, 3.0, 4),
                (false, foot, 0.6, 8),
                (true, top_rim, 1.0, 16),
                (true, pocket_floor, 2.0, 8),
            ],
            21005.170382657896,
        ),
    ];
    let mut wrong = Vec::new();
    for (name, chain, expect) in chains {
        let mut kernel = Brepkit::new();
        let mut solid = tray(&mut kernel);
        let made = chain.iter().try_for_each(|&(fillet, pick, by, count)| {
            let picked = by_ends(&kernel.edges(solid).unwrap(), pick);
            if picked.len() != count {
                return Err(format!("{} edges picked, not {count}", picked.len()));
            }
            let eased = if fillet {
                kernel.fillet(solid, &picked, by)
            } else {
                kernel.chamfer(solid, &picked, by)
            };
            solid = eased.map_err(|e| e.to_string())?;
            Ok(())
        });
        match made {
            Ok(()) => {
                let volume = volume(&kernel, solid);
                let off = (volume - expect).abs() / expect;
                eprintln!("{name}: {volume} against {expect}, off by {off:.2e}");
                if off > 1e-6 {
                    wrong.push(format!("{name}: {volume} isn't {expect}"));
                }
                assert_closed(&kernel, solid);
            }
            Err(why) => wrong.push(format!("{name}: {why}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// Placing, measuring, and what's made of them

#[test]
fn places_a_copy() {
    let mut kernel = Brepkit::new();
    let a = block(&mut kernel, [0.0, 0.0, 0.0], [4.0, 2.0, 1.0]);
    // Turned a quarter about z, then moved.
    let by = Placement::moved(dvec3(10.0, 0.0, 5.0)) * Placement::turned(DVec3::Z, 90.0);
    let b = kernel.placed(a, &by).unwrap();
    let (was, is) = (kernel.measure(a).unwrap(), kernel.measure(b).unwrap());
    assert_near(is.volume, 8.0, 1e-12);
    assert!(
        is.bounds[0].distance(dvec3(8.0, 0.0, 5.0)) < 1e-9,
        "{:?}",
        is.bounds
    );
    assert!(
        is.bounds[1].distance(dvec3(10.0, 4.0, 6.0)) < 1e-9,
        "{:?}",
        is.bounds
    );
    assert!(was.bounds[0].distance(DVec3::ZERO) < 1e-12);
    assert!(was.bounds[1].distance(dvec3(4.0, 2.0, 1.0)) < 1e-12);
    // A round one, too: its faces go with it.
    let round = on(tilted(), vec![region(circle(DVec2::ZERO, 2.0))]);
    let round = kernel.extrude(&round, 3.0).unwrap();
    let moved = kernel
        .placed(round, &Placement::turned(dvec3(1.0, 2.0, 3.0), 40.0))
        .unwrap();
    assert_near(volume(&kernel, moved), PI * 12.0, 1e-9);
    let rims = kernel.edges(moved).unwrap();
    assert_eq!(rims.iter().filter(|e| e.kind == EdgeKind::Arc).count(), 2);
}

#[test]
fn measures_bounds_of_round_things() {
    let mut kernel = Brepkit::new();
    let round = on(Plane::XY, vec![region(circle(dvec2(1.0, 2.0), 3.0))]);
    let round = kernel.extrude(&round, 4.0).unwrap();
    let [lo, hi] = kernel.measure(round).unwrap().bounds;
    assert!(lo.distance(dvec3(-2.0, -1.0, 0.0)) < 1e-9, "{lo}");
    assert!(hi.distance(dvec3(4.0, 5.0, 4.0)) < 1e-9, "{hi}");
}

/// Every side of every triangle in one other, the other way; and its
/// volume, which shows it's not inside out, the solid's.
#[track_caller]
fn assert_closed(kernel: &Brepkit, solid: SolidId) {
    let mesh = kernel.mesh(solid, 0.001).unwrap();
    let mut sides: HashMap<(u32, u32), i32> = HashMap::new();
    for &[a, b, c] in &mesh.triangles {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            assert_ne!(from, to);
            *sides.entry((from, to)).or_default() += 1;
        }
    }
    for (&(from, to), &count) in &sides {
        assert_eq!(count, 1, "a side in {count} triangles the same way");
        assert_eq!(sides.get(&(to, from)), Some(&1), "a side with no other");
    }
    let enclosed: f64 = mesh
        .triangles
        .iter()
        .map(|t| t.map(|i| mesh.points[i as usize]))
        .map(|[a, b, c]| a.dot(b.cross(c)) / 6.0)
        .sum();
    assert_near(enclosed, volume(kernel, solid), 2e-3);
}

#[test]
fn meshes_closed() {
    let mut kernel = Brepkit::new();
    let box_ = block(&mut kernel, [0.0, 0.0, 0.0], [4.0, 4.0, 4.0]);
    assert_closed(&kernel, box_);
    let mesh = kernel.mesh(box_, 0.01).unwrap();
    assert_eq!((mesh.points.len(), mesh.triangles.len()), (8, 12));
    let round = on(tilted(), vec![region(rounded(20.0, 10.0, 3.0))]);
    let round = kernel.extrude(&round, 4.0).unwrap();
    assert_closed(&kernel, round);
    // Finer, for a tighter tolerance.
    let coarse = kernel.mesh(round, 0.1).unwrap().triangles.len();
    let fine = kernel.mesh(round, 0.001).unwrap().triangles.len();
    assert!(fine > coarse, "{fine} {coarse}");
    let tray = tray(&mut kernel);
    assert_closed(&kernel, tray);
}

#[test]
fn writes_step() {
    let mut kernel = Brepkit::new();
    let box_ = block(&mut kernel, [0.0, 0.0, 0.0], [4.0, 4.0, 4.0]);
    let round = on(tilted(), vec![region(rounded(20.0, 10.0, 3.0))]);
    let round = kernel.extrude(&round, 4.0).unwrap();
    let step = kernel.step(&[box_, round]).unwrap();
    let text = String::from_utf8(step).unwrap();
    assert!(text.starts_with("ISO-10303-21;"), "{}", &text[..40]);
    assert!(text.contains("MANIFOLD_SOLID_BREP"));
    assert!(text.contains("CYLINDRICAL_SURFACE"));
    assert!(kernel.step(&[]).is_err());
    // And brepkit reads its own back, as what they were.
    let mut read = brepkit_topology::Topology::new();
    let solids = brepkit_io::step::read_step(&text, &mut read).unwrap();
    assert_eq!(solids.len(), 2);
    let volumes: Vec<f64> = solids
        .iter()
        .map(|&s| brepkit_operations::measure::solid_volume(&read, s, 1e-4).unwrap())
        .collect();
    assert_near(volumes[0], 64.0, 1e-9);
    assert_near(volumes[1], (200.0 - (4.0 - PI) * 9.0) * 4.0, 1e-6);
}

#[test]
fn knows_its_own_solids_only() {
    let mut kernel = Brepkit::new();
    let none = SolidId(7);
    assert!(kernel.measure(none).is_err());
    assert!(kernel.edges(none).is_err());
    assert!(kernel.mesh(none, 0.1).is_err());
    assert!(kernel.step(&[none]).is_err());
    assert!(kernel.fuse(&[none]).is_err());
    assert!(kernel.placed(none, &Placement::IDENTITY).is_err());
}
