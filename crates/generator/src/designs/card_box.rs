//! An upright box for a deck of cards standing on end, with a lift-off lid
//! held on by magnets.
//!
//! x is across the cards, centered; y is front (0) to back; z is up. The seam
//! is level across the front and back and slopes up between them along the
//! sides.
//!
//! Ten flat panels, glued: the floor, the top, and a body and a lid piece of
//! each wall. Each prints outside down, so every face is off the bed. To glue
//! the body, or the lid: tape its panels up dry, outside, then run thin CA
//! along the inside corners.
//!
//! The joint is a mitred rabbet. The mitre runs through the outer `mitre` of
//! the wall, so the seam falls on the box's edge. Inside it, one panel ends
//! square in the other's rabbet: the front and back between the sides, the
//! floor and top in all four walls. Every panel goes on from outside, so none
//! is trapped, and nothing overhangs as printed. CA wicks through the rabbet
//! and stops at the glue break, a trough under the mitre's inner end.
//!
//! A panel's last layers flare a little past its edges, so the inside edges
//! that meet another piece are chamfered by `ease`: the top of a rabbet's
//! wall, the seam's edges, and (by `relief`) the end of a panel in a rabbet.
//! The rabbet's wall squares the joint: leave most of it.
//!
//! Bar magnets stand on edge in pockets in the front and back walls, each
//! facing its partner across the seam, behind a cover of plastic one line
//! wide, so the seam bears on plastic. They're magnetized through their
//! thickness: glue one of each pair in flipped. A trapezoid key on each
//! wall's seam locates the lid.
//!
//! Art is inlaid in the front, the back and the top: each a list of layers,
//! in the face's frame as it reads from outside, x to the right and y up.
//! The front's and the back's are from the box's middle and the floor; the
//! top's is from its center, its y toward the back. Each layer is a piece of
//! its own, `art_depth` deep, less the layers after it.
//!
//! This is python/designs/card_box.py's box.
//!
//! `seam_test` and `magnet_test` are its fits, to try before printing one.

use std::collections::HashMap;

use glam::{DVec2, DVec3, dvec2};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Draw, DrawFn, Failed, Invalid, Object, OrcaSettings, Piece, Placement, Plane, Profile, Skip,
    Solid, SurfacePattern, Tuning, WallGenerator,
};

/// On the bed: between a wall's body and lid pieces, and between panels.
const LID_GAP: f64 = 5.0;
pub const BED_GAP: f64 = 5.0;

/// The seam test's fits, each a key clearance and a magnet crush; how far it
/// spans along the wall; and how far from the seam.
const SEAM_FITS: [(f64, f64); 3] = [(0.05, 0.05), (0.05, 0.1), (0.05, 0.2)];
const SEAM_REACH: [f64; 2] = [-9.0, 31.0];
const SEAM_HEIGHT: f64 = 14.0;

/// The magnet test's crushes, and what it leaves around a pocket.
const MAGNET_CRUSHES: [f64; 3] = [0.05, 0.1, 0.2];
const MAGNET_RIM: f64 = 3.0;

type P2 = (f64, f64);

/// A side of the box. Each one's axis is also its rank: along an edge, the
/// panel of the higher rank ends square, in the other's rabbet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Left,
    Right,
    Front,
    Back,
    Floor,
    Top,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::Left,
        Face::Right,
        Face::Front,
        Face::Back,
        Face::Floor,
        Face::Top,
    ];

    pub const WALLS: [Face; 4] = [Face::Front, Face::Back, Face::Left, Face::Right];

    pub fn name(self) -> &'static str {
        match self {
            Face::Left => "left",
            Face::Right => "right",
            Face::Front => "front",
            Face::Back => "back",
            Face::Floor => "floor",
            Face::Top => "top",
        }
    }

    fn axis(self) -> usize {
        match self {
            Face::Left | Face::Right => 0,
            Face::Front | Face::Back => 1,
            Face::Floor | Face::Top => 2,
        }
    }

    /// At the far end of its axis.
    fn far(self) -> bool {
        matches!(self, Face::Right | Face::Back | Face::Top)
    }

    /// Which way its outside faces, along its axis.
    fn sign(self) -> f64 {
        if self.far() { 1.0 } else { -1.0 }
    }

    fn outward(self) -> DVec3 {
        self.sign() * DVec3::AXES[self.axis()]
    }

    fn holds_magnets(self) -> bool {
        self.axis() == 1
    }
}

/// One of the ten: a wall's body piece or its lid piece, the floor, or the
/// top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Panel {
    pub face: Face,
    /// A wall's piece above the seam.
    pub above: bool,
}

impl Panel {
    /// The body's, then the lid's.
    pub fn all() -> Vec<Panel> {
        let walls = |above| Face::WALLS.map(|face| Panel { face, above });
        let whole = |face| Panel { face, above: false };
        let mut all = walls(false).to_vec();
        all.push(whole(Face::Floor));
        all.extend(walls(true));
        all.push(whole(Face::Top));
        all
    }

    /// Whether it's the lid's, not the body's.
    pub fn is_lid(self) -> bool {
        self.above || self.face == Face::Top
    }

    pub fn name(self) -> String {
        if self.above {
            format!("lid {}", self.face.name())
        } else {
            self.face.name().to_string()
        }
    }
}

/// Bar magnets in the seam, and the pockets they're glued into.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Magnets {
    /// Length, height, thickness.
    pub size: [f64; 3],
    /// Pocket clearance on the thickness.
    pub clearance: f64,
    /// Room on the magnet's height. Loose: a tight magnet bows the cover out
    /// at the seam, and its partner's pull seats it anyway.
    pub slack: f64,
    /// Gap for excess glue past a magnet's ends and far edge, crossed by
    /// crush ribs and stop pads.
    pub glue_gap: f64,
    /// How far each end's crush ribs bite.
    pub crush: f64,
    /// A crush rib's width at its root. A pointed rib printed about 0.1 mm
    /// short, and a 0.15 mm crush gripped nothing.
    pub rib_width: f64,
    /// And at its flat tip.
    pub rib_tip_width: f64,
    /// Plastic outside a pocket.
    pub skin: f64,
    /// Plastic between a magnet and the seam.
    pub cover: f64,
}

impl Default for Magnets {
    fn default() -> Self {
        Self {
            size: [19.0, 9.0, 2.5],
            clearance: 0.12,
            slack: 0.3,
            glue_gap: 0.4,
            crush: 0.1,
            rib_width: 1.2,
            rib_tip_width: 0.4,
            skin: 0.84,
            cover: 0.4,
        }
    }
}

impl Magnets {
    /// A pocket's, into the wall.
    fn depth(&self) -> f64 {
        self.size[2] + self.clearance / 2.0
    }

    /// From the seam face to the pads at a magnet's far edge.
    fn reach(&self) -> f64 {
        self.cover + self.size[1] + self.slack
    }
}

/// One layer of a face's inlay, in the face's frame.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct Art {
    /// Its piece's.
    #[builder(into)]
    pub name: String,
    #[builder(into)]
    pub color: String,
    pub shape: Profile,
    /// Its bottom surface pattern, or none for its panel's lines, turned by
    /// `turn`.
    pub pattern: Option<SurfacePattern>,
    /// Degrees counter-clockwise from outside.
    #[builder(default)]
    pub turn: f64,
}

/// A card box, as a value: its measures, all in millimeters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CardBox {
    /// A sleeved card at its largest: width, length.
    pub sleeve: [f64; 2],
    /// The deck's thickness, with whatever goes in beside it.
    pub stack: f64,
    /// Margins around the deck: width, depth, height.
    pub margin: [f64; 3],
    /// The body's color, by its CSS name.
    pub color: String,
    /// The lid's, or none for the body's.
    pub lid_color: String,
    /// The front's art, the body's part of it: a project's to draw.
    #[serde(skip)]
    #[schemars(skip)]
    pub front: Vec<Art>,
    #[serde(skip)]
    #[schemars(skip)]
    pub back: Vec<Art>,
    #[serde(skip)]
    #[schemars(skip)]
    pub top: Vec<Art>,
    /// The sides, floor and top.
    pub wall_thickness: f64,
    /// The seam's drop from back to front.
    pub seam_drop: f64,
    /// The lid's outside height at the back.
    pub lid_back_height: f64,
    /// On the outside edges; also blunts the mitres' knife edges.
    pub outer_chamfer: f64,
    /// On the inside edges that meet another piece.
    pub ease: f64,
    /// The joint: the mitre's depth.
    pub mitre: f64,
    /// The glue break's depth, under the mitre's inner end.
    pub glue_break: f64,
    /// The chamfer on the end of a panel in a rabbet.
    pub relief: f64,
    /// How deep art is inlaid.
    pub art_depth: f64,
    pub magnets: Magnets,
    /// The seam's keys: their width at the base.
    pub key_width: f64,
    pub key_height: f64,
    /// How far each of a key's flanks leans in.
    pub key_lean: f64,
    /// A key's clearance in the lid.
    pub key_clearance: f64,
}

impl Default for CardBox {
    fn default() -> Self {
        Self {
            sleeve: [66.5, 92.5],
            stack: 40.0,
            margin: [2.0, 0.0, 2.0],
            color: "forestgreen".into(),
            lid_color: String::new(),
            front: Vec::new(),
            back: Vec::new(),
            top: Vec::new(),
            wall_thickness: 2.04,
            seam_drop: 25.0,
            lid_back_height: 14.0,
            outer_chamfer: 0.6,
            ease: 0.24,
            mitre: 1.0,
            glue_break: 0.32,
            relief: 0.24,
            art_depth: 0.6,
            magnets: Magnets::default(),
            key_width: 14.0,
            key_height: 2.5,
            key_lean: 1.25,
            key_clearance: 0.05,
        }
    }
}

/// A counter-clockwise polygon grown by d, its corners mitred.
fn offset_polygon(points: &[P2], d: f64) -> Vec<P2> {
    let moved = |a: P2, b: P2| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let n = dx.hypot(dy);
        ((a.0 + d * dy / n, a.1 - d * dx / n), (dx, dy))
    };
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, p, b) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
            let ((ax, ay), (ux, uy)) = moved(a, p);
            let ((bx, by), (vx, vy)) = moved(p, b);
            let t = ((bx - ax) * vy - (by - ay) * vx) / (ux * vy - uy * vx);
            (ax + t * ux, ay + t * uy)
        })
        .collect()
}

fn rect(cx: f64, cz: f64, w: f64, h: f64) -> [P2; 4] {
    [
        (cx - w / 2.0, cz - h / 2.0),
        (cx + w / 2.0, cz - h / 2.0),
        (cx + w / 2.0, cz + h / 2.0),
        (cx - w / 2.0, cz + h / 2.0),
    ]
}

/// Counter-clockwise, whichever way they were listed.
fn polygon(points: &[P2]) -> Profile {
    let mut points: Vec<DVec2> = points.iter().map(|&(x, y)| dvec2(x, y)).collect();
    let next = points.iter().cycle().skip(1);
    let area: f64 = points.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum();
    if area < 0.0 {
        points.reverse();
    }
    Profile::polygon(&points)
}

/// A magnet's frame: x along the wall, `into` it from its inside face, and
/// `away` from the seam.
struct Frame {
    origin: DVec3,
    x: DVec3,
    into: DVec3,
    away: DVec3,
}

impl CardBox {
    // Its measures

    /// What can't be a box, and why, by the measure to change.
    pub fn check(&self) -> Result<(), Invalid> {
        let wrong = |field: &str, why: &str| {
            Err(Invalid {
                field: field.into(),
                why: why.into(),
            })
        };
        let m = &self.magnets;
        if self.seam_drop <= 0.0 {
            return wrong("seam_drop", "the seam must drop toward the front");
        }
        let top = self.size().z - self.wall_thickness;
        if top - self.seam()[1] < m.reach() + m.glue_gap + 1.0 {
            return wrong(
                "lid_back_height",
                "the lid is too short at the back for its magnets",
            );
        }
        let [key, corner] = self.magnet_span();
        if corner - key < m.size[0] + 2.0 * (m.glue_gap + 1.0) {
            return wrong(
                "sleeve",
                "there's no room for a magnet between the key and the corner",
            );
        }
        if self.ease > 0.5 {
            return wrong("ease", "it reaches under the keys");
        }
        if self.key_width / 2.0 >= self.cavity().y / 2.0 {
            return wrong("key_width", "the sides' keys run off their seam's slope");
        }
        if self.seam()[0] <= self.wall_thickness {
            return wrong("seam_drop", "the seam drops through the floor at the front");
        }
        Ok(())
    }

    /// The panels' thickness, by axis: the front and back hold the magnets.
    pub fn thickness(&self) -> DVec3 {
        let m = &self.magnets;
        DVec3::new(self.wall_thickness, m.depth() + m.skin, self.wall_thickness)
    }

    pub fn cavity(&self) -> DVec3 {
        DVec3::new(self.sleeve[0], self.stack, self.sleeve[1]) + DVec3::from_array(self.margin)
    }

    /// The box, outside.
    pub fn size(&self) -> DVec3 {
        self.cavity() + 2.0 * self.thickness()
    }

    /// The seam's height, at the front and at the back.
    pub fn seam(&self) -> [f64; 2] {
        let back = self.size().z - self.lid_back_height;
        [back - self.seam_drop, back]
    }

    /// What a magnet sits in the middle of, from center: the key's edge, and
    /// the corner.
    fn magnet_span(&self) -> [f64; 2] {
        [
            self.key_width / 2.0 + self.key_clearance,
            self.cavity().x / 2.0,
        ]
    }

    fn lo(&self, axis: usize) -> f64 {
        if axis == 0 { -self.size().x / 2.0 } else { 0.0 }
    }

    fn hi(&self, axis: usize) -> f64 {
        if axis == 0 {
            self.size().x / 2.0
        } else {
            self.size()[axis]
        }
    }

    /// A face's outside, along its axis.
    fn out(&self, face: Face) -> f64 {
        if face.far() {
            self.hi(face.axis())
        } else {
            self.lo(face.axis())
        }
    }

    /// And its inside.
    fn inside(&self, face: Face) -> f64 {
        self.out(face) - face.sign() * self.thickness()[face.axis()]
    }

    // The seam

    /// A key, from the seam: grown by `clearance` all round.
    fn key(&self, clearance: f64) -> [P2; 4] {
        let (half, height, lean) = (self.key_width / 2.0, self.key_height, self.key_lean);
        let flank = lean.hypot(height);
        let foot = half + clearance * flank / height;
        let top = half - lean + clearance * (flank - lean) / height;
        let peak = height + clearance;
        [(foot, 0.0), (top, peak), (-top, peak), (-foot, 0.0)]
    }

    /// What of a wall is below the seam, in (along the wall, z).
    fn below_seam(&self, wall: Face, clearance: f64) -> Vec<P2> {
        let big = 2.0 * self.size().max_element();
        let [front, back] = self.seam();
        let key = self.key(clearance);
        let mut points = vec![(-big, -big), (big, -big)];
        if wall.holds_magnets() {
            let z = if wall == Face::Front { front } else { back };
            points.push((big, z));
            points.extend(key.iter().map(|&(along, up)| (along, z + up)));
            points.push((-big, z));
        } else {
            let thick = self.thickness().y;
            let slope = self.seam_drop / self.cavity().y;
            let mid = self.size().y / 2.0;
            points.extend([(big, back), (self.size().y - thick, back)]);
            points.extend(
                key.iter()
                    .map(|&(along, up)| (mid + along, front + slope * (mid + along - thick) + up)),
            );
            points.extend([(thick, front), (-big, front)]);
        }
        points
    }

    // Magnets

    fn magnet_frames(&self, panel: Panel) -> [Frame; 2] {
        let wall = panel.face;
        let into = wall.outward();
        let away = if panel.above { DVec3::Z } else { -DVec3::Z };
        let z = self.seam()[if wall == Face::Front { 0 } else { 1 }];
        let [key, corner] = self.magnet_span();
        [-1.0, 1.0].map(|side| Frame {
            origin: DVec3::new(side * (key + corner) / 2.0, self.inside(wall), z),
            x: into.cross(away),
            into,
            away,
        })
    }

    // Printing

    /// On the bed, outside down: the front and back side by side, the left
    /// and right behind them, the floor and top behind those. A wall's lid
    /// piece lies `LID_GAP` beyond its body piece.
    fn flat(&self, panel: Panel) -> Placement {
        let size = self.size();
        let (gap, h) = (BED_GAP, size.z + LID_GAP);
        let y1 = h + gap;
        let y2 = y1 + size.y + gap;
        let x1 = size.x + gap;
        let moved = |x, y, z| Placement::moved(DVec3::new(x, y, z));
        let at = match panel.face {
            Face::Front => moved(0.0, h, 0.0) * Placement::turned(DVec3::X, 90.0),
            Face::Back => moved(x1, 0.0, size.y) * Placement::turned(DVec3::X, -90.0),
            Face::Left => moved(h, y1, 0.0) * Placement::turned(DVec3::Y, -90.0),
            Face::Right => moved(h + gap, y1, size.x) * Placement::turned(DVec3::Y, 90.0),
            Face::Floor => moved(0.0, y2, 0.0),
            Face::Top => moved(x1, y2 + size.y, size.z) * Placement::turned(DVec3::X, 180.0),
        };
        at * moved(size.x / 2.0, 0.0, if panel.above { LID_GAP } else { 0.0 })
    }

    /// Monotonic lines: up the box on the front and back, across it on the
    /// top, and along the seam on the sides, turned by `turn` degrees,
    /// counter-clockwise from outside.
    fn lines(&self, face: Face, turn: f64) -> OrcaSettings {
        let along = match face {
            Face::Front | Face::Back => DVec3::Z,
            Face::Top | Face::Floor => DVec3::X,
            Face::Left | Face::Right => {
                DVec3::new(0.0, 1.0, self.seam_drop / self.cavity().y).normalize()
            }
        };
        let (sin, cos) = turn.to_radians().sin_cos();
        let along = along * cos + face.outward().cross(along) * sin;
        let body = Panel { face, above: false };
        let on_bed = self.flat(body).turns(along);
        let angle = on_bed.y.atan2(on_bed.x).to_degrees().rem_euclid(180.0);
        OrcaSettings::builder()
            .bottom_surface_pattern(SurfacePattern::Monotonic)
            .solid_infill_direction((angle * 1e4).round() / 1e4)
            .build()
    }

    /// Concentric on the floor, which no one sees; the rest in lines.
    fn panel_settings(&self, panel: Panel) -> OrcaSettings {
        if panel.face == Face::Floor {
            return OrcaSettings::builder()
                .bottom_surface_pattern(SurfacePattern::Concentric)
                .build();
        }
        self.lines(panel.face, 0.0)
    }

    fn art_settings(&self, face: Face, art: &Art) -> OrcaSettings {
        match art.pattern {
            Some(pattern) => OrcaSettings::builder()
                .bottom_surface_pattern(pattern)
                .build(),
            None => self.lines(face, art.turn),
        }
    }

    /// A panel's art: the body's front's and back's, and the top's.
    fn layers(&self, panel: Panel) -> &[Art] {
        match (panel.face, panel.above) {
            (Face::Front, false) => &self.front,
            (Face::Back, false) => &self.back,
            (Face::Top, _) => &self.top,
            _ => &[],
        }
    }

    /// The corners of what of a panel's outside is flat, with the whole of
    /// the wall behind it, in its art's frame: inside its chamfers, and
    /// under its magnets' pockets. Art within it has nothing to be trimmed
    /// by.
    fn flat_of(&self, panel: Panel) -> [DVec2; 2] {
        let (size, edge) = (self.size(), self.outer_chamfer);
        let half = size.x / 2.0 - edge;
        if panel.face == Face::Top {
            let deep = size.y / 2.0 - edge;
            return [dvec2(-half, -deep), dvec2(half, deep)];
        }
        let seam = self.seam()[usize::from(panel.face == Face::Back)];
        let pockets = self.magnets.reach() + self.magnets.glue_gap;
        [dvec2(-half, edge), dvec2(half, seam - pockets)]
    }

    /// A face's art's frame, as it reads from outside.
    fn art_plane(&self, face: Face) -> Plane {
        let size = self.size();
        match face {
            Face::Back => Plane {
                origin: size.y * DVec3::Y,
                x: -DVec3::X,
                y: DVec3::Z,
            },
            Face::Top => Plane {
                origin: DVec3::new(0.0, size.y / 2.0, size.z),
                ..Plane::XY
            },
            _ => Plane {
                origin: DVec3::ZERO,
                x: DVec3::X,
                y: DVec3::Z,
            },
        }
    }

    // Pieces

    /// A panel's group in a CAD program: the lid or the body, and in that,
    /// its own, if it has art or magnets.
    fn parent(&self, panel: Panel) -> String {
        let group = if panel.is_lid() { "lid" } else { "body" };
        if panel.face.holds_magnets() || !self.layers(panel).is_empty() {
            format!("{group}/{}", panel.name())
        } else {
            group.to_string()
        }
    }

    /// Every panel as it is in the box.
    pub fn shells(&self, draw: &Draw) -> Result<Vec<(Panel, Solid)>, Failed> {
        let mut drawing = Drawing::new(self, draw);
        Panel::all()
            .into_iter()
            .map(|panel| Ok((panel, drawing.shell(panel)?)))
            .collect()
    }

    fn laid(&self, draw: &Draw, lid: bool) -> Result<Vec<Piece>, Failed> {
        let mut drawing = Drawing::new(self, draw);
        let mut pieces = Vec::new();
        for panel in Panel::all().into_iter().filter(|p| p.is_lid() == lid) {
            let color = if lid && !self.lid_color.is_empty() {
                &self.lid_color
            } else {
                &self.color
            };
            let piece = Piece::builder()
                .solid(drawing.panel(panel)?)
                .name(format!("{} panel", panel.name()))
                .color(color)
                .orca_object(panel.name())
                .parent(self.parent(panel))
                .place(self.flat(panel))
                .settings(self.panel_settings(panel))
                .build();
            pieces.push(piece);
        }
        // Each layer of art a piece, laid with its panel.
        for panel in Panel::all().into_iter().filter(|p| p.is_lid() == lid) {
            let inlays = drawing.inlays(panel)?;
            for (art, solid) in self.layers(panel).iter().zip(inlays) {
                let piece = Piece::builder()
                    .solid(solid)
                    .name(&art.name)
                    .color(&art.color)
                    .orca_object(panel.name())
                    .parent(self.parent(panel))
                    .place(self.flat(panel))
                    .settings(self.art_settings(panel.face, art))
                    .several(true)
                    .build();
                pieces.push(piece);
            }
        }
        Ok(pieces)
    }

    /// The body's panels, on the bed, with the front's and back's art.
    pub fn body(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        self.laid(draw, false)
    }

    /// The lid's, with the top's.
    pub fn lid(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        self.laid(draw, true)
    }

    /// Every panel, with its art.
    pub fn panels(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let mut pieces = self.body(draw)?;
        pieces.extend(self.lid(draw)?);
        Ok(pieces)
    }

    /// The box closed: its panels, their art, and the magnets.
    pub fn closed(&self, draw: &Draw, panels: &[Piece]) -> Result<Vec<Piece>, Failed> {
        let drawing = Drawing::new(self, draw);
        let [length, height, thick] = self.magnets.size;
        let mut pieces = panels.to_vec();
        for panel in Panel::all() {
            if !panel.face.holds_magnets() {
                continue;
            }
            // Against its cover.
            let magnet = rect(0.0, self.magnets.cover + height / 2.0, length, height);
            for (frame, side) in self.magnet_frames(panel).iter().zip(["left", "right"]) {
                let piece = Piece::builder()
                    .solid(drawing.in_wall(frame, &magnet, 0.0, thick)?)
                    .name(format!("{} magnet, {side}", panel.name()))
                    .color("silver")
                    .parent(self.parent(panel))
                    .build();
                pieces.push(piece);
            }
        }
        Ok(pieces)
    }

    // Tests

    /// This box with another fit.
    fn fit(&self, key_clearance: f64, crush: f64) -> CardBox {
        CardBox {
            key_clearance,
            magnets: Magnets {
                crush,
                ..self.magnets.clone()
            },
            ..self.clone()
        }
    }

    /// A coupon of the front wall across the seam, body and lid, at each of
    /// three fits. Notches count its place. It lies with its seam face to
    /// the front of the bed, away from the slicer's seams.
    pub fn seam_test(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let (z, t) = (self.seam()[0], self.thickness().y);
        let (reach, height) = (SEAM_REACH, SEAM_HEIGHT);
        let stub = self.key_height + 1.0;
        let width = reach[1] - reach[0];
        let mut coupons = Vec::new();
        for (i, (key_clearance, crush)) in SEAM_FITS.into_iter().enumerate() {
            let fit = self.fit(key_clearance, crush);
            let mut drawing = Drawing::new(&fit, draw);
            for lid in [false, true] {
                let side = if lid { 1.0 } else { -1.0 };
                let (a, b) = (z - side * stub, z + side * height);
                let within = drawing.block(
                    DVec3::new(reach[0], -1.0, a.min(b)),
                    DVec3::new(reach[1], t + 1.0, a.max(b)),
                )?;
                let notches = (0..=i)
                    .map(|n| {
                        let at = dvec2(reach[0], z + side * (4.0 + 3.5 * n as f64));
                        drawing.through(DVec3::ZERO, &Profile::circle(at, 1.0), t + 1.0)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let panel = Panel {
                    face: Face::Front,
                    above: lid,
                };
                let coupon = drawing.shell(panel)?.common(&within)?.cut_all(&notches)?;
                // The lid's seam face is its bottom, so it's turned about.
                let at = if lid {
                    Placement::moved(DVec3::new(reach[1], 2.0 * stub + height + BED_GAP - z, 0.0))
                        * Placement::turned(DVec3::Z, 180.0)
                } else {
                    Placement::moved(DVec3::new(-reach[0], z + stub, 0.0))
                };
                let along = Placement::moved(i as f64 * (width + BED_GAP) * DVec3::X);
                coupons.push(coupon.placed(&(along * at * Placement::turned(DVec3::X, 90.0)))?);
            }
        }
        let piece = Piece::builder()
            .solid(draw.fuse(&coupons)?)
            .name("seam test")
            .color(&self.color)
            .several(true)
            .build();
        Ok(vec![piece])
    }

    /// A strip with a magnet pocket at each of three crushes, notches
    /// counting each one's place. It lies outside down, its seam face to the
    /// front of the bed.
    pub fn magnet_test(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let (m, t, rim) = (&self.magnets, self.thickness().y, MAGNET_RIM);
        let pitch = m.size[0] + 2.0 * m.glue_gap + rim;
        let depth = m.reach() + m.glue_gap + rim;
        let count = MAGNET_CRUSHES.len() as f64;
        let mut tools = Vec::new();
        for (i, crush) in MAGNET_CRUSHES.into_iter().enumerate() {
            let fit = self.fit(self.key_clearance, crush);
            let drawing = Drawing::new(&fit, draw);
            // The pocket's frame is the strip's: its inside face at y = 0.
            let origin = i as f64 * pitch * DVec3::X;
            let frame = Frame {
                origin,
                x: DVec3::X,
                into: DVec3::Y,
                away: DVec3::Z,
            };
            tools.push(drawing.pocket(&frame)?);
            for k in 0..=i {
                let at = dvec2((k as f64 - i as f64 / 2.0) * 3.5, depth);
                tools.push(drawing.through(origin, &Profile::circle(at, 1.0), t + 1.0)?);
            }
        }
        let strip = Drawing::new(self, draw)
            .block(
                DVec3::new(-pitch / 2.0 - rim / 2.0, 0.0, 0.0),
                DVec3::new((count - 0.5) * pitch + rim / 2.0, t, depth),
            )?
            .cut_all(&tools)?;
        // Its inside face up.
        let at = Placement::moved(DVec3::new(rim + m.size[0] / 2.0 + m.glue_gap, 0.0, t))
            * Placement::turned(DVec3::X, -90.0);
        let piece = Piece::builder()
            .solid(strip.placed(&at)?)
            .name("magnet test")
            .color(&self.color)
            .build();
        Ok(vec![piece])
    }
}

/// Something of a box's as an object to print, with how these print.
pub fn to_print(name: &str, description: &str, draw: Box<DrawFn>) -> Object {
    let settings = OrcaSettings::builder()
        // The joints fit at 0.08 mm layers over a 0.2 mm first one, as test
        // coupons found; at 0.2 mm the mitres' steps stand proud and lever
        // the joints out of square. Every thickness in the panels ends on
        // one of those layers, so its face falls midway between Orca's
        // slicing planes.
        .layer_height(0.08)
        .initial_layer_print_height(0.2)
        // Prints the magnets' covers as one line; classic walls silently
        // leave them out.
        .wall_generator(WallGenerator::Arachne)
        // The wall surfaces are set up to match the panels.
        .align_infill_direction_to_model(true)
        .build();
    let tuning = |name: &str, value: &str, why: &str| Tuning {
        name: name.into(),
        value: value.into(),
        why: why.into(),
    };
    Object {
        name: name.into(),
        description: description.into(),
        draw,
        count: 1,
        settings,
        tuning: vec![
            tuning(
                "process",
                "0.08 High Quality",
                "The layers the joints fit at.",
            ),
            tuning(
                "initial_layer_infill_speed",
                "30",
                "A guess at why the panels lift off the bed: the preset fills the first layer \
                 at 105 mm/s, and Snapmaker suggests no more than 50. Untested.",
            ),
            tuning(
                "slow_down_layers",
                "5",
                "The preset goes straight to full speed on the second layer, 0.28 mm up: ease \
                 into it instead. Untested.",
            ),
            tuning(
                "each filament's cooling",
                "no cooling for the first 6 layers; full fan speed at layer 15; auxiliary part \
                 cooling fan 0%",
                "Both fans come on in full on the second layer, which may be what lifts the \
                 panels' corners. Untested.",
            ),
        ],
        // So only slivers are looked for.
        skip_audit: vec![Skip::any_sharp(
            "Sharp on purpose: the seam, which closes flush outside; the magnets' pockets, \
             which they fill; and the mitres' ends at the box's corners.",
        )],
    }
}

/// One drawing of a box's panels, which keeps what several are cut from.
struct Drawing<'a> {
    of: &'a CardBox,
    draw: &'a Draw,
    outer: Option<Solid>,
    blanks: HashMap<Face, Solid>,
}

impl<'a> Drawing<'a> {
    fn new(of: &'a CardBox, draw: &'a Draw) -> Self {
        Self {
            of,
            draw,
            outer: None,
            blanks: HashMap::new(),
        }
    }

    /// Corner to corner.
    fn block(&self, lo: DVec3, hi: DVec3) -> Result<Solid, Failed> {
        let plane = Plane {
            origin: lo.z * DVec3::Z,
            ..Plane::XY
        };
        let base = polygon(&[(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)]);
        self.draw.extrude(&base.on(plane), hi.z - lo.z)
    }

    // The panels, as regions of the box

    /// The box, solid, with its outside chamfers.
    fn outer(&mut self) -> Result<Solid, Failed> {
        if let Some(solid) = &self.outer {
            return Ok(solid.clone());
        }
        let size = self.of.size();
        let lo = DVec3::new(-size.x / 2.0, 0.0, 0.0);
        let solid = self
            .block(lo, lo + size)?
            .chamfer(self.of.outer_chamfer, |_| true)?;
        self.outer = Some(solid.clone());
        Ok(solid)
    }

    /// A cut along the edge panels a and b share: points in (depth below a's
    /// outside face, depth below b's), extruded the edge's length.
    fn edge(&self, a: Face, b: Face, points: &[P2]) -> Result<Solid, Failed> {
        let size = self.of.size();
        let (ea, eb) = (-a.outward(), -b.outward());
        let along = ea.cross(eb);
        let length = size.max_element();
        let mut origin = DVec3::new(0.0, size.y / 2.0, size.z / 2.0);
        origin[a.axis()] = self.of.out(a);
        origin[b.axis()] = self.of.out(b);
        let plane = Plane {
            origin: origin - length * along,
            x: ea,
            y: eb,
        };
        self.draw.extrude(&polygon(points).on(plane), 2.0 * length)
    }

    /// All of the box that's this panel's: its face's slab, less what each
    /// joint gives its neighbor.
    fn region(&self, face: Face) -> Result<Solid, Failed> {
        let of = self.of;
        let axis = face.axis();
        let thick = of.thickness()[axis];
        let mut lo = DVec3::from_array(std::array::from_fn(|k| of.lo(k)));
        let mut hi = DVec3::from_array(std::array::from_fn(|k| of.hi(k)));
        if face.far() {
            lo[axis] = hi[axis] - thick;
        } else {
            hi[axis] = lo[axis] + thick;
        }
        let big = 2.0 * of.size().max_element();
        let (mitre, ease, relief) = (of.mitre, of.ease, of.relief);
        let mut cuts = Vec::new();
        for other in Face::ALL {
            if other.axis() == axis {
                continue;
            }
            if axis > other.axis() {
                // This one ends square in the other's rabbet: it keeps what
                // is inside the mitre, to its relieved end.
                let points = [
                    (-1.0, -1.0),
                    (mitre, mitre),
                    (thick - relief, mitre),
                    (thick, mitre + relief),
                    (big, mitre + relief),
                    (big, -1.0),
                ];
                cuts.push(self.edge(face, other, &points)?);
            } else {
                // The other ends in this one's: it gives up the mitre, the
                // glue break and the rabbet, eased at its top.
                let rabbet = of.thickness()[other.axis()];
                let trough = mitre - of.glue_break;
                let points = [
                    (-1.0, -1.0),
                    (trough, trough),
                    (mitre, trough),
                    (mitre, mitre),
                    (rabbet, mitre),
                    (rabbet, thick - ease),
                    (rabbet + ease, thick),
                    (rabbet + ease, big),
                    (-1.0, big),
                ];
                cuts.push(self.edge(other, face, &points)?);
            }
        }
        self.block(lo, hi)?.cut_all(&cuts)
    }

    /// A panel's region of the box, with its chamfers.
    fn blank(&mut self, face: Face) -> Result<Solid, Failed> {
        if let Some(solid) = self.blanks.get(&face) {
            return Ok(solid.clone());
        }
        let solid = self.region(face)?.common(&self.outer()?)?;
        self.blanks.insert(face, solid.clone());
        Ok(solid)
    }

    /// Below the seam, keys grown by `clearance`, through the wall, flaring
    /// from `ease` short of the inside face: a ruled loft.
    fn split(&self, wall: Face, flare: f64, clearance: f64) -> Result<Solid, Failed> {
        let of = self.of;
        let inward = -wall.sign();
        let (out, inside, over) = (of.out(wall), of.inside(wall), 0.5);
        let outline = of.below_seam(wall, clearance);
        let flared = offset_polygon(&outline, flare * (of.ease + over));
        let sections = [
            (&outline, out - inward),
            (&outline, inside - inward * of.ease),
            (&flared, inside + inward * over),
        ];
        // Each in (along the wall, z), at its depth through it.
        let across = if wall.holds_magnets() {
            DVec3::X
        } else {
            DVec3::Y
        };
        let through = DVec3::AXES[wall.axis()];
        let sections = sections.map(|(points, depth)| {
            let plane = Plane {
                origin: depth * through,
                x: across,
                y: DVec3::Z,
            };
            polygon(points).on(plane)
        });
        self.draw.loft(&sections)
    }

    /// Points in a frame's (x, away), drawn `from` in front of the inside
    /// face, to `depth` into the wall.
    fn in_wall(
        &self,
        frame: &Frame,
        points: &[P2],
        from: f64,
        depth: f64,
    ) -> Result<Solid, Failed> {
        // Its x and away make a plane that faces out of the wall: so back.
        let plane = Plane {
            origin: frame.origin - from * frame.into,
            x: frame.x,
            y: frame.away,
        };
        self.draw
            .extrude(&polygon(points).on(plane), -(depth + from))
    }

    /// A profile in (x, z) about `origin`, through a wall there and `reach`
    /// beyond it either way.
    fn through(&self, origin: DVec3, profile: &Profile, reach: f64) -> Result<Solid, Failed> {
        let plane = Plane {
            origin: origin - reach * DVec3::Y,
            x: DVec3::X,
            y: DVec3::Z,
        };
        self.draw.extrude(&profile.clone().on(plane), -2.0 * reach)
    }

    /// A magnet's pocket in a frame: its room, less its crush ribs and stop
    /// pads, with the notch through its cover. One solid: cut apart, the
    /// notch's face lies on the room's, which a kernel may not manage.
    fn pocket(&self, frame: &Frame) -> Result<Solid, Failed> {
        let m = &self.of.magnets;
        let half = m.size[0] / 2.0 + m.glue_gap;
        let far = m.reach() + m.glue_gap;
        let over = 0.5;
        let mut tools = Vec::new();
        for share in [0.25, 0.75] {
            let zc = m.cover + share * m.size[1];
            for side in [-1.0, 1.0] {
                let tip = half - m.glue_gap - m.crush;
                let rib = [
                    (half + 1.0, zc - m.rib_width / 2.0),
                    (half + 1.0, zc + m.rib_width / 2.0),
                    (half, zc + m.rib_width / 2.0),
                    (tip, zc + m.rib_tip_width / 2.0),
                    (tip, zc - m.rib_tip_width / 2.0),
                    (half, zc - m.rib_width / 2.0),
                ]
                .map(|(x, z)| (side * x, z));
                tools.push(self.in_wall(frame, &rib, over + 1.0, m.depth() + 1.0)?);
            }
        }
        for side in [-1.0, 1.0] {
            let pad = rect(side * m.size[0] / 4.0, far, 2.0, 2.0 * m.glue_gap);
            tools.push(self.in_wall(frame, &pad, over + 1.0, m.depth() + 1.0)?);
        }
        let room = rect(0.0, (m.cover + far) / 2.0, 2.0 * half, far - m.cover);
        let room = self
            .in_wall(frame, &room, over, m.depth())?
            .cut_all(&tools)?;
        let notch = rect(0.0, (m.cover - 1.0) / 2.0, 2.0 * half, m.cover + 1.0);
        let notch = self.in_wall(frame, &notch, over, self.of.ease)?;
        room.fuse(&notch)
    }

    /// A panel as it is in the box.
    fn shell(&mut self, panel: Panel) -> Result<Solid, Failed> {
        let wall = panel.face;
        if matches!(wall, Face::Floor | Face::Top) {
            return self.blank(wall);
        }
        let blank = self.blank(wall)?;
        let mut piece = if panel.above {
            blank.cut(&self.split(wall, 1.0, self.of.key_clearance)?)?
        } else {
            blank.common(&self.split(wall, -1.0, 0.0)?)?
        };
        if wall.holds_magnets() {
            for frame in self.of.magnet_frames(panel) {
                piece = piece.cut(&self.pocket(&frame)?)?;
            }
        }
        Ok(piece)
    }

    /// Drawn into its panel's face, `art_depth` deep, and out past it.
    fn sunk(&self, face: Face, shape: &Profile) -> Result<Solid, Failed> {
        let (plane, over) = (self.of.art_plane(face), 0.5);
        let plane = Plane {
            origin: plane.origin + over * plane.normal(),
            ..plane
        };
        self.draw
            .extrude(&shape.clone().on(plane), -(self.of.art_depth + over))
    }

    /// A panel's art, a solid a layer, less the layers after it, trimmed to
    /// the panel.
    fn inlays(&mut self, panel: Panel) -> Result<Vec<Solid>, Failed> {
        let layers = self.of.layers(panel);
        let flat = self.of.flat_of(panel);
        let mut inlays = Vec::new();
        for (i, art) in layers.iter().enumerate() {
            let mut shape = art.shape.clone();
            for over in &layers[i + 1..] {
                shape = shape.difference(&over.shape)?;
            }
            let shell = self.shell(panel)?;
            let [lo, hi] = shape.bounds();
            let inlay = if lo.cmpge(flat[0]).all() && hi.cmple(flat[1]).all() {
                // Nothing to trim: drawn in from the face.
                let plane = self.of.art_plane(panel.face);
                self.draw.extrude(&shape.on(plane), -self.of.art_depth)?
            } else {
                self.sunk(panel.face, &shape)?.common(&shell)?
            };
            inlays.push(inlay);
        }
        Ok(inlays)
    }

    /// A panel as it is in the box, its art cut from it.
    fn panel(&mut self, panel: Panel) -> Result<Solid, Failed> {
        let shell = self.shell(panel)?;
        let Some((first, rest)) = self.of.layers(panel).split_first() else {
            return Ok(shell);
        };
        let mut all = first.shape.clone();
        for art in rest {
            all = all.union(&art.shape)?;
        }
        shell.cut(&self.sunk(panel.face, &all)?)
    }
}
