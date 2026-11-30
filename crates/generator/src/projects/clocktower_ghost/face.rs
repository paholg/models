//! A ghost's face: its eyes and its mouth, as outlines seen from in front
//! of it, x across, to the right, and y up, which is the ghost's z.

use std::f64::consts::PI;

use glam::{DVec2, dvec2};

use crate::{Failed, Outline, Profile, Region, Segment};

// Eyes

pub const EYE_X: f64 = 5.0;
/// From the top of the mouth up to the eyes' middles, so that they go up
/// over a taller mouth.
pub const EYE_OVER_MOUTH: f64 = 6.2;
const EYE_W: f64 = 3.6;
const EYE_H: f64 = 5.2;

// Mouth

const MOUTH_Z: f64 = 18.8;
const MOUTH_W: f64 = 25.0;
const MOUTH_H: f64 = 12.0;
/// Where the slot is in the plain mouth (see `Mouth`): the middle of its
/// thickness leaves the face this high, and the vote sticks out of it this
/// far above level.
const SLOT_Z: f64 = 22.0;
const SLOT_ANGLE: f64 = 30.0;

fn one(outline: Outline) -> Profile {
    Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    }
}

fn circle(at: DVec2, r: f64) -> Profile {
    Profile::circle(at, r)
}

fn ellipse(a: f64, b: f64) -> Profile {
    Profile::circle(DVec2::ZERO, 1.0).scaled(dvec2(a, b))
}

/// All of these as one.
fn all(shapes: impl IntoIterator<Item = Profile>) -> Result<Profile, Failed> {
    let mut one = Profile::default();
    for shape in shapes {
        one = one.union(&shape)?;
    }
    Ok(one)
}

/// How a curve through these points runs at the first of them, and how
/// fast, by how far along each is: as the cubic through the first four
/// does, or through as many as there are. It's how OCCT has a curve through
/// points begin, and end, which build123d's are.
fn begins(points: &[DVec2], along: &[f64]) -> DVec2 {
    let n = points.len().min(4);
    let (points, along) = (&points[..n], &along[..n]);
    let mut run = DVec2::ZERO;
    for i in 0..n {
        // How fast this point's share of the cubic changes there.
        let mut rate = 0.0;
        for k in (0..n).filter(|&k| k != i) {
            let rest: f64 = (0..n)
                .filter(|&j| j != i && j != k)
                .map(|j| (along[0] - along[j]) / (along[i] - along[j]))
                .product();
            rate += rest / (along[i] - along[k]);
        }
        run += rate * points[i];
    }
    run
}

/// A smooth curve through points, from the first to the last, as
/// build123d draws one: from point to point by how far apart they are, its
/// bend as smooth as it is, and beginning and ending as `begins` has it.
fn through(points: &[DVec2]) -> Vec<Segment> {
    let span: Vec<f64> = points.windows(2).map(|p| p[0].distance(p[1])).collect();
    let mut along = vec![0.0];
    for h in &span {
        along.push(along[along.len() - 1] + h);
    }
    let back: Vec<DVec2> = points.iter().rev().copied().collect();
    let back_along: Vec<f64> = along.iter().rev().copied().collect();
    curve(
        points,
        &span,
        begins(points, &along),
        begins(&back, &back_along),
    )
}

/// The curve through points whose runs at its ends are these.
fn curve(points: &[DVec2], span: &[f64], first: DVec2, last: DVec2) -> Vec<Segment> {
    let n = points.len();
    // Which way it runs at each point between: one sum for each, of its
    // own and its two neighbors'.
    let mut low = vec![0.0; n];
    let mut mid = vec![1.0; n];
    let mut high = vec![0.0; n];
    let mut wants = vec![DVec2::ZERO; n];
    (wants[0], wants[n - 1]) = (first, last);
    for i in 1..n - 1 {
        let (h0, h1) = (span[i - 1], span[i]);
        low[i] = h1;
        mid[i] = 2.0 * (h0 + h1);
        high[i] = h0;
        wants[i] =
            3.0 * (h1 / h0 * (points[i] - points[i - 1]) + h0 / h1 * (points[i + 1] - points[i]));
    }
    for i in 1..n {
        let by = low[i] / mid[i - 1];
        mid[i] -= by * high[i - 1];
        wants[i] = wants[i] - by * wants[i - 1];
    }
    let mut runs = vec![DVec2::ZERO; n];
    runs[n - 1] = wants[n - 1] / mid[n - 1];
    for i in (0..n - 1).rev() {
        runs[i] = (wants[i] - high[i] * runs[i + 1]) / mid[i];
    }
    (0..n - 1)
        .map(|i| Segment::Cubic {
            control: [
                points[i] + runs[i] * span[i] / 3.0,
                points[i + 1] - runs[i + 1] * span[i] / 3.0,
            ],
            to: points[i + 1],
        })
        .collect()
}

/// A smooth closed outline through points, counter-clockwise, as build123d
/// draws one: a curve through them and back to the first, which it leaves
/// as it comes back to it, and as `begins` has it.
pub fn smooth(points: &[DVec2]) -> Profile {
    let mut round = points.to_vec();
    round.push(points[0]);
    let span: Vec<f64> = round.windows(2).map(|p| p[0].distance(p[1])).collect();
    let mut along = vec![0.0];
    for h in &span {
        along.push(along[along.len() - 1] + h);
    }
    let run = begins(&round, &along);
    one(Outline {
        start: points[0],
        segments: curve(&round, &span, run, run),
    })
}

/// Round two circles: each one's arc, and a line either side, touching
/// both.
fn round_two(a: DVec2, ra: f64, b: DVec2, rb: f64) -> Profile {
    let along = (b - a).normalize();
    let lean = (ra - rb) / a.distance(b);
    let out = |side: f64| lean * along + side * (1.0 - lean * lean).sqrt() * along.perp();
    one(Outline {
        start: a + ra * out(1.0),
        segments: vec![
            Segment::Arc {
                to: a + ra * out(-1.0),
                center: a,
                clockwise: false,
            },
            Segment::Line {
                to: b + rb * out(-1.0),
            },
            Segment::Arc {
                to: b + rb * out(1.0),
                center: b,
                clockwise: false,
            },
            Segment::Line {
                to: a + ra * out(1.0),
            },
        ],
    })
}

/// What's above a line `cut` above an eye's middle, raised by `tilt`
/// degrees on the right.
fn brow(cut: f64, tilt: f64) -> Profile {
    Profile::polygon(&[
        dvec2(-10.0, cut),
        dvec2(10.0, cut),
        dvec2(10.0, cut + 10.0),
        dvec2(-10.0, cut + 10.0),
    ])
    .turned(tilt)
}

/// A stroke with round ends, `angle` from across.
fn bar(length: f64, angle: f64, w: f64) -> Profile {
    let half = (length - w) / 2.0;
    round_two(dvec2(-half, 0.0), w / 2.0, dvec2(half, 0.0), w / 2.0).turned(angle)
}

/// An eye shut in a smile, ^: a stroke along an arc, with round ends.
fn arch() -> Profile {
    let (r, w) = (2.2, 1.2);
    let at = |q: f64, degrees: f64| q * DVec2::from_angle(degrees.to_radians());
    let (from, to) = (25.0, 155.0);
    let arc = |to: DVec2, center: DVec2, clockwise: bool| Segment::Arc {
        to,
        center,
        clockwise,
    };
    one(Outline {
        start: at(r + w / 2.0, from),
        segments: vec![
            arc(at(r + w / 2.0, to), DVec2::ZERO, false),
            arc(at(r - w / 2.0, to), at(r, to), false),
            arc(at(r - w / 2.0, from), DVec2::ZERO, true),
            arc(at(r + w / 2.0, from), at(r, from), false),
        ],
    })
    .moved(dvec2(0.0, -1.2))
}

/// A heart about its middle: a square of side `a` on its corner, and a
/// circle on each of its upper sides.
fn heart(a: f64) -> Result<Profile, Failed> {
    let c = a / (2.0 * 2f64.sqrt());
    let half = a / 2.0;
    let square = Profile::polygon(&[
        dvec2(-half, -half),
        dvec2(half, -half),
        dvec2(half, half),
        dvec2(-half, half),
    ])
    .turned(45.0);
    let shape = all([
        square,
        circle(dvec2(-c, c), a / 2.0),
        circle(dvec2(c, c), a / 2.0),
    ])?;
    Ok(shape.moved(dvec2(0.0, (a / 2.0 - c) / 2.0)))
}

/// A slice `wide` degrees across, out to r, its middle `angle` from +x.
fn wedge(r: f64, angle: f64, wide: f64) -> Profile {
    let rim =
        [-wide / 2.0, 0.0, wide / 2.0].map(|t| r * DVec2::from_angle((angle + t).to_radians()));
    Profile::polygon(&[DVec2::ZERO, rim[0], rim[1], rim[2]])
}

/// A star, a point up: its points at r, the corners between at `inner`.
fn star(r: f64, inner: f64, points: usize) -> Profile {
    let corners: Vec<DVec2> = (0..2 * points)
        .map(|k| {
            let q = if k % 2 == 1 { inner } else { r };
            q * DVec2::from_angle(PI / 2.0 + k as f64 * PI / points as f64)
        })
        .collect();
    Profile::polygon(&corners)
}

/// A stroke w wide, winding out from the middle to r, counter-clockwise.
///
/// Each side is build123d's curve through its points, in flats, two to
/// each stretch between them, which keeps within a hundredth of a
/// millimeter of it: brepkit takes the curves themselves for crossing at
/// the middle, and each flat is a face to cut the skin with.
fn spiral(r: f64, turns: f64, w: f64) -> Profile {
    const FLATS: usize = 2;
    let n = (24.0 * turns).round() as usize;
    let side = |off: f64| -> Vec<DVec2> {
        let points: Vec<DVec2> = (0..=n)
            .map(|k| {
                let f = k as f64 / n as f64;
                (w / 2.0 + (r - w) * f + off) * DVec2::from_angle(2.0 * PI * turns * f)
            })
            .collect();
        let mut from = points[0];
        let mut flats = vec![from];
        for segment in through(&points) {
            let Segment::Cubic { control, to } = segment else {
                unreachable!("a curve through points is of cubics");
            };
            flats.extend((1..=FLATS).map(|k| {
                let t = k as f64 / FLATS as f64;
                let u = 1.0 - t;
                u * u * u * from
                    + 3.0 * u * u * t * control[0]
                    + 3.0 * u * t * t * control[1]
                    + t * t * t * to
            }));
            from = to;
        }
        flats
    };
    // Out along its outside, across its end, and back along its inside.
    let (mut corners, mut back) = (side(w / 2.0), side(-w / 2.0));
    back.reverse();
    corners.extend(back);
    Profile::polygon(&corners)
}

/// A drop h high, from its point at the top down.
fn tear(r: f64, h: f64) -> Profile {
    round_two(dvec2(0.0, r - h), r, dvec2(0.0, -r / 4.0), r / 4.0)
}

/// Three strokes fanned up and out from an eye's rim.
fn lashes(side: f64) -> Result<Profile, Failed> {
    all([35.0, 65.0, 95.0].map(|a| {
        bar(2.0, 0.0, 0.75)
            .moved(dvec2(2.6, 0.0))
            .turned(90.0 + side * (a - 90.0))
    }))
}

/// The eyes there are, in the order ghosts are named for them.
pub const EYES: [&str; 20] = [
    "wink", "smitten", "pie", "angry", "sad", "sleepy", "happy", "odd", "dead", "squint", "starry",
    "asleep", "deadpan", "weepy", "startled", "skeptic", "dizzy", "lashes", "glint", "stitched",
];

/// An eye, drawn about its middle, given which side it's on: 1 on the
/// right.
pub fn eye(eyes: &str, s: f64) -> Result<Profile, Failed> {
    Ok(match eyes {
        // One open and one shut in a smile.
        "wink" if s < 0.0 => ellipse(EYE_W / 2.0, EYE_H / 2.0),
        "wink" => arch(),
        // Hearts.
        "smitten" => heart(2.6)?,
        // A slice out of each, as in an old cartoon, both glancing the same
        // way.
        "pie" => ellipse(2.3, 3.0).difference(&wedge(8.0, 35.0, 50.0))?,
        // Brows down toward the nose.
        "angry" => ellipse(2.1, 2.8).difference(&brow(0.5, s * 28.0))?,
        // Brows down toward the cheeks.
        "sad" => ellipse(2.1, 2.8).difference(&brow(0.5, -s * 28.0))?,
        // Lids half down.
        "sleepy" => ellipse(2.2, 2.6).difference(&brow(0.3, 0.0))?,
        // Arches, ^ ^.
        "happy" => arch(),
        // One big and one small.
        "odd" if s < 0.0 => circle(DVec2::ZERO, 2.6),
        "odd" => circle(dvec2(0.0, 0.6), 1.5),
        // Crosses, X X.
        "dead" => bar(4.6, 45.0, 1.2).union(&bar(4.6, -45.0, 1.2))?,
        // Squeezed shut, > <, each pointing in.
        "squint" => {
            all([-1.0, 1.0].map(|t| bar(3.4, t * s * 35.0, 1.2).moved(dvec2(-s * 0.8, t * 1.1))))?
        }
        // Stars.
        "starry" => star(2.9, 1.3, 5),
        // Shut, and curved down: U U.
        "asleep" => arch().turned(180.0),
        // Flat lines, - -.
        "deadpan" => bar(4.6, 0.0, 1.3),
        // A tear under each, toward the cheek.
        "weepy" => {
            circle(dvec2(0.0, 0.9), 1.9).union(&tear(0.75, 2.3).moved(dvec2(s * 1.2, -1.3)))?
        }
        // Wide open: a ring of black, and a pupil.
        "startled" => circle(DVec2::ZERO, 2.7)
            .difference(&circle(DVec2::ZERO, 1.9))?
            .union(&circle(DVec2::ZERO, 0.8))?,
        // Dots under brows, one flat and low and one cocked high.
        "skeptic" => {
            let brow = if s < 0.0 {
                bar(4.0, 0.0, 1.0).moved(dvec2(0.0, 1.4))
            } else {
                bar(4.0, 20.0, 1.0).moved(dvec2(0.0, 2.4))
            };
            circle(dvec2(0.0, -1.2), 1.4).union(&brow)?
        }
        // Spirals.
        "dizzy" => spiral(2.8, 1.5, 0.85),
        // Lashes, fanned up and out.
        "lashes" => circle(DVec2::ZERO, 2.0)
            .union(&lashes(s)?)?
            .moved(dvec2(0.0, -0.5)),
        // Big and shiny, a white glint in each.
        "glint" => ellipse(2.4, 3.2).difference(&circle(dvec2(0.8, 1.3), 0.8))?,
        // Sewn shut.
        "stitched" => all([bar(5.0, 0.0, 0.9)]
            .into_iter()
            .chain([-1.5, 0.0, 1.5].map(|x| bar(2.6, 90.0, 0.8).moved(dvec2(x, 0.0)))))?,
        other => {
            return Err(Failed {
                doing: "eyes",
                why: format!("there are no {other} eyes"),
            });
        }
    })
}

/// A mouth's outline, and where the slot is in it: its middle leaves the
/// face `slot_x` to the right of the face's middle and `slot_z` high, going
/// in at `slot_angle` below level, and turned `slot_roll` degrees counter-
/// clockwise as seen from in front. The slot is the same size wherever it
/// is, and so are the magnets beside it. The outline takes in the slot's
/// opening on the face, with a rim to spare.
#[derive(Debug, Clone, PartialEq)]
pub struct Mouth {
    pub outline: Profile,
    pub slot_x: f64,
    pub slot_z: f64,
    pub slot_angle: f64,
    pub slot_roll: f64,
}

/// Points on the right, counter-clockwise from the bottom middle to the
/// top middle, and their mirror on the left, back down.
fn mirrored(right: &[(f64, f64)]) -> Vec<DVec2> {
    let left = right
        .iter()
        .rev()
        .filter(|p| p.0 != 0.0)
        .map(|p| dvec2(-p.0, p.1));
    right.iter().map(|&p| DVec2::from(p)).chain(left).collect()
}

/// The mouths there are.
pub const MOUTHS: [&str; 5] = ["oval", "grin", "frown", "smirk", "wavy"];

pub fn mouth(name: &str) -> Result<Mouth, Failed> {
    let plain = |outline: Profile, slot_z: f64| Mouth {
        outline,
        slot_x: 0.0,
        slot_z,
        slot_angle: SLOT_ANGLE,
        slot_roll: 0.0,
    };
    Ok(match name {
        "oval" => plain(
            ellipse(MOUTH_W / 2.0, MOUTH_H / 2.0).moved(dvec2(0.0, MOUTH_Z)),
            21.3,
        ),
        // A wide smile, its corners curling up, the slot low in it.
        "grin" => plain(
            smooth(&mirrored(&[
                (0.0, 12.0),
                (6.0, 12.5),
                (10.9, 13.8),
                (12.7, 17.2),
                (13.31, 22.0),
                (13.53, 25.2),
                (12.76, 24.6),
                (10.5, 23.6),
                (5.0, 23.1),
                (0.0, 23.0),
            ])),
            19.5,
        ),
        // An arch, its corners hanging down, the slot high in it.
        "frown" => plain(
            smooth(&mirrored(&[
                (0.0, 16.8),
                (6.0, 16.6),
                (11.0, 15.9),
                (12.21, 14.4),
                (12.76, 11.6),
                (13.42, 11.2),
                (13.64, 14.6),
                (13.09, 20.4),
                (11.33, 24.6),
                (6.0, 26.3),
                (0.0, 26.6),
            ])),
            SLOT_Z,
        ),
        // Up at the right, the slot turned with it and over to the right.
        "smirk" => {
            let points = [
                (-14.0, 18.2),
                (-10.0, 14.8),
                (-2.0, 14.0),
                (8.0, 14.4),
                (14.4, 16.6),
                (15.6, 20.4),
                (13.4, 24.2),
                (4.0, 25.2),
                (-8.0, 23.6),
                (-13.4, 21.6),
            ]
            .map(DVec2::from);
            let about = dvec2(0.0, 20.0);
            Mouth {
                outline: smooth(&points).moved(-about).turned(12.0).moved(about),
                slot_x: 1.0,
                slot_z: 21.2,
                slot_angle: SLOT_ANGLE,
                slot_roll: 12.0,
            }
        }
        // Wobbling, two waves across.
        "wavy" => {
            let wave = |x: i32, y: f64| {
                dvec2(
                    0.9 * f64::from(x),
                    y - 1.4 * (24.0 * f64::from(x)).to_radians().sin(),
                )
            };
            let mut points: Vec<DVec2> = (-14..15).step_by(2).map(|x| wave(x, 14.9)).collect();
            points.push(dvec2(13.6, 20.4));
            points.extend((-14..15).rev().step_by(2).map(|x| wave(x, 26.1)));
            points.push(dvec2(-13.6, 20.4));
            plain(smooth(&points), 21.4)
        }
        other => {
            return Err(Failed {
                doing: "mouth",
                why: format!("there's no {other} mouth"),
            });
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// build123d's areas, of an eye on the left and one on the right.
    #[test]
    #[rustfmt::skip]
    fn eyes_are_build123ds() {
        let expect = [
            ("wink", [14.7027, 7.1209]), ("smitten", [12.0693, 12.0693]), ("pie", [18.9482, 18.9482]),
            ("angry", [11.4324, 11.4324]), ("sad", [11.4324, 11.4324]), ("sleepy", [10.302, 10.302]),
            ("happy", [7.1209, 7.1209]), ("odd", [21.2372, 7.0686]), ("dead", [8.9819, 8.9819]),
            ("squint", [7.4081, 7.4081]), ("starry", [11.0798, 11.0798]), ("asleep", [7.1209, 7.1209]),
            ("deadpan", [5.6173, 5.6173]), ("weepy", [13.6678, 13.6678]), ("startled", [13.5717, 13.5717]),
            ("skeptic", [9.9429, 9.9429]), ("dizzy", [11.2158, 11.2158]), ("lashes", [16.0118, 16.0118]),
            ("glint", [22.1168, 22.1168]), ("stitched", [7.9941, 7.9941]),
        ];
        assert_eq!(expect.map(|e| e.0), EYES);
        for (name, areas) in expect {
            for (s, area) in [-1.0, 1.0].into_iter().zip(areas) {
                let got = eye(name, s).unwrap().area().unwrap();
                // The spiral is in flats.
                let near = if name == "dizzy" { 0.04 } else { 2e-3 };
                assert!((got - area).abs() < near, "{name} {s}: {got} isn't {area}");
            }
        }
    }

    /// How high each reaches is build123d's, to a millionth: its curves
    /// are these. Not its areas, but for the oval's: of a face inside one
    /// long curve, it measures 275.167 for the grin, where the curve itself,
    /// in twenty thousand steps, goes round 272.879. So each is held to
    /// what its own curve goes round.
    #[test]
    fn mouths_are_build123ds() {
        let expect = [
            ("oval", 235.6194, 24.8),
            ("grin", 272.879, 25.223559),
            ("frown", 258.648, 26.6),
            ("smirk", 281.831, 27.495246),
            ("wavy", 303.593, 27.497934),
        ];
        assert_eq!(expect.map(|e| e.0), MOUTHS);
        for (name, area, top) in expect {
            let outline = mouth(name).unwrap().outline;
            let got = outline.area().unwrap();
            assert!((got - area).abs() < 5e-3, "{name}: {got} isn't {area}");
            let high = outline.bounds()[1].y;
            assert!((high - top).abs() < 1e-6, "{name}: {high} isn't {top}");
        }
    }
}
