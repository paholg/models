//! A tray for espresso tools: a block with a pocket for each, two rows of
//! three.
//!
//! x runs left to right, y from the front row to the back, z up, with the
//! tray's front left corner at the origin and its bottom on z = 0. Each
//! pocket is centered in its cell: a column is as wide as the wider of its
//! two pockets, a row as deep as its deepest.
//!
//! To be made of wood in time, so it's a plain block: flat-floored pockets a
//! router cuts with a straight bit, and rounded-over rims.
//!
//! It's wider than the bed, so it's printed as two halves, split between the
//! left column and the middle one, where no pocket is. The left half has
//! dovetail keys, with crush ribs on their flanks, which press down into
//! the right half's sockets, with glue. The seam's own edges are left
//! square, to meet flush.
//!
//! The project also draws a template for routing the tray's pockets in wood,
//! with a guide bushing round a straight bit. The template is a plate with an
//! opening over each pocket. Each opening is wider than its pocket by the
//! distance from the bushing's outside to the bit's edge. The plate is bigger
//! than the tray all round, so its front and back edges are screwed to wood
//! that is cut off afterward. The plate is wider than the bed, so it's printed
//! as two halves with a dovetailed seam, as the tray is, but not glued.
//!
//! The portafilter stand's opening also guides the bushing round the inside
//! of the groove, with a disc that two arms join to the plate. The arms cover
//! part of the groove. They run diagonally, so turning the right half over
//! puts them a quarter turn round, and the rest of the groove can be cut.

use glam::{DVec2, DVec3, dvec2};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Edge, Failed, FontStyle, Invalid, Object, OrcaSettings, Piece, Placement, Plane,
    Printer, Profile, Project, Skip, Solid, View, text,
};

// The seam's keys

/// A key's width at the seam, how far it reaches into the right half, and
/// how far each flank leans out as it goes, in degrees.
const KEY_NECK: f64 = 8.0;
const KEY_DEPTH: f64 = 6.0;
const KEY_FLARE: f64 = 30.0;
/// Its far corners are rounded.
const KEY_ROUND: f64 = 1.0;
/// From the tray's front and back to the keys nearest them.
const KEY_INSET: f64 = 5.0;
/// A rib up each flank: its radius, and how far it bites into the socket.
const RIB_R: f64 = 0.5;
const RIB_CRUSH: f64 = 0.1;
/// The least left between a socket and a pocket.
const KEY_WALL: f64 = 2.0;
/// The bottom's edges, lightly.
const FOOT_CHAMFER: f64 = 0.5;

// The routing template

/// Why the template and the depth blocks aren't audited.
const JIG: &str = "The routing template is a tool, so its finish doesn't matter";
/// The screws that hold a plate down: a No. 8 wood screw's hole, its head, and
/// how far the head sits below the plate's top.
const SCREW_HOLE: f64 = 4.5;
const SCREW_HEAD: f64 = 9.0;
const SCREW_SUNK: f64 = 0.5;
/// From the plate's front and back edges to its screws, and between screws.
const SCREW_INSET: f64 = 10.0;
const SCREW_PITCH: f64 = 50.0;
/// The least width left between a screw's head and the tray.
const SCREW_WALL: f64 = 5.0;
/// The least width of the plate left between two openings, and from an opening
/// to the seam. It can be thin because it lies flat on the wood.
const PLATE_WALL: f64 = 2.5;
/// From an opening to the middle of its label.
const LABEL_GAP: f64 = 5.0;
/// The width of the arms that hold the disc in the portafilter stand's opening.
const ARM: f64 = 15.0;
/// The radius of the corners where the arms meet the disc and the plate.
const ARM_ROUND: f64 = 1.5;
/// The labels of the openings and the depth blocks: their font, and the size
/// and the depth of their letters. The letters are inlaid in a second color,
/// flush with the top.
const LABEL_FONT: &str = "TeX Gyre Heros";
const LABEL_SIZE: f64 = 5.0;
const LABEL_DEPTH: f64 = 0.6;
/// A depth block's length and width, and the gap between blocks as drawn.
const BLOCK_SIDE: f64 = 25.0;
const BLOCK_GAP: f64 = 5.0;

/// A round pocket, for a tool of this diameter.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Round {
    pub diameter: f64,
    pub depth: f64,
}

/// A groove for a tube stood on its end: of this diameter outside, and with
/// a wall this thick.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ring {
    pub diameter: f64,
    pub wall: f64,
    pub depth: f64,
}

/// A pocket for something square, its corners rounded.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Square {
    /// Across, and front to back.
    pub size: [f64; 2],
    /// Its corners' radius.
    pub corner: f64,
    pub depth: f64,
    /// How wide the tool is above the pocket, across and front to back. The
    /// pocket's cell is at least this big, so that a tool that stands over
    /// its pocket's rim still keeps its distance from its neighbors.
    pub body: [f64; 2],
}

/// A round pocket for the foot of a cup whose side leans out over the
/// pocket's rim.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    /// How wide the cup is at the height of the tray's top, which is `depth`
    /// above the bottom of the cup's foot.
    pub diameter: f64,
    pub depth: f64,
    /// How wide the cup is over the seat, front to back: its cell is this
    /// deep, to keep it clear of what's in front of it.
    pub body: f64,
}

/// The template for routing the tray's pockets, and what it is used with.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Template {
    /// The diameter of the straight bit.
    pub bit: f64,
    /// The outside diameter of the guide bushing.
    pub bushing: f64,
    /// The template's thickness. It must be more than the bushing stands out
    /// from the router's base.
    pub thickness: f64,
    /// How far the plate reaches past the tray, all round.
    pub margin: f64,
    /// The color of the labels.
    pub label_color: String,
}

impl Default for Template {
    fn default() -> Self {
        Self {
            // 3/8 inch, the widest common bit that fits the portafilter
            // stand's groove.
            bit: 9.525,
            // 5/8 inch.
            bushing: 15.875,
            // A short bushing, made for 1/4 inch templates, stands out about
            // 5.6 mm.
            thickness: 8.0,
            // As much as the bed takes, for a plate 260 mm deep.
            margin: 22.5,
            label_color: "black".into(),
        }
    }
}

impl Template {
    /// How far the bit's edge is inside the bushing's.
    fn offset(&self) -> f64 {
        (self.bushing - self.bit) / 2.0
    }
}

/// The tools, and the tray round them, in millimeters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// Front left.
    pub scale: Square,
    /// Front middle.
    pub dosing_ring: Round,
    /// Front right.
    pub portafilter_stand: Ring,
    /// Back left.
    pub dosing_tray: Seat,
    /// Back middle.
    pub wdt_stand: Round,
    /// Back right.
    pub tamper: Round,
    /// Room round each tool that's taken out and put back in use, a side.
    pub clearance: f64,
    /// And round those that stay but for cleaning: the portafilter stand
    /// and the WDT stand.
    pub snug: f64,
    pub thickness: f64,
    /// The least distance between two tools or their pockets. The gap is
    /// measured between cells, which include each tool's clearance, so the
    /// distance holds even when two tools are pushed toward each other.
    pub gap: f64,
    /// From the outermost cells to the tray's edge.
    pub border: f64,
    /// The radius of the tray's corners.
    pub corner: f64,
    /// Of the top's edges: the tray's own, and each pocket's rim. The
    /// scale's rim is rounded by at most half its pocket's depth, so that
    /// a shallow pocket keeps an upright wall to hold the scale.
    pub roundover: f64,
    /// Room round the seam's keys in their sockets, a side.
    pub joint_clearance: f64,
    /// For routing the tray in wood.
    pub template: Template,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            // An Acaia Lunar's base plate, which is all that's in the
            // pocket: the scale itself is 105 across, and stands over the
            // pocket's rim.
            scale: Square {
                size: [101.0, 101.0],
                corner: 12.0,
                depth: 1.0,
                body: [105.0, 105.0],
            },
            dosing_ring: Round {
                diameter: 75.3,
                depth: 5.0,
            },
            // A tube: its wall alone is in the tray, which holds it inside
            // and out.
            portafilter_stand: Ring {
                diameter: 94.4,
                wall: 10.4,
                depth: 10.0,
            },
            // A Loveramics dosing tray, the small one. By photos against a
            // rule, its foot is about 42 mm across and 1.2 mm tall, and its
            // side leans out from there, to about 44.5 mm across 2 mm up.
            dosing_tray: Seat {
                diameter: 44.5,
                depth: 2.0,
                // It sits sideways, its spout to one side.
                body: 77.0,
            },
            tamper: Round {
                diameter: 58.4,
                depth: 5.0,
            },
            wdt_stand: Round {
                diameter: 51.5,
                depth: 7.5,
            },
            clearance: 0.75,
            snug: 0.2,
            thickness: 12.0,
            gap: 10.0,
            border: 10.0,
            corner: 8.0,
            roundover: 1.0,
            joint_clearance: 0.15,
            template: Template::default(),
        }
    }
}

/// A pocket, with its tool's clearance in it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Pocket {
    Round {
        r: f64,
        depth: f64,
    },
    /// A groove, from `r` in.
    Ring {
        r: f64,
        wide: f64,
        depth: f64,
    },
    Square {
        size: DVec2,
        corner: f64,
        depth: f64,
        /// How big its cell is, if more than its mouth.
        body: DVec2,
    },
    Seat {
        r: f64,
        depth: f64,
        /// How deep its cell is, front to back, if more than its mouth.
        body: f64,
    },
}

impl Pocket {
    fn depth(&self) -> f64 {
        match *self {
            Pocket::Round { depth, .. }
            | Pocket::Ring { depth, .. }
            | Pocket::Square { depth, .. }
            | Pocket::Seat { depth, .. } => depth,
        }
    }

    /// The template's opening for the pocket, centered on `at`: the pocket's
    /// outside, grown by `offset`.
    fn opening(&self, at: DVec2, offset: f64) -> Profile {
        match *self {
            Pocket::Round { r, .. } | Pocket::Seat { r, .. } | Pocket::Ring { r, .. } => {
                Profile::circle(at, r + offset)
            }
            Pocket::Square { size, corner, .. } => {
                Profile::rounded_rectangle(at, size + 2.0 * offset, corner + offset)
            }
        }
    }

    /// The diameter of the widest bit that can cut the pocket.
    fn widest_bit(&self) -> f64 {
        match *self {
            Pocket::Round { r, .. } | Pocket::Seat { r, .. } => 2.0 * r,
            Pocket::Ring { wide, .. } => wide,
            Pocket::Square { corner, .. } => 2.0 * corner,
        }
    }

    /// Its cell: its mouth, at the tray's top, across and front to back,
    /// or what stands in it, if that's more.
    fn size(&self) -> DVec2 {
        match *self {
            Pocket::Round { r, .. } | Pocket::Ring { r, .. } => DVec2::splat(2.0 * r),
            Pocket::Square { size, body, .. } => size.max(body),
            Pocket::Seat { r, body, .. } => dvec2(2.0 * r, body.max(2.0 * r)),
        }
    }

    /// How near its mouth, centered on `at`, comes to a point.
    fn apart(&self, at: DVec2, point: DVec2) -> f64 {
        let from = (point - at).abs();
        match *self {
            Pocket::Square { size, corner, .. } => {
                let past = (from - (size / 2.0 - DVec2::splat(corner))).max(DVec2::ZERO);
                past.length() - corner
            }
            _ => from.length() - self.size().x / 2.0,
        }
    }
}

/// The tray, laid out.
#[derive(Debug, Clone, PartialEq)]
struct Tray {
    p: Params,
    /// By row, the front one first, and in each from the left.
    pockets: [[Pocket; 3]; 2],
    /// The middle of each column and of each row.
    xs: [f64; 3],
    ys: [f64; 2],
    size: DVec2,
    /// Where it's split: x.
    seam: f64,
}

/// Either half of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Half {
    Left,
    Right,
}

fn level(edge: &Edge, z: f64) -> bool {
    let at = |p: DVec3| (p.z - z).abs() < 1e-6;
    at(edge.middle) && edge.ends.into_iter().all(at)
}

fn rect(lo: DVec2, hi: DVec2) -> Profile {
    Profile::polygon(&[lo, dvec2(hi.x, lo.y), hi, dvec2(lo.x, hi.y)])
}

impl Tray {
    fn new(p: &Params) -> Self {
        let c = p.clearance;
        let round = |tool: Round, c: f64| Pocket::Round {
            r: tool.diameter / 2.0 + c,
            depth: tool.depth,
        };
        let pockets = [
            [
                Pocket::Square {
                    size: DVec2::from(p.scale.size) + 2.0 * c,
                    corner: p.scale.corner + c,
                    depth: p.scale.depth,
                    body: DVec2::from(p.scale.body) + 2.0 * c,
                },
                round(p.dosing_ring, c),
                Pocket::Ring {
                    r: p.portafilter_stand.diameter / 2.0 + p.snug,
                    wide: p.portafilter_stand.wall + 2.0 * p.snug,
                    depth: p.portafilter_stand.depth,
                },
            ],
            [
                Pocket::Seat {
                    r: p.dosing_tray.diameter / 2.0 + c,
                    depth: p.dosing_tray.depth,
                    body: p.dosing_tray.body + 2.0 * c,
                },
                round(p.wdt_stand, p.snug),
                round(p.tamper, c),
            ],
        ];
        let widest = |i: usize| pockets[0][i].size().x.max(pockets[1][i].size().x);
        let deepest = |row: &[Pocket; 3]| row.iter().map(|p| p.size().y).fold(0.0, f64::max);
        let (mut xs, mut ys) = ([0.0; 3], [0.0; 2]);
        let mut x = p.border - p.gap;
        for (i, middle) in xs.iter_mut().enumerate() {
            *middle = x + p.gap + widest(i) / 2.0;
            x += p.gap + widest(i);
        }
        let mut y = p.border - p.gap;
        for (row, middle) in pockets.iter().zip(&mut ys) {
            *middle = y + p.gap + deepest(row) / 2.0;
            y += p.gap + deepest(row);
        }
        Self {
            p: p.clone(),
            pockets,
            xs,
            ys,
            size: dvec2(x + p.border, y + p.border),
            seam: xs[0] + widest(0) / 2.0 + p.gap / 2.0,
        }
    }

    /// Each pocket, and where its middle is.
    fn cells(&self) -> impl Iterator<Item = (Pocket, DVec2)> + '_ {
        (0..2).flat_map(move |j| {
            (0..3).map(move |i| (self.pockets[j][i], dvec2(self.xs[i], self.ys[j])))
        })
    }

    /// A key's width at its far end.
    fn key_wide() -> f64 {
        KEY_NECK + 2.0 * KEY_DEPTH * KEY_FLARE.to_radians().tan()
    }

    /// Where the keys are, along the seam: by the front, between the rows,
    /// and by the back, where the round pockets leave them room.
    fn keys(&self) -> [f64; 3] {
        let inset = KEY_INSET + Self::key_wide() / 2.0;
        let front = self.pockets[0]
            .iter()
            .map(|p| p.size().y)
            .fold(0.0, f64::max);
        [
            inset,
            self.p.border + front + self.p.gap / 2.0,
            self.size.y - inset,
        ]
    }

    /// A key about `y`, from a little inside the left half: a dovetail, its
    /// far corners rounded.
    fn key(seam: f64, y: f64) -> Result<Profile, Failed> {
        let (neck, wide) = (KEY_NECK / 2.0, Self::key_wide() / 2.0);
        let (root, seam, far) = (seam - 2.0 * KEY_ROUND - 1.0, seam, seam + KEY_DEPTH);
        Profile::polygon(&[
            dvec2(root, y - neck),
            dvec2(seam, y - neck),
            dvec2(far, y - wide),
            dvec2(far, y + wide),
            dvec2(seam, y + neck),
            dvec2(root, y + neck),
        ])
        .offset(-KEY_ROUND)?
        .offset(KEY_ROUND)
    }

    /// A key's crush ribs: one halfway along each flank, standing out of it
    /// by the socket's clearance and their bite.
    fn ribs(&self, y: f64) -> Profile {
        let (sin, cos) = KEY_FLARE.to_radians().sin_cos();
        let out = self.p.joint_clearance + RIB_CRUSH - RIB_R;
        let regions = [-1.0, 1.0]
            .into_iter()
            .flat_map(|side| {
                let middle = dvec2(
                    self.seam + KEY_DEPTH / 2.0,
                    y + side * (KEY_NECK + Self::key_wide()) / 4.0,
                );
                let normal = dvec2(-sin, side * cos);
                Profile::circle(middle + out * normal, RIB_R).regions
            })
            .collect();
        Profile { regions }
    }

    /// A half's outline: the left one with its keys, the right one less
    /// their sockets.
    fn outline(&self, half: Half) -> Result<Profile, Failed> {
        let whole = Profile::rounded_rectangle(self.size / 2.0, self.size, self.p.corner);
        let past = DVec2::splat(1.0);
        let mut keys = Profile::default();
        for y in self.keys() {
            keys = keys.union(&Self::key(self.seam, y)?)?;
        }
        match half {
            Half::Left => {
                let mut left = whole
                    .intersection(&rect(-past, dvec2(self.seam, self.size.y + 1.0)))?
                    .union(&keys)?;
                for y in self.keys() {
                    left = left.union(&self.ribs(y))?;
                }
                Ok(left)
            }
            Half::Right => whole
                .intersection(&rect(dvec2(self.seam, -1.0), self.size + past))?
                .difference(&keys.offset(self.p.joint_clearance)?),
        }
    }

    /// The roundover of the rim of the scale's pocket.
    fn scale_roundover(&self) -> f64 {
        self.p.roundover.min(self.p.scale.depth / 2.0)
    }

    /// Whether a point is on the rim of the scale's pocket.
    fn on_scale_rim(&self, at: DVec3) -> bool {
        let middle = dvec2(self.xs[0], self.ys[0]);
        self.pockets[0][0].apart(middle, at.truncate()).abs() < 1e-3
    }

    /// Whether a point is at the seam: on it, or on a key or its socket.
    /// Not merely near it, as a pocket's rim is.
    fn at_seam(&self, at: DVec3) -> bool {
        let reach = Self::key_wide() / 2.0 + 1.0;
        let on_key = (self.seam..self.seam + KEY_DEPTH + 1.0).contains(&at.x)
            && self.keys().into_iter().any(|y| (at.y - y).abs() < reach);
        (at.x - self.seam).abs() < 0.5 || on_key
    }

    /// What's cut for a pocket, from its floor to past the tray's top.
    fn cut(&self, draw: &Draw, pocket: Pocket, at: DVec2) -> Result<Solid, Failed> {
        let top = self.p.thickness;
        let floor = top - pocket.depth();
        let face = match pocket {
            Pocket::Round { r, .. } | Pocket::Seat { r, .. } => Profile::circle(at, r),
            Pocket::Ring { r, wide, .. } => {
                Profile::circle(at, r).difference(&Profile::circle(at, r - wide))?
            }
            Pocket::Square { size, corner, .. } => Profile::rounded_rectangle(at, size, corner),
        };
        draw.up(&face, floor, pocket.depth() + 1.0)
    }

    /// What a screw takes out of a plate: a hole, and a countersink for its
    /// head in the top, and in the bottom too if `both`.
    fn screw(draw: &Draw, at: DVec2, thickness: f64, both: bool) -> Result<Solid, Failed> {
        let (hole, head) = (SCREW_HOLE / 2.0, SCREW_HEAD / 2.0);
        let sunk = SCREW_SUNK + head - hole;
        // Half of it, from its axis out, turned about the axis.
        let mut half = vec![dvec2(0.0, -1.0)];
        if both {
            half.extend([
                dvec2(head, -1.0),
                dvec2(head, SCREW_SUNK),
                dvec2(hole, sunk),
            ]);
        } else {
            half.push(dvec2(hole, -1.0));
        }
        half.extend([
            dvec2(hole, thickness - sunk),
            dvec2(head, thickness - SCREW_SUNK),
            dvec2(head, thickness + 1.0),
            dvec2(0.0, thickness + 1.0),
        ]);
        let upright = Plane {
            origin: at.extend(0.0),
            x: DVec3::X,
            y: DVec3::Z,
        };
        draw.revolve(
            &Profile::polygon(&half).on(upright),
            at.extend(0.0),
            DVec3::Z,
            360.0,
        )
    }

    /// Where the template's halves meet: midway between the openings to either
    /// side, which leaves the most of both halves.
    fn template_seam(&self) -> f64 {
        let offset = self.p.template.offset();
        let edge = |column: usize, side: usize| {
            [0, 1].map(|row| {
                let at = dvec2(self.xs[column], 0.0);
                self.pockets[row][column].opening(at, offset).bounds()[side].x
            })
        };
        let ([a, b], [c, d]) = (edge(0, 1), edge(1, 0));
        (a.max(b) + c.min(d)) / 2.0
    }

    /// A half of the template's plate, where it sits over the tray, and the
    /// labels of its openings.
    fn template_half(
        &self,
        draw: &Draw,
        half: Half,
        labels: &[[String; 3]; 2],
    ) -> Result<[Solid; 2], Failed> {
        let Template {
            thickness, margin, ..
        } = self.p.template;
        let offset = self.p.template.offset();
        let seam = self.template_seam();
        let (lo, hi) = (DVec2::splat(-margin), self.size + margin);
        let whole = Profile::rounded_rectangle(self.size / 2.0, hi - lo, 8.0);
        // One key in the margin at either end of the seam, and one between the
        // rows, where the openings leave them room.
        let mut keys = Profile::default();
        for y in [-margin / 2.0, self.keys()[1], self.size.y + margin / 2.0] {
            keys = keys.union(&Self::key(seam, y)?)?;
        }
        let past = DVec2::ONE;
        let (mut outline, columns) = match half {
            Half::Left => (
                whole
                    .intersection(&rect(lo - past, dvec2(seam, hi.y + 1.0)))?
                    .union(&keys)?,
                0..1,
            ),
            Half::Right => (
                whole
                    .intersection(&rect(dvec2(seam, lo.y - 1.0), hi + past))?
                    .difference(&keys.offset(self.p.joint_clearance)?)?,
                1..3,
            ),
        };
        let mut letters = Profile::default();
        for column in columns {
            for row in [0, 1] {
                let at = dvec2(self.xs[column], self.ys[row]);
                let pocket = self.pockets[row][column];
                let mut opening = pocket.opening(at, offset);
                // In front of the front row, and behind the back one.
                let y = [
                    opening.bounds()[0].y - LABEL_GAP,
                    opening.bounds()[1].y + LABEL_GAP,
                ][row];
                let label = &labels[row][column];
                let label = text(label, LABEL_SIZE, LABEL_FONT, FontStyle::Bold)
                    .map_err(|why| Failed { doing: "text", why })?
                    .moved(dvec2(at.x, y));
                letters.regions.extend(label.regions);
                if let Pocket::Ring { r, wide, .. } = pocket {
                    let along = DVec2::ONE.normalize() * (r + offset + 1.0);
                    let across = along.perp().normalize() * ARM / 2.0;
                    let arms = Profile::polygon(&[
                        at - along - across,
                        at + along - across,
                        at + along + across,
                        at - along + across,
                    ]);
                    opening = opening
                        .difference(&Profile::circle(at, r - wide - offset))?
                        .difference(&arms)?
                        // The corners are rounded, as brepkit's mesh of the
                        // plate isn't closed if they're sharp. The bushing is
                        // too big to reach into them either way.
                        .offset(-ARM_ROUND)?
                        .offset(ARM_ROUND)?;
                }
                outline = outline.difference(&opening)?;
            }
        }
        // The screws are evenly spaced from the middle of the portafilter
        // stand's groove, which the right half is turned over about, for them
        // to meet the same holes in the wood either way up.
        let mut screws = Vec::new();
        let (from, to) = match half {
            Half::Left => (lo.x, seam),
            Half::Right => (seam, hi.x),
        };
        let middle = self.xs[2];
        let first = ((from + SCREW_HEAD - middle) / SCREW_PITCH).ceil() as i32;
        let last = ((to - SCREW_HEAD - middle) / SCREW_PITCH).floor() as i32;
        for k in first..=last {
            for y in [lo.y + SCREW_INSET, hi.y - SCREW_INSET] {
                let at = dvec2(middle + f64::from(k) * SCREW_PITCH, y);
                screws.push(Self::screw(draw, at, thickness, half == Half::Right)?);
            }
        }
        let body = draw.up(&outline, 0.0, thickness)?.cut_all(&screws)?;
        Self::inlaid(draw, &body, &letters, thickness)
    }

    /// `body`, less letters inlaid in its top at `z`, and the letters.
    fn inlaid(draw: &Draw, body: &Solid, letters: &Profile, z: f64) -> Result<[Solid; 2], Failed> {
        let floor = z - LABEL_DEPTH;
        // The cut reaches past the top, as brepkit won't cut flush with it.
        let hollow = draw.up(letters, floor, LABEL_DEPTH + 1.0)?;
        Ok([body.cut(&hollow)?, draw.up(letters, floor, LABEL_DEPTH)?])
    }

    /// The pockets' depths, each once, the shallowest first.
    fn depths(&self) -> Vec<f64> {
        let mut depths: Vec<f64> = self.cells().map(|(pocket, _)| pocket.depth()).collect();
        depths.sort_by(f64::total_cmp);
        depths.dedup();
        depths
    }

    /// A block as thick as a pocket is deep, the `i`th in a row of them, and
    /// its label.
    fn depth_block(draw: &Draw, i: usize, depth: f64) -> Result<[Solid; 2], Failed> {
        let x = i as f64 * (BLOCK_SIDE + BLOCK_GAP);
        let middle = dvec2(x, 0.0) + BLOCK_SIDE / 2.0;
        let face = Profile::rounded_rectangle(middle, DVec2::splat(BLOCK_SIDE), 3.0);
        let body = draw.up(&face, 0.0, depth)?;
        let letters = text(
            &format!("{depth} mm"),
            LABEL_SIZE,
            LABEL_FONT,
            FontStyle::Bold,
        )
        .map_err(|why| Failed { doing: "text", why })?
        .moved(middle);
        Self::inlaid(draw, &body, &letters, depth)
    }

    /// A half: its outline drawn up, less its pockets, its top's edges
    /// rounded over and its bottom's chamfered lightly, but for the seam's.
    fn half(&self, draw: &Draw, half: Half) -> Result<Solid, Failed> {
        let top = self.p.thickness;
        let mut cuts = Vec::new();
        for (pocket, at) in self.cells() {
            if (at.x < self.seam) == (half == Half::Left) {
                cuts.push(self.cut(draw, pocket, at)?);
            }
        }
        let rim = |edge: &Edge| level(edge, top) && edge.turn > 1.0 && !self.at_seam(edge.middle);
        let tray = draw
            .up(&self.outline(half)?, 0.0, top)?
            .cut_all(&cuts)?
            // First, as brepkit won't once the top's are rounded.
            .chamfer(FOOT_CHAMFER, |edge| {
                level(edge, 0.0) && !self.at_seam(edge.middle)
            })?
            .fillet(self.p.roundover, |edge| {
                rim(edge) && !self.on_scale_rim(edge.middle)
            })?;
        match half {
            Half::Left => tray.fillet(self.scale_roundover(), |edge| {
                rim(edge) && self.on_scale_rim(edge.middle)
            }),
            Half::Right => Ok(tray),
        }
    }
}

pub struct EspressoTray;

impl Project for EspressoTray {
    type Params = Params;

    fn name(&self) -> &'static str {
        "espresso-tray"
    }

    fn description(&self) -> &'static str {
        "A tray with a pocket for each espresso tool, two rows of three"
    }

    fn design(&self, params: &Params, printer: &Printer) -> Result<Design, Invalid> {
        let wrong = |field: &str, why: &str| {
            Err(Invalid {
                field: field.into(),
                why: why.into(),
            })
        };
        let p = params;
        for (field, value) in [
            ("clearance", p.clearance),
            ("snug", p.snug),
            ("joint_clearance", p.joint_clearance),
        ] {
            if value < 0.0 {
                return wrong(field, "it can't be less than nothing");
            }
        }
        for (field, value) in [
            ("thickness", p.thickness),
            ("gap", p.gap),
            ("border", p.border),
            ("corner", p.corner),
            ("roundover", p.roundover),
            ("scale.size", p.scale.size[0].min(p.scale.size[1])),
            ("scale.corner", p.scale.corner),
            ("scale.depth", p.scale.depth),
            ("dosing_tray.diameter", p.dosing_tray.diameter),
        ] {
            if value <= 0.0 {
                return wrong(field, "it must be more than nothing");
            }
        }
        if 2.0 * p.scale.corner > p.scale.size[0].min(p.scale.size[1]) {
            return wrong("scale.corner", "its corners are rounder than it's wide");
        }
        let stand = p.portafilter_stand;
        if stand.diameter <= 0.0 {
            return wrong("portafilter_stand.diameter", "it must be more than nothing");
        }
        if stand.wall + 2.0 * p.snug <= 2.0 * p.roundover {
            return wrong(
                "portafilter_stand.wall",
                "its groove is no wider than its rims' roundovers",
            );
        }
        if stand.diameter / 2.0 - stand.wall - p.snug <= p.roundover {
            return wrong(
                "portafilter_stand.wall",
                "it leaves nothing of the tray inside the stand",
            );
        }
        for (field, tool) in [
            ("dosing_ring", p.dosing_ring),
            ("tamper", p.tamper),
            ("wdt_stand", p.wdt_stand),
        ] {
            if tool.diameter <= 0.0 {
                return wrong(&format!("{field}.diameter"), "it must be more than nothing");
            }
        }
        // A floor under each pocket, and the bottom's chamfer under that.
        for (field, depth) in [
            ("scale.depth", p.scale.depth),
            ("portafilter_stand.depth", p.portafilter_stand.depth),
            ("dosing_ring.depth", p.dosing_ring.depth),
            ("dosing_tray.depth", p.dosing_tray.depth),
            ("tamper.depth", p.tamper.depth),
            ("wdt_stand.depth", p.wdt_stand.depth),
        ] {
            // The scale's rim has a smaller roundover when its pocket is shallow.
            if field != "scale.depth" && depth <= p.roundover {
                return wrong(field, "it's no deeper than its rim's roundover");
            }
            if depth > p.thickness - 1.0 {
                return wrong(field, "it leaves less than 1 mm of the tray under it");
            }
        }
        if p.gap < 2.0 * p.roundover + 2.0 || p.border < 2.0 * p.roundover + 1.0 {
            return wrong(
                "roundover",
                "the rims' roundovers leave nothing between them",
            );
        }
        let tray = Tray::new(p);
        if 2.0 * p.corner > tray.size.min_element() {
            return wrong("corner", "its corners are rounder than it's wide");
        }
        // The sockets, each as a box: clear of every pocket.
        let reach = KEY_DEPTH + p.joint_clearance;
        let wide = Tray::key_wide() / 2.0 + p.joint_clearance;
        for y in tray.keys() {
            let (lo, hi) = (
                dvec2(tray.seam, y - wide),
                dvec2(tray.seam + reach, y + wide),
            );
            for (pocket, at) in tray.cells() {
                let nearest = at.clamp(lo, hi);
                if pocket.apart(at, nearest) < p.roundover + KEY_WALL {
                    return wrong("gap", "a pocket leaves no room for the seam's keys");
                }
            }
        }
        let template = &p.template;
        if template.bit <= 0.0 {
            return wrong("template.bit", "it must be more than nothing");
        }
        if template.bushing <= template.bit {
            return wrong("template.bushing", "the bit doesn't fit through it");
        }
        if template.thickness <= 2.0 * (SCREW_SUNK + (SCREW_HEAD - SCREW_HOLE) / 2.0) + 1.0 {
            return wrong("template.thickness", "it's too thin for its screws' heads");
        }
        if template.margin < SCREW_INSET + SCREW_HEAD / 2.0 + SCREW_WALL {
            return wrong(
                "template.margin",
                "it leaves no room for screws in front of the tray and behind it",
            );
        }
        if tray.size.y + 2.0 * template.margin > printer.bed.x.min(printer.bed.y) {
            return wrong("template.margin", "it makes the plate deeper than the bed");
        }
        let offset = template.offset();
        for (pocket, _) in tray.cells() {
            if template.bit > pocket.widest_bit() {
                return wrong("template.bit", "it's too wide to cut one of the pockets");
            }
            // The bushing is kept off the groove for this far to either side of
            // an arm's middle. That must be less than an eighth of a turn, for
            // the two goes to cut all of the groove.
            if let Pocket::Ring { r, wide, .. } = pocket
                && (ARM + template.bushing) / 2.0
                    >= (r - wide - offset) * std::f64::consts::FRAC_1_SQRT_2
            {
                return wrong(
                    "template.bushing",
                    "the arms cover too much of the portafilter stand's groove",
                );
            }
        }
        // The openings, each clear of the others and of the seam.
        let seam = tray.template_seam();
        let openings: Vec<_> = tray
            .cells()
            .map(|(pocket, at)| (at, pocket.opening(at, offset).bounds()))
            .collect();
        for (i, (at, [lo, hi])) in openings.iter().enumerate() {
            let crowded = openings[..i]
                .iter()
                .any(|(_, [from, to])| (*lo - *to).max(*from - *hi).max_element() < PLATE_WALL);
            let to_seam = if at.x < seam {
                seam - hi.x
            } else {
                lo.x - seam
            };
            if crowded || to_seam < PLATE_WALL || lo.min_element() < 0.0 {
                return wrong(
                    "template.bushing",
                    "the openings leave too little of the plate between them",
                );
            }
        }
        let widths = [tray.seam + KEY_DEPTH, tray.size.x - tray.seam];
        for width in widths {
            if width.min(tray.size.y) > printer.bed.x.min(printer.bed.y)
                || width.max(tray.size.y) > printer.bed.x.max(printer.bed.y)
            {
                return Err(Invalid::together(
                    "a half of the tray is bigger than the bed",
                ));
            }
        }
        let object = |name: &str, half: Half, said: String| {
            let of = tray.clone();
            let seam = tray.clone();
            let name = name.to_string();
            Object {
                name: name.clone(),
                description: said,
                draw: Box::new(move |draw| {
                    Ok(vec![
                        Piece::builder()
                            .solid(of.half(draw, half)?)
                            .name(name.clone())
                            .parent("tray")
                            .build(),
                    ])
                }),
                count: 1,
                settings: OrcaSettings::default(),
                tuning: Vec::new(),
                skip_audit: vec![Skip::new(
                    "The seam's edges meet square, to close flush",
                    move |found, _| seam.at_seam(found.at),
                )],
            }
        };
        // A piece of the template, as an object of its own.
        type Drawn = Box<dyn Fn(&Draw) -> Result<Vec<Piece>, Failed>>;
        let label_color = template.label_color.clone();
        // What `Tray::labeled` drew, as the two parts of one thing.
        let two_colors = move |name: &str, [body, label]: [Solid; 2]| {
            let piece = |solid: Solid, name: String| {
                Piece::builder().solid(solid).name(name).parent("template")
            };
            [
                piece(body, name.into()).orca_object(name).build(),
                piece(label, format!("{name} label"))
                    .orca_object(name)
                    .color(&label_color)
                    .several(true)
                    .build(),
            ]
        };
        // By row, as the pockets are.
        let tools = [
            ["scale", "dosing ring", "portafilter stand"],
            ["dosing tray", "WDT stand", "tamper"],
        ];
        let labels = [0, 1].map(|row| {
            [0, 1, 2].map(|column| {
                let depth = tray.pockets[row][column].depth();
                format!("{} {depth} mm", tools[row][column])
            })
        });
        let mut jigs = Vec::new();
        for (name, half, description) in [
            (
                "template-left",
                Half::Left,
                "The routing template's left half, with the seam's keys",
            ),
            (
                "template-right",
                Half::Right,
                "The routing template's right half, which is turned over for the groove",
            ),
        ] {
            let (of, two_colors, labels) = (tray.clone(), two_colors.clone(), labels.clone());
            let drawn: Drawn = Box::new(move |draw| {
                let drawn = of.template_half(draw, half, &labels)?;
                Ok(two_colors(name, drawn).into())
            });
            jigs.push(Object {
                name: name.into(),
                description: description.into(),
                draw: drawn,
                count: 1,
                settings: OrcaSettings::default(),
                tuning: Vec::new(),
                skip_audit: vec![Skip::anywhere(JIG)],
            });
        }
        let depths = tray.depths();
        let blocks = Object {
            name: "depth-blocks".into(),
            description: format!(
                "Blocks to set the router's depth stop by: {} mm",
                depths
                    .iter()
                    .map(f64::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            draw: Box::new(move |draw| {
                let mut pieces = Vec::new();
                for (i, depth) in depths.iter().enumerate() {
                    let drawn = Tray::depth_block(draw, i, *depth)?;
                    pieces.extend(two_colors(&format!("depth-block {depth} mm"), drawn));
                }
                Ok(pieces)
            }),
            count: 1,
            settings: OrcaSettings::default(),
            tuning: Vec::new(),
            skip_audit: vec![Skip::anywhere(JIG)],
        };
        jigs.push(blocks);
        let jig_names: Vec<String> = jigs.iter().map(|jig| jig.name.clone()).collect();
        let template_on_tray = Placement::moved(p.thickness * DVec3::Z);
        // In front of the template.
        let blocks_at =
            Placement::moved(DVec3::new(0.0, -template.margin - 15.0 - BLOCK_SIDE, 0.0));
        let whole = format!(
            "{:.1} x {:.1} x {:.1} mm",
            tray.size.x, tray.size.y, p.thickness
        );
        Ok(Design {
            objects: vec![
                object(
                    "left",
                    Half::Left,
                    "The scale's and the dosing tray's half, with the seam's keys".into(),
                ),
                object(
                    "right",
                    Half::Right,
                    "The other four tools' half, with the keys' sockets".into(),
                ),
            ]
            .into_iter()
            .chain(jigs)
            .collect(),
            views: vec![
                View {
                    name: "assembly".into(),
                    description: format!("The halves glued: {whole}"),
                    uses: vec!["left".into(), "right".into()],
                    arrange: Box::new(|_, objects| {
                        Ok(objects.values().flatten().cloned().collect())
                    }),
                },
                View {
                    name: "template".into(),
                    description: "The routing template, over the tray".into(),
                    uses: vec![
                        "left".into(),
                        "right".into(),
                        "template-left".into(),
                        "template-right".into(),
                    ],
                    arrange: Box::new(move |_, objects| {
                        let mut shown = Vec::new();
                        for (name, pieces) in objects {
                            for piece in pieces {
                                let mut piece = piece.clone();
                                if name.starts_with("template") {
                                    piece.at = template_on_tray;
                                }
                                shown.push(piece);
                            }
                        }
                        Ok(shown)
                    }),
                },
                View {
                    name: "template-all".into(),
                    description: "The routing template's halves and depth blocks".into(),
                    uses: jig_names.clone(),
                    arrange: Box::new(move |_, objects| {
                        let mut shown = Vec::new();
                        for (name, pieces) in objects {
                            for piece in pieces {
                                let mut piece = piece.clone();
                                if name == "depth-blocks" {
                                    piece.at = blocks_at;
                                }
                                shown.push(piece);
                            }
                        }
                        Ok(shown)
                    }),
                },
            ],
            plates: vec![vec!["left".into(), "right".into()], jig_names],
            ..Design::default()
        })
    }
}
