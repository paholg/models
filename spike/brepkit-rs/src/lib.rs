//! The card box's panels (python/designs/card_box.py, less its art), drawn
//! with brepkit's crates. A spike: it follows the Python step for step, under
//! the same names, as ../brepkit/cardbox.mjs does from JavaScript.

use std::collections::HashMap;
use std::error::Error;

use brepkit_math::mat::Mat4;
use brepkit_math::tolerance::Tolerance;
use brepkit_math::vec::{Point3, Vec3};
use brepkit_operations::boolean::{BooleanOp, boolean};
use brepkit_operations::chamfer::chamfer;
use brepkit_operations::extrude::extrude;
use brepkit_operations::loft::loft;
use brepkit_operations::transform::transform_solid;
use brepkit_topology::builder::{make_face_from_wire, make_polygon_wire};
use brepkit_topology::explorer::solid_edges;
use brepkit_topology::{FaceId, SolidId, Topology};
use serde::Deserialize;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
type P2 = (f64, f64);
type V3 = [f64; 3];

pub const FACES: [&str; 6] = ["left", "right", "front", "back", "floor", "top"];
pub const WALLS: [&str; 4] = ["front", "back", "left", "right"];
pub const PANELS: [&str; 10] = [
    "front",
    "back",
    "left",
    "right",
    "lid front",
    "lid back",
    "lid left",
    "lid right",
    "floor",
    "top",
];

fn axis(face: &str) -> usize {
    match face {
        "left" | "right" => 0,
        "front" | "back" => 1,
        _ => 2,
    }
}

fn far(face: &str) -> bool {
    matches!(face, "right" | "back" | "top")
}

fn sign(face: &str) -> f64 {
    if far(face) { 1.0 } else { -1.0 }
}

fn outward(face: &str) -> V3 {
    let mut v = [0.0; 3];
    v[axis(face)] = sign(face);
    v
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn neg(a: V3) -> V3 {
    a.map(|v| -v)
}

fn max(v: V3) -> f64 {
    v.into_iter().fold(f64::MIN, f64::max)
}

/// Bar magnets in the seam, and the pockets they're glued into.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Magnets {
    pub size: V3,
    pub clearance: f64,
    pub slack: f64,
    pub glue_gap: f64,
    pub crush: f64,
    pub rib_width: f64,
    pub rib_tip_width: f64,
    pub skin: f64,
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
    fn depth(&self) -> f64 {
        self.size[2] + self.clearance / 2.0
    }

    fn reach(&self) -> f64 {
        self.cover + self.size[1] + self.slack
    }
}

/// A card box's measures: what a form would ask for.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Args {
    pub sleeve: [f64; 2],
    pub stack: f64,
    pub margin: V3,
    pub wall_thickness: f64,
    pub seam_drop: f64,
    pub lid_back_height: f64,
    pub outer_chamfer: f64,
    pub ease: f64,
    pub mitre: f64,
    pub glue_break: f64,
    pub relief: f64,
    pub magnets: Magnets,
    pub key_width: f64,
    pub key_height: f64,
    pub key_lean: f64,
    pub key_clearance: f64,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            sleeve: [66.5, 92.5],
            stack: 40.0,
            margin: [2.0, 0.0, 2.0],
            wall_thickness: 2.04,
            seam_drop: 25.0,
            lid_back_height: 14.0,
            outer_chamfer: 0.6,
            ease: 0.24,
            mitre: 1.0,
            glue_break: 0.32,
            relief: 0.24,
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

fn rect(cx: f64, cz: f64, w: f64, h: f64) -> Vec<P2> {
    vec![
        (cx - w / 2.0, cz - h / 2.0),
        (cx + w / 2.0, cz - h / 2.0),
        (cx + w / 2.0, cz + h / 2.0),
        (cx - w / 2.0, cz + h / 2.0),
    ]
}

/// A magnet's frame: (x along the wall, y into it from its inside face, z
/// away from the seam), in space.
struct Frame {
    origin: V3,
    x: V3,
    into: V3,
    away: V3,
}

impl Frame {
    fn at(&self, p: V3) -> V3 {
        std::array::from_fn(|k| {
            self.origin[k] + p[0] * self.x[k] + p[1] * self.into[k] + p[2] * self.away[k]
        })
    }
}

pub struct CardBox {
    pub a: Args,
    pub topo: Topology,
    pub thickness: V3,
    pub cavity: V3,
    pub size: V3,
    pub seam: [f64; 2],
    magnet_span: [f64; 2],
    cache: HashMap<String, SolidId>,
}

impl CardBox {
    /// Or what's wrong with these measures: the Python's assertions.
    pub fn new(a: Args) -> std::result::Result<Self, &'static str> {
        let m = &a.magnets;
        let thickness = [a.wall_thickness, m.depth() + m.skin, a.wall_thickness];
        let cavity = [
            a.sleeve[0] + a.margin[0],
            a.stack + a.margin[1],
            a.sleeve[1] + a.margin[2],
        ];
        let size: V3 = std::array::from_fn(|i| cavity[i] + 2.0 * thickness[i]);
        let back = size[2] - a.lid_back_height;
        let seam = [back - a.seam_drop, back];
        let magnet_span = [a.key_width / 2.0 + a.key_clearance, cavity[0] / 2.0];
        let this = Self {
            topo: Topology::new(),
            thickness,
            cavity,
            size,
            seam,
            magnet_span,
            cache: HashMap::new(),
            a,
        };
        let (a, m) = (&this.a, &this.a.magnets);
        if size[2] - a.wall_thickness - seam[1] < m.reach() + m.glue_gap + 1.0 {
            return Err("lid too short at the back for its magnets");
        }
        if magnet_span[1] - magnet_span[0] < m.size[0] + 2.0 * (m.glue_gap + 1.0) {
            return Err("no room for a magnet between the key and the corner");
        }
        if a.ease > 0.5 {
            return Err("ease reaches under the keys");
        }
        if this.key(0.0)[0].0 >= cavity[1] / 2.0 {
            return Err("the sides' keys run off their seam's slope");
        }
        if a.seam_drop <= 0.0 {
            // The Python divides by zero here: the sides' seam has no slope
            // for its corners to turn through.
            return Err("the seam must drop toward the front");
        }
        Ok(this)
    }

    fn lo(&self, axis: usize) -> f64 {
        if axis == 0 { -self.size[0] / 2.0 } else { 0.0 }
    }

    fn hi(&self, axis: usize) -> f64 {
        if axis == 0 { self.size[0] / 2.0 } else { self.size[axis] }
    }

    fn out(&self, face: &str) -> f64 {
        if far(face) { self.hi(axis(face)) } else { self.lo(axis(face)) }
    }

    fn inside(&self, face: &str) -> f64 {
        self.out(face) - sign(face) * self.thickness[axis(face)]
    }

    // Drawing

    /// Corner to corner.
    fn block(&mut self, lo: V3, hi: V3) -> Result<SolidId> {
        let solid = brepkit_operations::primitives::make_box(
            &mut self.topo,
            hi[0] - lo[0],
            hi[1] - lo[1],
            hi[2] - lo[2],
        )?;
        transform_solid(&mut self.topo, solid, &Mat4::translation(lo[0], lo[1], lo[2]))?;
        Ok(solid)
    }

    fn polygon(&mut self, points: &[V3]) -> Result<FaceId> {
        let points: Vec<Point3> = points.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect();
        let wire = make_polygon_wire(&mut self.topo, &points, Tolerance::new().linear)?;
        Ok(make_face_from_wire(&mut self.topo, wire)?)
    }

    fn prism(&mut self, points: &[V3], dir: V3, depth: f64) -> Result<SolidId> {
        let face = self.polygon(points)?;
        Ok(extrude(&mut self.topo, face, Vec3::new(dir[0], dir[1], dir[2]), depth)?)
    }

    fn cut(&mut self, a: SolidId, b: SolidId) -> Result<SolidId> {
        Ok(boolean(&mut self.topo, BooleanOp::Cut, a, b)?)
    }

    fn common(&mut self, a: SolidId, b: SolidId) -> Result<SolidId> {
        Ok(boolean(&mut self.topo, BooleanOp::Intersect, a, b)?)
    }

    fn cut_all(&mut self, solid: SolidId, tools: &[SolidId]) -> Result<SolidId> {
        tools.iter().try_fold(solid, |a, &b| self.cut(a, b))
    }

    // The panels, as regions of the box

    fn outer(&mut self) -> Result<SolidId> {
        if let Some(&s) = self.cache.get("outer") {
            return Ok(s);
        }
        let [bx, by, bz] = self.size;
        let solid = self.block([-bx / 2.0, 0.0, 0.0], [bx / 2.0, by, bz])?;
        let edges = solid_edges(&self.topo, solid)?;
        let solid = chamfer(&mut self.topo, solid, &edges, self.a.outer_chamfer)?;
        self.cache.insert("outer".into(), solid);
        Ok(solid)
    }

    /// A cut along the edge panels a and b share: points in (depth below a's
    /// outside face, depth below b's), extruded the edge's length.
    fn edge(&mut self, a: &str, b: &str, points: &[P2]) -> Result<SolidId> {
        let (ea, eb) = (neg(outward(a)), neg(outward(b)));
        let along = cross(ea, eb);
        let length = max(self.size);
        let mut origin = [0.0, self.size[1] / 2.0, self.size[2] / 2.0];
        origin[axis(a)] = self.out(a);
        origin[axis(b)] = self.out(b);
        let points: Vec<V3> = points
            .iter()
            .map(|&(p, q)| std::array::from_fn(|k| origin[k] + p * ea[k] + q * eb[k] - length * along[k]))
            .collect();
        self.prism(&points, along, 2.0 * length)
    }

    /// All of the box that's this panel's: its face's slab, less what each
    /// joint gives its neighbor.
    fn region(&mut self, face: &str) -> Result<SolidId> {
        let ax = axis(face);
        let thick = self.thickness[ax];
        let mut lo: V3 = std::array::from_fn(|k| self.lo(k));
        let mut hi: V3 = std::array::from_fn(|k| self.hi(k));
        if far(face) {
            lo[ax] = hi[ax] - thick;
        } else {
            hi[ax] = lo[ax] + thick;
        }
        let big = 2.0 * max(self.size);
        let (mitre, ease, relief) = (self.a.mitre, self.a.ease, self.a.relief);
        let mut cuts = Vec::new();
        for other in FACES {
            let other_axis = axis(other);
            if other_axis == ax {
                continue;
            }
            if ax > other_axis {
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
                let rabbet = self.thickness[other_axis];
                let trough = mitre - self.a.glue_break;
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
        let slab = self.block(lo, hi)?;
        self.cut_all(slab, &cuts)
    }

    /// A panel's region of the box, with its chamfers.
    fn blank(&mut self, face: &str) -> Result<SolidId> {
        let name = format!("blank {face}");
        if let Some(&s) = self.cache.get(&name) {
            return Ok(s);
        }
        let (region, outer) = (self.region(face)?, self.outer()?);
        let solid = self.common(region, outer)?;
        self.cache.insert(name, solid);
        Ok(solid)
    }

    // The seam

    fn key(&self, clearance: f64) -> [P2; 4] {
        let (half, height, lean) = (self.a.key_width / 2.0, self.a.key_height, self.a.key_lean);
        let flank = lean.hypot(height);
        let foot = half + clearance * flank / height;
        let top = half - lean + clearance * (flank - lean) / height;
        let peak = height + clearance + 0.0; // tweak
        [(foot, 0.0), (top, peak), (-top, peak), (-foot, 0.0)]
    }

    fn below_seam(&self, wall: &str, clearance: f64) -> Vec<P2> {
        let big = 2.0 * max(self.size);
        let [front, back] = self.seam;
        let key = self.key(clearance);
        let mut points = vec![(-big, -big), (big, -big)];
        if axis(wall) == 1 {
            let z = if wall == "front" { front } else { back };
            points.push((big, z));
            points.extend(key.iter().map(|&(along, up)| (along, z + up)));
            points.push((-big, z));
        } else {
            let thick = self.thickness[1];
            let slope = self.a.seam_drop / self.cavity[1];
            let mid = self.size[1] / 2.0;
            points.extend([(big, back), (self.size[1] - thick, back)]);
            points.extend(
                key.iter()
                    .map(|&(along, up)| (mid + along, front + slope * (mid + along - thick) + up)),
            );
            points.extend([(thick, front), (-big, front)]);
        }
        points
    }

    /// Below the seam, keys grown by `clearance`, through the wall, flaring
    /// from `ease` short of the inside face: a ruled loft.
    fn split(&mut self, wall: &str, flare: f64, clearance: f64) -> Result<SolidId> {
        let inward = -sign(wall);
        let (out, inside, over) = (self.out(wall), self.inside(wall), 0.5);
        let outline = self.below_seam(wall, clearance);
        let flared = offset_polygon(&outline, flare * (self.a.ease + over));
        let sections = [
            (&outline, out - inward),
            (&outline, inside - inward * self.a.ease),
            (&flared, inside + inward * over),
        ];
        let across = axis(wall) == 1;
        let mut faces = Vec::new();
        for (points, n) in sections {
            let points: Vec<V3> = points
                .iter()
                .map(|&(u, z)| if across { [u, n, z] } else { [n, u, z] })
                .collect();
            faces.push(self.polygon(&points)?);
        }
        Ok(loft(&mut self.topo, &faces)?)
    }

    // Magnets

    fn magnet_frames(&self, wall: &str, lid: bool) -> [Frame; 2] {
        let into = outward(wall);
        let away = [0.0, 0.0, if lid { 1.0 } else { -1.0 }];
        let z = self.seam[if wall == "front" { 0 } else { 1 }];
        [-1.0, 1.0].map(|sx| Frame {
            origin: [
                sx * (self.magnet_span[0] + self.magnet_span[1]) / 2.0,
                self.inside(wall),
                z,
            ],
            x: cross(into, away),
            into,
            away,
        })
    }

    /// Points in a frame's (x, z), drawn `from` in front of the inside face,
    /// to `depth` into the wall.
    fn into_wall(&mut self, frame: &Frame, points: &[P2], from: f64, depth: f64) -> Result<SolidId> {
        let points: Vec<V3> = points.iter().map(|&(x, z)| frame.at([x, -from, z])).collect();
        self.prism(&points, frame.into, depth + from)
    }

    /// A magnet's pocket in a frame: its room, less its crush ribs and stop
    /// pads, fused with the notch through its cover, as the Python has it.
    /// Cut from the wall one after the other instead, the notch's face on the
    /// room's sends the kernel to its mesh booleans in some boxes, which
    /// return invalid solids: `SPLIT_POCKET=1` shows it.
    fn pocket(&mut self, frame: &Frame) -> Result<Vec<SolidId>> {
        let m = self.a.magnets.clone();
        let half = m.size[0] / 2.0 + m.glue_gap;
        let far = m.reach() + m.glue_gap;
        let over = 0.5;
        let mut tools = Vec::new();
        for f in [0.25, 0.75] {
            let zc = m.cover + f * m.size[1];
            for sx in [-1.0, 1.0] {
                let tip = half - m.glue_gap - m.crush;
                let rib = [
                    (half + 1.0, zc - m.rib_width / 2.0),
                    (half + 1.0, zc + m.rib_width / 2.0),
                    (half, zc + m.rib_width / 2.0),
                    (tip, zc + m.rib_tip_width / 2.0),
                    (tip, zc - m.rib_tip_width / 2.0),
                    (half, zc - m.rib_width / 2.0),
                ]
                .map(|(x, z)| (sx * x, z));
                tools.push(self.into_wall(frame, &rib, over + 1.0, m.depth() + 1.0)?);
            }
        }
        for sx in [-1.0, 1.0] {
            let pad = rect(sx * m.size[0] / 4.0, far, 2.0, 2.0 * m.glue_gap);
            tools.push(self.into_wall(frame, &pad, over + 1.0, m.depth() + 1.0)?);
        }
        let room = rect(0.0, (m.cover + far) / 2.0, 2.0 * half, far - m.cover);
        let room = self.into_wall(frame, &room, over, m.depth())?;
        let room = self.cut_all(room, &tools)?;
        let notch = rect(0.0, (m.cover - 1.0) / 2.0, 2.0 * half, m.cover + 1.0);
        let notch = self.into_wall(frame, &notch, over, self.a.ease)?;
        if std::env::var_os("SPLIT_POCKET").is_some() {
            return Ok(vec![room, notch]);
        }
        Ok(vec![boolean(&mut self.topo, BooleanOp::Fuse, room, notch)?])
    }

    // The panels

    /// A panel as it is in the box, but for its art: a wall's body piece by
    /// its face, its lid piece as "lid front" and so on.
    pub fn shell(&mut self, panel: &str) -> Result<SolidId> {
        if panel == "floor" || panel == "top" {
            return self.blank(panel);
        }
        let lid = panel.starts_with("lid ");
        let wall = panel.trim_start_matches("lid ");
        let blank = self.blank(wall)?;
        let mut piece = if lid {
            let split = self.split(wall, 1.0, self.a.key_clearance)?;
            self.cut(blank, split)?
        } else {
            let split = self.split(wall, -1.0, 0.0)?;
            self.common(blank, split)?
        };
        if axis(wall) == 1 {
            for frame in self.magnet_frames(wall, lid) {
                let pocket = self.pocket(&frame)?;
                piece = self.cut_all(piece, &pocket)?;
            }
        }
        Ok(piece)
    }
}
