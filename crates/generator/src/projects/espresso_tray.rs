//! A tray for espresso tools: a block with a pocket for each, two rows of
//! three.
//!
//! x runs left to right, y from the front row to the back, z up, with the
//! tray's front left corner at the origin and its bottom on z = 0. Each
//! pocket is centered in its cell: a column is as wide as the wider of its
//! two pockets, a row as deep as its deepest.
//!
//! To be made of wood in time, so it's a plain block: flat-floored pockets a
//! router cuts, and rounded-over rims. The dosing tray's seat alone is curved:
//! a flat for its foot, and a cove up and out from it.
//!
//! It's wider than the bed, so it's printed as two halves, split between the
//! left column and the middle one, where no pocket is. The left half has
//! dovetail keys, with crush ribs on their flanks, which press down into
//! the right half's sockets, with glue. The seam's own edges are left
//! square, to meet flush.

use glam::{DVec2, DVec3, dvec2};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Edge, Failed, Invalid, Object, OrcaSettings, Outline, Piece, Plane, Printer,
    Profile, Project, Region, Segment, Skip, Solid, View,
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
}

/// A seat for a cup: a flat for its foot, and a cove up and out from it to
/// the tray's top.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    /// The foot's diameter.
    pub foot: f64,
    pub depth: f64,
    /// The cove's radius: no less than the depth, and the more, the
    /// shallower the cup's side it suits.
    pub cove: f64,
    /// How wide the cup is over the seat, front to back: its cell is this
    /// deep, to keep it clear of what's in front of it.
    pub body: f64,
}

/// The tools, and the tray round them, in millimeters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// Front left.
    pub scale: Square,
    /// Front middle.
    pub portafilter_stand: Ring,
    /// Front right.
    pub dosing_ring: Round,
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
    /// Between pockets.
    pub gap: f64,
    /// From the pockets to the tray's edge.
    pub border: f64,
    /// The radius of the tray's corners.
    pub corner: f64,
    /// Of the top's edges: the tray's own, and each pocket's rim.
    pub roundover: f64,
    /// Room round the seam's keys in their sockets, a side.
    pub joint_clearance: f64,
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
                depth: 2.5,
            },
            // A tube: its wall alone is in the tray, which holds it inside
            // and out.
            portafilter_stand: Ring {
                diameter: 94.4,
                wall: 10.4,
                depth: 10.0,
            },
            dosing_ring: Round {
                diameter: 75.3,
                depth: 5.0,
            },
            // A Loveramics dosing tray, the large one. By a photo of its
            // side against a rule, it's about 9.5 mm wider a side 6 mm up
            // from its foot: the cove is a little wider than that.
            dosing_tray: Seat {
                foot: 44.0,
                depth: 6.0,
                cove: 12.0,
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
            gap: 8.0,
            border: 10.0,
            corner: 8.0,
            roundover: 1.0,
            joint_clearance: 0.15,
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
    },
    Seat {
        r: f64,
        depth: f64,
        cove: f64,
        /// Its rim's roundover.
        round: f64,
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

    /// How far a seat's side reaches out past its flat, at the top: its
    /// cove, and the roundover that meets it.
    fn flare(depth: f64, cove: f64, round: f64) -> f64 {
        let both = cove + round;
        (both * both - (both - depth).powi(2)).sqrt()
    }

    /// Its cell: its mouth, at the tray's top, across and front to back,
    /// or what stands in it, if that's more.
    fn size(&self) -> DVec2 {
        match *self {
            Pocket::Round { r, .. } | Pocket::Ring { r, .. } => DVec2::splat(2.0 * r),
            Pocket::Square { size, .. } => size,
            Pocket::Seat {
                r,
                depth,
                cove,
                round,
                body,
            } => {
                let mouth = 2.0 * (r + Self::flare(depth, cove, round));
                dvec2(mouth, mouth.max(body))
            }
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
                },
                Pocket::Ring {
                    r: p.portafilter_stand.diameter / 2.0 + p.snug,
                    wide: p.portafilter_stand.wall + 2.0 * p.snug,
                    depth: p.portafilter_stand.depth,
                },
                round(p.dosing_ring, c),
            ],
            [
                Pocket::Seat {
                    r: p.dosing_tray.foot / 2.0 + c,
                    depth: p.dosing_tray.depth,
                    cove: p.dosing_tray.cove,
                    round: p.roundover,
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
    fn key(&self, y: f64) -> Result<Profile, Failed> {
        let (neck, wide) = (KEY_NECK / 2.0, Self::key_wide() / 2.0);
        let (root, seam, far) = (
            self.seam - 2.0 * KEY_ROUND - 1.0,
            self.seam,
            self.seam + KEY_DEPTH,
        );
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
            keys = keys.union(&self.key(y)?)?;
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
            Pocket::Round { r, .. } => Profile::circle(at, r),
            Pocket::Ring { r, wide, .. } => {
                Profile::circle(at, r).difference(&Profile::circle(at, r - wide))?
            }
            Pocket::Square { size, corner, .. } => Profile::rounded_rectangle(at, size, corner),
            Pocket::Seat {
                r,
                depth,
                cove,
                round,
                ..
            } => {
                // Half of it, from its middle out, turned about its middle:
                // the floor, the cove up from it, the roundover from that
                // to the top, and straight up. Its rim is drawn round here,
                // as brepkit won't round one where a cove meets the top.
                let out = r + Pocket::flare(depth, cove, round);
                let (cove_at, round_at) = (dvec2(r, floor + cove), dvec2(out, top - round));
                let meet = cove_at + (round_at - cove_at) * cove / (cove + round);
                let section = Outline {
                    start: dvec2(0.0, floor),
                    segments: vec![
                        Segment::Line {
                            to: dvec2(r, floor),
                        },
                        Segment::Arc {
                            to: meet,
                            center: cove_at,
                            clockwise: false,
                        },
                        Segment::Arc {
                            to: dvec2(out, top),
                            center: round_at,
                            clockwise: true,
                        },
                        Segment::Line {
                            to: dvec2(out, top + 1.0),
                        },
                        Segment::Line {
                            to: dvec2(0.0, top + 1.0),
                        },
                        Segment::Line {
                            to: dvec2(0.0, floor),
                        },
                    ],
                };
                let upright = Plane {
                    origin: at.extend(0.0),
                    x: DVec3::X,
                    y: DVec3::Z,
                };
                let section = Profile {
                    regions: vec![Region {
                        outline: section,
                        holes: Vec::new(),
                    }],
                };
                return draw.revolve(&section.on(upright), at.extend(0.0), DVec3::Z, 360.0);
            }
        };
        draw.up(&face, floor, pocket.depth() + 1.0)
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
        // Not the seat's rim, which is round as it's cut.
        let rim = |edge: &Edge| level(edge, top) && edge.turn > 1.0 && !self.at_seam(edge.middle);
        draw.up(&self.outline(half)?, 0.0, top)?
            .cut_all(&cuts)?
            // First, as brepkit won't once the top's are rounded.
            .chamfer(FOOT_CHAMFER, |edge| {
                level(edge, 0.0) && !self.at_seam(edge.middle)
            })?
            .fillet(self.p.roundover, rim)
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
            ("dosing_tray.foot", p.dosing_tray.foot),
        ] {
            if value <= 0.0 {
                return wrong(field, "it must be more than nothing");
            }
        }
        if 2.0 * p.scale.corner > p.scale.size[0].min(p.scale.size[1]) {
            return wrong("scale.corner", "its corners are rounder than it's wide");
        }
        if p.dosing_tray.cove < p.dosing_tray.depth {
            return wrong(
                "dosing_tray.cove",
                "the cove's radius is less than the seat's depth",
            );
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
            if depth <= p.roundover {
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
            ],
            views: vec![View {
                name: "assembly".into(),
                description: format!("The halves glued: {whole}"),
                uses: vec!["left".into(), "right".into()],
                arrange: Box::new(|_, objects| Ok(objects.values().flatten().cloned().collect())),
            }],
            plates: vec![vec!["left".into(), "right".into()]],
            ..Design::default()
        })
    }
}
