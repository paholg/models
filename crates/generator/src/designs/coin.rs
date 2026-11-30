//! An octagonal coin, for the Magic Octagon, with an arrow inlaid in each
//! face, pointing at a vertex.
//!
//! It comes in three shapes: the octagon; a round coin; and a round one with
//! a reeded edge, like a quarter's, which has a bump where each of the
//! octagon's vertices would be.
//!
//! Two halves, split through the coin's thickness and printed face down, so
//! both faces come off the bed. On its glue side each half has a tapered
//! tongue around one side, just inside the edge, and a crush-ribbed groove
//! around the other, so the halves only go together one way: with the arrows
//! as far apart as `angles` says. The seam is flush, and only a land around
//! the rim touches: inside it the second half's glue side is a layer lower,
//! a gap for gel glue, so the rim closes first and what's squeezed is pushed
//! inward.
//!
//! In a half's own frame the face is at z = 0 and the glue side is up; the
//! second half goes on the first turned over the x axis.
//!
//! This is python/designs/coin.py's coin.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3, dvec2};

use crate::{
    Design, Draw, Failed, Finding, Object, OrcaSettings, Outline, Piece, Placement, Plane, Profile,
    Region, Segment, Skip, Solid, SurfacePattern, View,
};

// Coin

/// Across the vertices, or the knurls.
pub const D: f64 = 40.0;
pub const HALF_T: f64 = 2.5;
/// Rounds the vertices.
const CORNER_R: f64 = 1.0;
const FACE_CHAMFER: f64 = 0.6;

// Knurling

/// Reeds around the edge, as on a quarter: flat-topped, with a groove
/// between each two. A multiple of the bumps, for one at each.
const KNURLS: u32 = 96;
/// The grooves, at the edge and at their floors.
const GROOVE_W: f64 = 0.65;
const GROOVE_FLOOR: f64 = 0.2;
const GROOVE_D: f64 = 0.4;
/// The bumps at the vertices: reeds that are wider, and stand this far out
/// of the edge.
const BUMP_W: f64 = 2.0;
const BUMP_TOP: f64 = 1.2;
pub const BUMP_H: f64 = 0.5;
const BUMP_R: f64 = 0.2;

// Arrow

pub const INLAY: f64 = 0.6;
const ARROW_TAIL: f64 = -12.0;
const ARROW_TIP: f64 = 15.0;
const SHAFT_W: f64 = 4.0;
const HEAD_W: f64 = 12.0;
const HEAD_L: f64 = 9.0;
const ARROW_R: f64 = 0.5;

// Joint

/// A tongue around the y > 0 side of the glue face, and a groove around the
/// other for the other half's: this far inside the outline, and this wide at
/// the seam.
const RING_IN: f64 = 1.6;
const RING_W: f64 = 1.6;
const TONGUE_H: f64 = 1.0;
/// The flanks lean, and the ends too, to draw the halves together as they
/// close: in degrees.
const RING_LEAN: f64 = 20.0;
/// Each stops this short of the x axis.
const RING_END: f64 = 1.0;
/// The groove is this much wider a side, and this much deeper for glue.
const RING_C: f64 = 0.1;
const GROOVE_EXTRA: f64 = 0.3;
/// Crush ribs across the groove's flanks, at the middles of the octagon's
/// sides. A lean of 20 degrees holds the halves 0.14 apart until these
/// crush.
const RIB_AS: [f64; 4] = [22.5, 67.5, 112.5, 157.5];
const RIB_W: f64 = 0.6;
const RIB_PRESS: f64 = 0.05;
/// Only this much around the rim touches. Inside it the second half's glue
/// side is a layer lower, so the rim closes first and glue is pushed inward,
/// not out: a gap for gel glue to fill.
const LAND: f64 = 1.0;
const RELIEF: f64 = 0.2;

/// Each half's color, and its arrow's, which is the other half's.
pub const HALF_COLORS: [&str; 2] = ["gold", "#5c6470"];
/// Each half's group in a CAD program, with its arrow: named for its color,
/// or, on a coin of one color, its side.
pub const HALVES: [&str; 2] = ["gold", "black"];
const SIDES: [&str; 2] = ["front", "back"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Octagon,
    Round,
    Knurled,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Octagon, Shape::Round, Shape::Knurled];

    pub fn name(self) -> &'static str {
        match self {
            Shape::Octagon => "octagon",
            Shape::Round => "round",
            Shape::Knurled => "knurled",
        }
    }
}

/// What's inlaid in a face. A line is the arrow's shaft, as far past the
/// center as its tail is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Arrow,
    Line,
    Nothing,
}

impl Mark {
    fn name(self) -> &'static str {
        match self {
            Mark::Arrow => "arrow",
            Mark::Line => "line",
            Mark::Nothing => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct Coin {
    #[builder(default = Shape::Octagon)]
    pub shape: Shape,
    /// Where each face's arrow points, in its half's own frame: degrees.
    #[builder(default = [0.0, 90.0])]
    pub angles: [f64; 2],
    #[builder(default = [Mark::Arrow; 2])]
    pub marks: [Mark; 2],
    /// Each half's color, of `HALF_COLORS`: what's inlaid in it is the
    /// other.
    #[builder(default = HALF_COLORS)]
    pub colors: [&'static str; 2],
    /// The knurled coin's bumps, evenly around it, one at 0: or none. The
    /// knurls are a multiple of them.
    #[builder(default = 8)]
    pub bumps: u32,
    #[builder(default = HALF_T)]
    pub half_t: f64,
    /// A chamfer either side of the seam, for halves that turn on each
    /// other: glued, they meet flush.
    #[builder(default)]
    pub seam_chamfer: f64,
}

/// Its convex corners rounded to r, the others left sharp.
fn opened(shape: &Profile, r: f64) -> Result<Profile, Failed> {
    shape.offset(-r)?.offset(r)
}

/// A face, drawn up from z0.
pub fn up(draw: &Draw, shape: &Profile, z0: f64, height: f64) -> Result<Solid, Failed> {
    let plane = Plane {
        origin: z0 * DVec3::Z,
        ..Plane::XY
    };
    draw.extrude(&shape.clone().on(plane), height)
}

/// On the face, which prints on the bed: rings around the octagon, or chords
/// around the round ones.
pub fn half_settings(shape: Shape) -> OrcaSettings {
    let pattern = match shape {
        Shape::Octagon => SurfacePattern::OctagramSpiral,
        _ => SurfacePattern::HilbertCurve,
    };
    OrcaSettings::builder()
        .bottom_surface_pattern(pattern)
        .build()
}

/// Lines along the arrow. Angles follow the model, so that turning it in the
/// slicer turns the lines too.
pub fn arrow_settings(angle: f64) -> OrcaSettings {
    OrcaSettings::builder()
        .bottom_surface_pattern(SurfacePattern::Monotonic)
        .bottom_layer_direction(angle)
        .align_infill_direction_to_model(true)
        .build()
}

/// Turned over the x axis, its face at z.
pub fn flipped(z: f64) -> Placement {
    Placement::moved(z * DVec3::Z) * Placement::turned(DVec3::X, 180.0)
}

/// The octagon, its sides `inset` in and its vertices rounded: from the
/// first vertex's arc, at +x, round.
fn octagon(inset: f64) -> Profile {
    let half = 22.5_f64;
    let apothem = D / 2.0 * half.to_radians().cos() - CORNER_R - inset;
    let center = |k: u32| {
        let toward = DVec2::from_angle((45.0 * f64::from(k)).to_radians());
        apothem / half.to_radians().cos() * toward
    };
    let rim = |k: u32, side: f64| {
        let toward = (45.0 * f64::from(k) + side * half).to_radians();
        center(k) + CORNER_R * DVec2::from_angle(toward)
    };
    let start = rim(0, -1.0);
    let mut segments = Vec::new();
    for k in 0..8 {
        segments.push(Segment::Arc {
            to: rim(k, 1.0),
            center: center(k),
            clockwise: false,
        });
        let to = if k == 7 { start } else { rim(k + 1, -1.0) };
        segments.push(Segment::Line { to });
    }
    Profile {
        regions: vec![Region {
            outline: Outline { start, segments },
            holes: Vec::new(),
        }],
    }
}

impl Coin {
    pub fn outline(&self, inset: f64) -> Profile {
        match self.shape {
            Shape::Octagon => octagon(inset),
            _ => Profile::circle(DVec2::ZERO, D / 2.0 - inset),
        }
    }

    /// A convex outline, chamfered at the face and the seam: `outline(inset)`
    /// draws it inset smaller.
    fn chamfered(&self, draw: &Draw, outline: impl Fn(f64) -> Profile) -> Result<Solid, Failed> {
        let (t, seam) = (self.half_t, self.seam_chamfer);
        let at = |inset: f64, z: f64| {
            outline(inset).on(Plane {
                origin: z * DVec3::Z,
                ..Plane::XY
            })
        };
        let mut sections = vec![
            at(FACE_CHAMFER, 0.0),
            at(0.0, FACE_CHAMFER),
            at(0.0, t - seam),
        ];
        if seam > 0.0 {
            sections.push(at(seam, t));
        }
        draw.loft(&sections)
    }

    /// A vertex's bump at +x, before it's moved out to the edge. Its back is
    /// in the coin, and not as far in as the land is wide: there its edge
    /// would touch the cut that makes the gap for glue.
    fn bump_2d(&self) -> Result<Profile, Failed> {
        let back = -LAND / 2.0;
        let bump = [
            (back, BUMP_W / 2.0),
            (0.0, BUMP_W / 2.0),
            (BUMP_H, BUMP_TOP / 2.0),
            (BUMP_H, -BUMP_TOP / 2.0),
            (0.0, -BUMP_W / 2.0),
            (back, -BUMP_W / 2.0),
        ]
        .map(DVec2::from);
        opened(&Profile::polygon_wound(&bump).0, BUMP_R)
    }

    pub fn blank(&self, draw: &Draw) -> Result<Solid, Failed> {
        let body = self.chamfered(draw, |inset| self.outline(inset))?;
        if self.shape != Shape::Knurled {
            return Ok(body);
        }
        // A groove between each two reeds. The faces' chamfers are deeper
        // than it, so it runs out before the face and leaves a rim.
        let groove = [
            (1.0, GROOVE_W / 2.0 + 1.0),
            (0.0, GROOVE_W / 2.0),
            (-GROOVE_D, GROOVE_FLOOR / 2.0),
            (-GROOVE_D, -GROOVE_FLOOR / 2.0),
            (0.0, -GROOVE_W / 2.0),
            (1.0, -GROOVE_W / 2.0 - 1.0),
        ]
        .map(|(x, y)| dvec2(D / 2.0 + x, y));
        let groove = Profile::polygon_wound(&groove).0;
        // Each cut alone: together they're one ring, toothed inside, which
        // a kernel may not manage to cut the chamfers with. And none either
        // side of a bump, which fills both: its side is 0.02 from theirs,
        // too near for a kernel to tell apart.
        let each = KNURLS.checked_div(self.bumps);
        let grooves = (0..KNURLS)
            .filter(|i| each.is_none_or(|each| i % each != 0 && (i + 1) % each != 0))
            .map(|i| {
                let turn = (f64::from(i) + 0.5) * 360.0 / f64::from(KNURLS);
                up(draw, &groove.turned(turn), -1.0, self.half_t + 2.0)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if self.bumps == 0 {
            return body.cut_all(&grooves);
        }
        // Chamfered by leaning in, as the edge under it does. On before the
        // grooves are cut, which are clear of them.
        // Each drawn where it goes: turned there once it's drawn, brepkit
        // can't join the one at 120 degrees.
        let bump_2d = self.bump_2d()?;
        let mut all = vec![body];
        for i in 0..self.bumps {
            let turn = f64::from(i) * 360.0 / f64::from(self.bumps);
            let at = |inset: f64| bump_2d.moved(dvec2(D / 2.0 - inset, 0.0)).turned(turn);
            all.push(self.chamfered(draw, at)?);
        }
        draw.fuse(&all)?.cut_all(&grooves)
    }

    /// Half i's arrow, or its line, as it is in its face.
    pub fn arrow_2d(&self, i: usize) -> Result<Profile, Failed> {
        let line = self.marks[i] == Mark::Line;
        let shaft_tip = if line {
            -ARROW_TAIL
        } else {
            ARROW_TIP - HEAD_L + 1.0
        };
        let shaft = Profile::polygon(&[
            dvec2(ARROW_TAIL, -SHAFT_W / 2.0),
            dvec2(shaft_tip, -SHAFT_W / 2.0),
            dvec2(shaft_tip, SHAFT_W / 2.0),
            dvec2(ARROW_TAIL, SHAFT_W / 2.0),
        ]);
        if line {
            return Ok(opened(&shaft, ARROW_R)?.turned(self.angles[i]));
        }
        let head = Profile::polygon(&[
            dvec2(ARROW_TIP, 0.0),
            dvec2(ARROW_TIP - HEAD_L, HEAD_W / 2.0),
            dvec2(ARROW_TIP - HEAD_L, -HEAD_W / 2.0),
        ]);
        Ok(opened(&shaft.union(&head)?, ARROW_R)?.turned(self.angles[i]))
    }

    /// Half i's, inlaid in its face.
    pub fn arrow(&self, draw: &Draw, i: usize) -> Result<Solid, Failed> {
        up(draw, &self.arrow_2d(i)?, 0.0, INLAY)
    }

    /// The half plane y past the x axis, on the tongue's side (1) or the
    /// groove's (-1).
    fn side_2d(&self, side: f64, y: f64) -> Profile {
        let middle = side * (y + D / 2.0);
        Profile::polygon(&[
            dvec2(-D, middle - D / 2.0),
            dvec2(D, middle - D / 2.0),
            dvec2(D, middle + D / 2.0),
            dvec2(-D, middle + D / 2.0),
        ])
    }

    /// The tongue's foot (1), or the groove's mouth across the x axis from
    /// it (-1): grown this much all round.
    fn ring_2d(&self, side: f64, grow: f64) -> Result<Profile, Failed> {
        self.outline(RING_IN - grow)
            .difference(&self.outline(RING_IN + RING_W + grow))?
            .intersection(&self.side_2d(side, RING_END - grow))
    }

    /// Half i, in its own frame, without what's inlaid in it.
    pub fn half(&self, draw: &Draw, i: usize) -> Result<Solid, Failed> {
        let t = self.half_t;
        let seam = Plane {
            origin: t * DVec3::Z,
            ..Plane::XY
        };
        let tongue = draw.taper(&self.ring_2d(1.0, 0.0)?.on(seam), TONGUE_H, RING_LEAN)?;
        let groove = |grow: f64| {
            let mouth = self.ring_2d(-1.0, grow)?.on(seam);
            draw.taper(&mouth, -(TONGUE_H + GROOVE_EXTRA), RING_LEAN)
        };
        // The groove is narrower than the tongue at its ribs.
        let rib = Profile::polygon(&[
            dvec2(D / 2.0 - 8.0, -RIB_W / 2.0),
            dvec2(D / 2.0, -RIB_W / 2.0),
            dvec2(D / 2.0, RIB_W / 2.0),
            dvec2(D / 2.0 - 8.0, RIB_W / 2.0),
        ]);
        let ribs = Profile {
            regions: RIB_AS.iter().flat_map(|a| rib.turned(-a).regions).collect(),
        };
        let mut cuts = Vec::new();
        if i == 1 {
            // Up from the gap's floor, and on out of the half.
            cuts.push(up(draw, &self.outline(LAND), t - RELIEF, RELIEF + 1.0)?);
        }
        cuts.push(groove(-RIB_PRESS)?);
        cuts.push(groove(RING_C)?.cut(&up(draw, &ribs, 0.0, t + 1.0)?)?);
        if self.marks[i] != Mark::Nothing {
            // The arrow, cut through the face from under it.
            cuts.push(up(draw, &self.arrow_2d(i)?, -1.0, 1.0 + INLAY)?);
        }
        draw.fuse(&[self.blank(draw)?.cut_all(&cuts)?, tongue])
    }

    /// Whether an audit's finding is inside the glued coin: the tongue's and
    /// the groove's edges, which the lean leads in, and their ribs.
    pub fn in_joint(&self) -> Skip {
        let (shape, t) = (self.shape, self.half_t);
        Skip::new(
            "Inside the glued coin: the tongue's and the groove's edges, which the lean leads \
             in, and their ribs.",
            move |found: &Finding, _| {
                let reach = TONGUE_H + GROOVE_EXTRA + 1e-3;
                let at = found.at.truncate();
                let inset = if shape == Shape::Octagon {
                    let flat =
                        |k: u32| DVec2::from_angle((22.5 + 45.0 * f64::from(k)).to_radians());
                    let out = (0..8).map(|k| at.dot(flat(k))).fold(f64::MIN, f64::max);
                    D / 2.0 * 22.5_f64.to_radians().cos() - out
                } else {
                    D / 2.0 - at.length()
                };
                inset > LAND - 1e-3 && t - reach < found.low && found.high < t + reach
            },
        )
    }

    /// Both halves and what's inlaid in them: printed face down, side by
    /// side, and glued, the second half turned over onto the first.
    pub fn pieces(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let pitch = D + 2.0 * BUMP_H + 5.0;
        let at = [Placement::IDENTITY, flipped(2.0 * self.half_t)];
        let groups = if self.colors[0] == self.colors[1] {
            SIDES
        } else {
            HALVES
        };
        let mut pieces = Vec::new();
        for i in 0..2 {
            let (color, mark) = (self.colors[i], self.marks[i]);
            let place = Placement::moved(i as f64 * pitch * DVec3::X);
            pieces.push(
                Piece::builder()
                    .solid(self.half(draw, i)?)
                    .name(format!("half {i}"))
                    .color(color)
                    .parent(groups[i])
                    .at(at[i])
                    .place(place)
                    .settings(half_settings(self.shape))
                    .build(),
            );
            if mark != Mark::Nothing {
                let inlaid = HALF_COLORS[usize::from(color == HALF_COLORS[0])];
                pieces.push(
                    Piece::builder()
                        .solid(self.arrow(draw, i)?)
                        .name(format!("{} {i}", mark.name()))
                        .color(inlaid)
                        .parent(groups[i])
                        .at(at[i])
                        .place(place)
                        .settings(arrow_settings(self.angles[i]))
                        .build(),
                );
            }
        }
        Ok(pieces)
    }
}

/// Coins side by side, each its pieces where they sit, named for it, in a
/// group of each.
pub fn row(names: &[String], coins: &BTreeMap<String, Vec<Piece>>) -> Vec<Piece> {
    let pitch = D + 2.0 * BUMP_H + 5.0;
    let mut all = Vec::new();
    for (k, name) in names.iter().enumerate() {
        for piece in &coins[name] {
            all.push(Piece {
                name: format!("{name} {}", piece.name),
                parent: format!("{name}/{name} {}", piece.parent),
                at: Placement::moved(k as f64 * pitch * DVec3::X) * piece.at,
                ..piece.clone()
            });
        }
    }
    all
}

/// Glued coins as a design: each an object, of both halves and what's inlaid
/// in them; the plate one of each; and the view all of them put together.
pub fn design(coins: Vec<(&str, Coin)>, object: &str, view: &str) -> Design {
    let names: Vec<String> = coins.iter().map(|(name, _)| name.to_string()).collect();
    let objects = coins
        .into_iter()
        .map(|(name, coin)| {
            let skip = coin.in_joint();
            Object {
                name: name.into(),
                description: object.into(),
                draw: Box::new(move |draw| coin.pieces(draw)),
                count: 1,
                // The gap inside the rim is `RELIEF`, which has to be a whole
                // layer to print.
                settings: OrcaSettings::builder().layer_height(RELIEF).build(),
                tuning: Vec::new(),
                skip_audit: vec![skip],
            }
        })
        .collect();
    let shown = names.clone();
    Design {
        objects,
        views: vec![View {
            name: "assembly".into(),
            description: view.into(),
            uses: names.clone(),
            arrange: Box::new(move |_, objects| Ok(row(&shown, objects))),
        }],
        plates: vec![names],
        ..Design::default()
    }
}
