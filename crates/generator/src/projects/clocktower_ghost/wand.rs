//! What a ghost goes on: the pencil's socket, to try on one, and a
//! traveler's compass rose. And the vote in its mouth.

use std::f64::consts::PI;

use glam::{DVec2, DVec3, dvec2, dvec3};

use crate::designs::tray::{carve, slab};
use crate::{Draw, Failed, FontStyle, Piece, Placement, Plane, Profile, Solid, text};

// Wand

/// The pencil, across its flats and across its corners, which are rounded
/// off: as measured.
pub const PENCIL_FLATS: f64 = 7.0;
pub const PENCIL_CORNERS: f64 = 7.5;
const WAND_L: f64 = 180.0;
/// The pencil goes in by its plain end, its dipped end out.
pub const SOCKET_DEPTH: f64 = 11.0;
/// Around the pencil's corners.
const SOCKET_C: f64 = 0.15;
/// Each spring is a wall across the socket, the socket's whole depth, held
/// at its ends, with room behind to bend into.
const SPRING_T: f64 = 0.8;
const SPRING_SPAN: f64 = 8.0;
const SPRING_GAP: f64 = 0.6;
/// How far the pencil pushes each spring back.
pub const PRESS: f64 = 0.15;
const FIT_PRESS: [f64; 4] = [0.0, 0.1, 0.2, 0.3];

// Traveler's rose

/// From tip to tip, wider than a ghost's hem, to show round it, and thick
/// enough for its edge to show its colors from the side, and for the
/// springs to grip.
pub const ROSE_D: f64 = 55.0;
const ROSE_T: f64 = 6.0;
const ROSE_CHAMFER: f64 = 0.6;
/// The blue over the red core: on its faces, and round its edge.
const ROSE_SKIN: f64 = 1.0;
const ROSE_WALL: f64 = 1.2;
/// How far out the points between its four reach, and the corners between
/// points, which leave a wall round the socket's springs (about 6.2 out).
/// Its corners are rounded by this much.
const ROSE_BETWEEN: f64 = 20.0;
const ROSE_VALLEY: f64 = 10.5;
const ROSE_ROUND: f64 = 0.8;

// Vote

/// About 1 mm of wall round the insert's hollow, on its sides and at its
/// corners.
pub const VOTE_W: f64 = 28.0;
pub const VOTE_H: f64 = 15.2;
const VOTE_CORNER: f64 = 1.0;
/// Over the insert, and under it with the gap over it as well, so that the
/// steel is in the vote's middle, which can go in the mouth either way up:
/// thin, to keep the steel near the ghost's magnets, but six of the vote's
/// layers, and more than the inlay.
const VOTE_SKIN: f64 = 0.6;
const VOTE_CHAMFER: f64 = 0.4;
/// What's sealed in the vote: a steel plate, as measured.
const INSERT: [f64; 3] = [25.5, 12.7, 1.0];
/// Around the insert's edges, and over it. The gap over it is more than
/// two of the vote's layers: the pause can come a layer early, and the
/// hollow's faces can each slice a layer either way, but the insert is
/// still at least two layers under the walls' top when it goes in. At 0.15
/// it sat a layer under them, and the floor's top and the steel made that
/// up.
const INSERT_C: f64 = 0.2;
const INSERT_GAP: f64 = 0.25;
const LABEL: &str = "VOTE";
const FONT: &str = "Liberation Sans";
/// The capitals' height. They're about 0.72 of the font's em.
const TEXT_SIZE: f64 = 5.5;
/// Less than the skin over the insert.
const INLAY: f64 = 0.2;

/// What's left hollow in the vote, how high it starts, and the vote's
/// thickness round it, the insert on the hollow's floor in the vote's
/// middle.
const HOLLOW: [f64; 3] = [
    INSERT[0] + 2.0 * INSERT_C,
    INSERT[1] + 2.0 * INSERT_C,
    INSERT[2] + INSERT_GAP,
];
const HOLLOW_Z: f64 = VOTE_SKIN + INSERT_GAP;
pub const VOTE_T: f64 = HOLLOW_Z + HOLLOW[2] + VOTE_SKIN;
/// The vote's insert goes in once the print is past its hollow.
pub const VOTE_PAUSE: f64 = HOLLOW_Z + HOLLOW[2];

const _: () = assert!(INLAY < HOLLOW_Z, "the vote's inlay reaches its insert");

fn failed(doing: &'static str) -> impl Fn(String) -> Failed {
    move |why| Failed { doing, why }
}

/// Each part of a shape on its own.
fn parts(shape: &Profile) -> impl Iterator<Item = Profile> + '_ {
    shape.regions.iter().map(|region| Profile {
        regions: vec![region.clone()],
    })
}

// The socket

/// The socket's outline: a triangle of springs around the pencil, its
/// corners rounded off, and the room behind each spring. Without the
/// springs, the rooms reach the triangle, as above them.
pub fn socket_parts(press: f64, springs: bool) -> Result<Profile, Failed> {
    let g = PENCIL_FLATS / 2.0 - press;
    let rc = (g * g + SPRING_SPAN * SPRING_SPAN / 4.0).sqrt();
    if rc < PENCIL_CORNERS / 2.0 + SOCKET_C {
        return Err(Failed {
            doing: "socket",
            why: "the springs are too short to clear the pencil's corners".into(),
        });
    }
    // Its sides square to 90, 210 and 330 degrees, g from the middle.
    let corners: Vec<DVec2> = [-90.0f64, 30.0, 150.0]
        .iter()
        .map(|a| 2.0 * g * DVec2::from_angle(a.to_radians()))
        .collect();
    let mut all = Profile::circle(DVec2::ZERO, rc).intersection(&Profile::polygon(&corners))?;
    let behind = g + if springs { SPRING_T } else { 0.0 };
    let half = SPRING_SPAN / 2.0;
    let room = Profile::polygon(&[
        dvec2(behind, -half),
        dvec2(g + SPRING_T + SPRING_GAP, -half),
        dvec2(g + SPRING_T + SPRING_GAP, half),
        dvec2(behind, half),
    ]);
    for i in 0..3 {
        all = all.union(&room.turned(90.0 + 120.0 * f64::from(i)))?;
    }
    Ok(all)
}

/// What cuts the socket through something from z0 to z1.
pub fn socket_through(draw: &Draw, press: f64, z0: f64, z1: f64) -> Result<Vec<Solid>, Failed> {
    parts(&socket_parts(press, true)?)
        .map(|part| draw.up(&part, z0, z1 - z0))
        .collect()
}

/// What cuts the pencil's socket, open at z = 0, under a roof that closes
/// in at 45°, to print without support.
pub fn socket(draw: &Draw, press: f64) -> Result<Vec<Solid>, Failed> {
    let mut cuts = socket_through(draw, press, -1.0, SOCKET_DEPTH)?;
    // The outline above the springs isn't quite convex, which sides
    // leaning in can't keep to: so its hull's lean in, within it. The hull
    // is of the rooms' outside corners.
    let outline = socket_parts(press, false)?;
    let g = PENCIL_FLATS / 2.0 - press;
    let corner = dvec2(g + SPRING_T + SPRING_GAP, SPRING_SPAN / 2.0);
    let hull: Vec<DVec2> = (0..3)
        .flat_map(|i| {
            let turn = DVec2::from_angle((90.0 + 120.0 * f64::from(i)).to_radians());
            [dvec2(corner.x, -corner.y), corner].map(|p| turn.rotate(p))
        })
        .collect();
    // How far in its sides close on its middle.
    let sides = |k: usize| (hull[k], hull[(k + 1) % hull.len()]);
    let inradius = (0..hull.len())
        .map(|k| {
            let (p, q) = sides(k);
            p.perp_dot(q).abs() / p.distance(q)
        })
        .fold(f64::MAX, f64::min);
    let rise = inradius - 0.01;
    let mut leans = Vec::new();
    for k in 0..hull.len() {
        let (p, q) = sides(k);
        let along = (q - p).normalize();
        let inward = along.perp();
        // What's outside a side's lean: as far in as it's high.
        let outside = Profile::polygon(&[
            dvec2(-2.0, SOCKET_DEPTH),
            dvec2(0.0, SOCKET_DEPTH),
            dvec2(rise + 1.0, SOCKET_DEPTH + rise + 1.0),
            dvec2(-2.0, SOCKET_DEPTH + rise + 1.0),
        ]);
        let plane = Plane {
            origin: (p - 20.0 * along).extend(0.0),
            x: inward.extend(0.0),
            y: DVec3::Z,
        };
        leans.push(draw.extrude(&outline_on(&outside, plane), 40.0 + p.distance(q))?);
    }
    cuts.push(carve(draw.up(&outline, SOCKET_DEPTH, rise)?, &leans)?);
    Ok(cuts)
}

fn outline_on(shape: &Profile, plane: Plane) -> crate::Placed {
    shape.clone().on(plane)
}

/// The pencil, its corners rounded off, in the socket.
pub fn pencil(draw: &Draw) -> Result<Solid, Failed> {
    // Its flats `PENCIL_FLATS` apart, three of them the springs'.
    let r = PENCIL_FLATS / 2.0 / (PI / 6.0).cos();
    let corners: Vec<DVec2> = (0..6)
        .map(|k| r * DVec2::from_angle(f64::from(k) * PI / 3.0))
        .collect();
    let section = Profile::polygon(&corners)
        .intersection(&Profile::circle(DVec2::ZERO, PENCIL_CORNERS / 2.0))?;
    draw.up(&section, SOCKET_DEPTH - WAND_L, WAND_L)
}

/// The socket alone, in a collar, at each of `FIT_PRESS`, with dots to
/// tell them by.
pub fn fit(draw: &Draw) -> Result<Vec<Piece>, Failed> {
    let od = 2.0 * (PENCIL_FLATS / 2.0 + SPRING_T + SPRING_GAP) + 6.0;
    let at = |r: f64, z: f64| {
        Profile::circle(DVec2::ZERO, r).on(Plane {
            origin: z * DVec3::Z,
            ..Plane::XY
        })
    };
    let (r, c) = (od / 2.0, 0.5);
    let mut pieces = Vec::new();
    for (i, press) in FIT_PRESS.into_iter().enumerate() {
        // Its edges chamfered.
        let collar = draw.loft(&[
            at(r - c, 0.0),
            at(r, c),
            at(r, SOCKET_DEPTH - c),
            at(r - c, SOCKET_DEPTH),
        ])?;
        let mut cuts = socket_through(draw, press, -1.0, SOCKET_DEPTH + 1.0)?;
        for j in 0..=i {
            let dot = Profile::circle(dvec2(r - 1.5, 0.0), 0.6).turned(j as f64 * 25.0 - 90.0);
            cuts.push(draw.up(&dot, SOCKET_DEPTH - 0.4, 1.0)?);
        }
        let beside = Placement::moved(i as f64 * (od + 3.0) * DVec3::X);
        pieces.push(
            Piece::builder()
                .solid(carve(collar, &cuts)?)
                .name(format!("press {press}"))
                .color("white")
                .at(beside)
                .place(beside)
                .build(),
        );
    }
    Ok(pieces)
}

// The traveler's rose

/// How far out a point's corner is, before it's rounded, for the rounded
/// tip to reach `ROSE_D` / 2: the rounding takes off more the sharper it
/// is.
fn rose_tip() -> f64 {
    let mut reach = ROSE_D / 2.0;
    for _ in 0..20 {
        let across = ROSE_VALLEY * (PI / 8.0).sin();
        let along = reach - ROSE_VALLEY * (PI / 8.0).cos();
        let sharp = across / across.hypot(along);
        reach = ROSE_D / 2.0 + ROSE_ROUND * (1.0 / sharp - 1.0);
    }
    reach
}

/// A compass rose: four points on the axes, each of one color, and four
/// shorter between, where the colors meet, so that each is half red and
/// half blue. Its corners are rounded.
fn rose() -> Result<Profile, Failed> {
    let reach = [rose_tip(), ROSE_VALLEY, ROSE_BETWEEN, ROSE_VALLEY];
    let corners: Vec<DVec2> = (0..16)
        .map(|k| reach[k % 4] * DVec2::from_angle(k as f64 * PI / 8.0))
        .collect();
    let r = ROSE_ROUND;
    // Those that stick in, and those that stick out.
    Profile::polygon(&corners)
        .offset(r)?
        .offset(-r)?
        .offset(-r)?
        .offset(r)
}

/// The traveler's rose as it prints, flat. It sits under the ghost's hem.
/// Its red is one piece, the quarters joined by a core inside the blue
/// ones, which are shells over it: so that no quarter is held only by its
/// seams.
pub fn traveler(draw: &Draw) -> Result<Vec<Piece>, Failed> {
    let outline = rose()?;
    // With the socket's outline right through it, to slide along the
    // pencil: first, so that the quarters aren't cut to an edge down the
    // middle.
    let through = socket_through(draw, PRESS, -1.0, ROSE_T + 1.0)?;
    let body = slab(draw, &outline, ROSE_T, ROSE_CHAMFER, ROSE_CHAMFER)?;
    let body = carve(body, &through)?;
    // Each quarter about an axis, its sides down the middles of the points
    // between.
    let quarter = |turn: f64| {
        let square = Profile::polygon(&[
            DVec2::ZERO,
            dvec2(ROSE_D, 0.0),
            dvec2(ROSE_D, ROSE_D),
            dvec2(0.0, ROSE_D),
        ]);
        draw.up(&square.turned(turn - 45.0), -1.0, ROSE_T + 2.0)
    };
    let quarters = [quarter(0.0)?, quarter(180.0)?];
    let core = draw.up(
        &outline.offset(-ROSE_WALL)?,
        ROSE_SKIN,
        ROSE_T - 2.0 * ROSE_SKIN,
    )?;
    let core = carve(core, &through)?;
    let red = draw.fuse(&[
        body.common(&quarters[0])?,
        core.clone(),
        body.common(&quarters[1])?,
    ])?;
    let blue = body.cut(&core)?.cut_all(&quarters)?;
    let under = Placement::moved(-ROSE_T * DVec3::Z);
    let piece = |solid: Solid, name: &str, color: &str| {
        Piece::builder()
            .solid(solid)
            .name(name)
            .color(color)
            .parent("traveler")
            .at(under)
    };
    Ok(vec![
        piece(red, "red", "firebrick").build(),
        piece(blue, "blue", "royalblue").several(true).build(),
    ])
}

// The vote

/// Its label, about its middle.
fn vote_face() -> Result<Profile, Failed> {
    let label = text(LABEL, TEXT_SIZE / 0.72, FONT, FontStyle::Bold).map_err(failed("text"))?;
    let [low, high] = label.bounds();
    Ok(label.moved(-(low + high) / 2.0))
}

/// On both sides, in the middle. The face's is flipped, to read from
/// below.
fn vote_faces() -> Result<[(Profile, f64); 2], Failed> {
    let face = vote_face()?;
    Ok([(face.flipped().turned(180.0), 0.0), (face, VOTE_T - INLAY)])
}

/// The vote as it prints, face down: its body and its text.
pub fn vote(draw: &Draw) -> Result<Vec<Piece>, Failed> {
    let outline = Profile::rounded_rectangle(DVec2::ZERO, dvec2(VOTE_W, VOTE_H), VOTE_CORNER);
    let body = slab(draw, &outline, VOTE_T, VOTE_CHAMFER, VOTE_CHAMFER)?;
    let half = dvec3(HOLLOW[0], HOLLOW[1], 0.0) / 2.0;
    let mut cuts = vec![draw.block(
        HOLLOW_Z * DVec3::Z - half,
        (HOLLOW_Z + HOLLOW[2]) * DVec3::Z + half,
    )?];
    let mut inlays = Vec::new();
    for (face, z) in vote_faces()? {
        // Each letter on out of the vote.
        let out = if z == 0.0 { z - 1.0 } else { z };
        for letter in parts(&face) {
            cuts.push(draw.up(&letter, out, INLAY + 1.0)?);
        }
        inlays.push(draw.up(&face, z, INLAY)?);
    }
    let piece = |solid: Solid, name: &str, color: &str| {
        Piece::builder()
            .solid(solid)
            .name(name)
            .color(color)
            .parent("vote")
    };
    Ok(vec![
        piece(carve(body, &cuts)?, "body", "firebrick").build(),
        piece(draw.fuse(&inlays)?, "text", "white")
            .several(true)
            .build(),
    ])
}
