//! The card box's panels (python/designs/card_box.py, less its art), drawn
//! as a project would: with `generator`'s `Draw` and `Solid`, and nothing of
//! brepkit's. It follows the Python step for step, under the same names, and
//! is checked against build123d's volumes.

use std::collections::HashMap;

use generator::{Draw, EdgeKind, Failed, Plane, Profile, Solid};
use glam::{DVec2, DVec3, dvec2};
use kernel_brepkit::Brepkit;

type P2 = (f64, f64);

const FACES: [&str; 6] = ["left", "right", "front", "back", "floor", "top"];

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

fn outward(face: &str) -> DVec3 {
    sign(face) * DVec3::AXES[axis(face)]
}

/// Bar magnets in the seam, and the pockets they're glued into.
#[derive(Clone, Debug)]
struct Magnets {
    size: DVec3,
    clearance: f64,
    slack: f64,
    glue_gap: f64,
    crush: f64,
    rib_width: f64,
    rib_tip_width: f64,
    skin: f64,
    cover: f64,
}

impl Default for Magnets {
    fn default() -> Self {
        Self {
            size: DVec3::new(19.0, 9.0, 2.5),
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
        self.size.z + self.clearance / 2.0
    }

    fn reach(&self) -> f64 {
        self.cover + self.size.y + self.slack
    }
}

/// A card box's measures: what a form would ask for.
#[derive(Clone, Debug)]
struct Args {
    sleeve: [f64; 2],
    stack: f64,
    margin: DVec3,
    wall_thickness: f64,
    seam_drop: f64,
    lid_back_height: f64,
    outer_chamfer: f64,
    ease: f64,
    mitre: f64,
    glue_break: f64,
    relief: f64,
    magnets: Magnets,
    key_width: f64,
    key_height: f64,
    key_lean: f64,
    key_clearance: f64,
    /// Cut a magnet pocket's room and then its notch, not the two fused.
    split_pocket: bool,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            sleeve: [66.5, 92.5],
            stack: 40.0,
            margin: DVec3::new(2.0, 0.0, 2.0),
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
            split_pocket: false,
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

/// A magnet's frame: (x along the wall, y into it from its inside face, z
/// away from the seam), in space.
struct Frame {
    origin: DVec3,
    x: DVec3,
    into: DVec3,
    away: DVec3,
}

struct CardBox {
    a: Args,
    draw: Draw,
    thickness: DVec3,
    cavity: DVec3,
    size: DVec3,
    seam: [f64; 2],
    magnet_span: [f64; 2],
    cache: HashMap<String, Solid>,
}

impl CardBox {
    fn new(a: Args) -> Self {
        let m = &a.magnets;
        let thickness = DVec3::new(a.wall_thickness, m.depth() + m.skin, a.wall_thickness);
        let cavity = DVec3::new(a.sleeve[0], a.stack, a.sleeve[1]) + a.margin;
        let size = cavity + 2.0 * thickness;
        let back = size.z - a.lid_back_height;
        Self {
            draw: Draw::new(Brepkit::new()),
            thickness,
            cavity,
            size,
            seam: [back - a.seam_drop, back],
            magnet_span: [a.key_width / 2.0 + a.key_clearance, cavity.x / 2.0],
            cache: HashMap::new(),
            a,
        }
    }

    fn lo(&self, axis: usize) -> f64 {
        if axis == 0 { -self.size.x / 2.0 } else { 0.0 }
    }

    fn hi(&self, axis: usize) -> f64 {
        if axis == 0 {
            self.size.x / 2.0
        } else {
            self.size[axis]
        }
    }

    fn out(&self, face: &str) -> f64 {
        if far(face) {
            self.hi(axis(face))
        } else {
            self.lo(axis(face))
        }
    }

    fn inside(&self, face: &str) -> f64 {
        self.out(face) - sign(face) * self.thickness[axis(face)]
    }

    // Drawing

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

    fn outer(&mut self) -> Result<Solid, Failed> {
        if let Some(solid) = self.cache.get("outer") {
            return Ok(solid.clone());
        }
        let half = self.size.x / 2.0;
        let lo = DVec3::new(-half, 0.0, 0.0);
        let solid = self.block(lo, lo + self.size)?;
        let solid = solid.chamfer(self.a.outer_chamfer, |_| true)?;
        self.cache.insert("outer".into(), solid.clone());
        Ok(solid)
    }

    /// A cut along the edge panels a and b share: points in (depth below a's
    /// outside face, depth below b's), extruded the edge's length.
    fn edge(&self, a: &str, b: &str, points: &[P2]) -> Result<Solid, Failed> {
        let (ea, eb) = (-outward(a), -outward(b));
        let along = ea.cross(eb);
        let length = self.size.max_element();
        let mut origin = DVec3::new(0.0, self.size.y / 2.0, self.size.z / 2.0);
        origin[axis(a)] = self.out(a);
        origin[axis(b)] = self.out(b);
        let plane = Plane {
            origin: origin - length * along,
            x: ea,
            y: eb,
        };
        self.draw.extrude(&polygon(points).on(plane), 2.0 * length)
    }

    /// All of the box that's this panel's: its face's slab, less what each
    /// joint gives its neighbor.
    fn region(&self, face: &str) -> Result<Solid, Failed> {
        let ax = axis(face);
        let thick = self.thickness[ax];
        let mut lo = DVec3::from_array(std::array::from_fn(|k| self.lo(k)));
        let mut hi = DVec3::from_array(std::array::from_fn(|k| self.hi(k)));
        if far(face) {
            lo[ax] = hi[ax] - thick;
        } else {
            hi[ax] = lo[ax] + thick;
        }
        let big = 2.0 * self.size.max_element();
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
        self.block(lo, hi)?.cut_all(&cuts)
    }

    /// A panel's region of the box, with its chamfers.
    fn blank(&mut self, face: &str) -> Result<Solid, Failed> {
        let name = format!("blank {face}");
        if let Some(solid) = self.cache.get(&name) {
            return Ok(solid.clone());
        }
        let solid = self.region(face)?.common(&self.outer()?)?;
        self.cache.insert(name, solid.clone());
        Ok(solid)
    }

    // The seam

    fn key(&self, clearance: f64) -> [P2; 4] {
        let (half, height, lean) = (self.a.key_width / 2.0, self.a.key_height, self.a.key_lean);
        let flank = lean.hypot(height);
        let foot = half + clearance * flank / height;
        let top = half - lean + clearance * (flank - lean) / height;
        let peak = height + clearance;
        [(foot, 0.0), (top, peak), (-top, peak), (-foot, 0.0)]
    }

    fn below_seam(&self, wall: &str, clearance: f64) -> Vec<P2> {
        let big = 2.0 * self.size.max_element();
        let [front, back] = self.seam;
        let key = self.key(clearance);
        let mut points = vec![(-big, -big), (big, -big)];
        if axis(wall) == 1 {
            let z = if wall == "front" { front } else { back };
            points.push((big, z));
            points.extend(key.iter().map(|&(along, up)| (along, z + up)));
            points.push((-big, z));
        } else {
            let thick = self.thickness.y;
            let slope = self.a.seam_drop / self.cavity.y;
            let mid = self.size.y / 2.0;
            points.extend([(big, back), (self.size.y - thick, back)]);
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
    fn split(&self, wall: &str, flare: f64, clearance: f64) -> Result<Solid, Failed> {
        let inward = -sign(wall);
        let (out, inside, over) = (self.out(wall), self.inside(wall), 0.5);
        let outline = self.below_seam(wall, clearance);
        let flared = offset_polygon(&outline, flare * (self.a.ease + over));
        let sections = [
            (&outline, out - inward),
            (&outline, inside - inward * self.a.ease),
            (&flared, inside + inward * over),
        ];
        // Each in (along the wall, z), at its depth through it.
        let across = if axis(wall) == 1 { DVec3::X } else { DVec3::Y };
        let through = DVec3::AXES[axis(wall)];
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

    // Magnets

    fn magnet_frames(&self, wall: &str, lid: bool) -> [Frame; 2] {
        let into = outward(wall);
        let away = if lid { DVec3::Z } else { -DVec3::Z };
        let z = self.seam[if wall == "front" { 0 } else { 1 }];
        let middle = (self.magnet_span[0] + self.magnet_span[1]) / 2.0;
        [-1.0, 1.0].map(|sx| Frame {
            origin: DVec3::new(sx * middle, self.inside(wall), z),
            x: into.cross(away),
            into,
            away,
        })
    }

    /// Points in a frame's (x, z), drawn `from` in front of the inside face,
    /// to `depth` into the wall.
    fn in_wall(
        &self,
        frame: &Frame,
        points: &[P2],
        from: f64,
        depth: f64,
    ) -> Result<Solid, Failed> {
        // Its x and z make a plane that faces out of the wall: so back.
        let plane = Plane {
            origin: frame.origin - from * frame.into,
            x: frame.x,
            y: frame.away,
        };
        self.draw
            .extrude(&polygon(points).on(plane), -(depth + from))
    }

    /// A magnet's pocket in a frame: its room, less its crush ribs and stop
    /// pads, fused with the notch through its cover, as the Python has it;
    /// or the two apart, with `split_pocket`.
    fn pocket(&self, frame: &Frame) -> Result<Vec<Solid>, Failed> {
        let m = &self.a.magnets;
        let half = m.size.x / 2.0 + m.glue_gap;
        let far = m.reach() + m.glue_gap;
        let over = 0.5;
        let mut tools = Vec::new();
        for f in [0.25, 0.75] {
            let zc = m.cover + f * m.size.y;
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
                tools.push(self.in_wall(frame, &rib, over + 1.0, m.depth() + 1.0)?);
            }
        }
        for sx in [-1.0, 1.0] {
            let pad = rect(sx * m.size.x / 4.0, far, 2.0, 2.0 * m.glue_gap);
            tools.push(self.in_wall(frame, &pad, over + 1.0, m.depth() + 1.0)?);
        }
        let room = rect(0.0, (m.cover + far) / 2.0, 2.0 * half, far - m.cover);
        let room = self.in_wall(frame, &room, over, m.depth())?;
        let room = room.cut_all(&tools)?;
        let notch = rect(0.0, (m.cover - 1.0) / 2.0, 2.0 * half, m.cover + 1.0);
        let notch = self.in_wall(frame, &notch, over, self.a.ease)?;
        if self.a.split_pocket {
            return Ok(vec![room, notch]);
        }
        Ok(vec![room.fuse(&notch)?])
    }

    // The panels

    /// A panel as it is in the box, but for its art: a wall's body piece by
    /// its face, its lid piece as "lid front" and so on.
    fn shell(&mut self, panel: &str) -> Result<Solid, Failed> {
        if panel == "floor" || panel == "top" {
            return self.blank(panel);
        }
        let lid = panel.starts_with("lid ");
        let wall = panel.trim_start_matches("lid ");
        let blank = self.blank(wall)?;
        let mut piece = if lid {
            blank.cut(&self.split(wall, 1.0, self.a.key_clearance)?)?
        } else {
            blank.common(&self.split(wall, -1.0, 0.0)?)?
        };
        if axis(wall) == 1 {
            for frame in self.magnet_frames(wall, lid) {
                for tool in self.pocket(&frame)? {
                    piece = piece.cut(&tool)?;
                }
            }
        }
        Ok(piece)
    }
}

const PANELS: [&str; 10] = [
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

/// Each panel's volume, against build123d's.
#[track_caller]
fn assert_panels(args: Args, expect: [f64; 10]) {
    let mut card_box = CardBox::new(args);
    let mut wrong = Vec::new();
    for (panel, expect) in PANELS.into_iter().zip(expect) {
        // Its edges too: the kernel fails those whose faces disagree on
        // which way they bend.
        let drawn = card_box.shell(panel);
        let measured = drawn.and_then(|solid| Ok((solid.measure()?, solid.edges()?)));
        match measured {
            Ok((measure, edges)) => {
                let off = (measure.volume - expect).abs() / expect;
                if off > 1e-6 {
                    wrong.push(format!("{panel}: {} isn't {expect}", measure.volume));
                }
                // A panel has both, and all are straight.
                for bends in [Some(true), Some(false)] {
                    assert!(edges.iter().any(|edge| edge.convex == bends), "{panel}");
                }
                assert!(edges.iter().all(|edge| edge.kind == EdgeKind::Line));
            }
            Err(failed) => wrong.push(format!("{panel}: {failed}")),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_default_box_is_build123ds() {
    let expect = [
        13086.433, 19104.793, 6223.933, 6223.933, 7912.447, 1894.087, 2123.935, 2123.935, 6539.237,
        6539.237,
    ];
    assert_panels(Args::default(), expect);
}

/// A box from the spike's sweep of them: short and wide, its seam steep.
fn swept() -> Args {
    Args {
        sleeve: [71.81, 71.14],
        stack: 12.0,
        margin: DVec3::new(1.7, 1.21, 3.84),
        wall_thickness: 3.11,
        seam_drop: 41.46,
        lid_back_height: 29.1,
        outer_chamfer: 0.92,
        ease: 0.42,
        key_width: 10.17,
        key_height: 3.01,
        ..Args::default()
    }
}

#[test]
fn a_swept_box_is_build123ds() {
    let expect = [
        1526.930069348774,
        12263.557397591445,
        1427.1749492543513,
        1427.1749492543515,
        16966.780191841073,
        5988.12242552718,
        2110.455591522198,
        2110.4555915221977,
        4403.802143444445,
        4403.802143444448,
    ];
    assert_panels(swept(), expect);
}

/// That box's pockets, cut as a room and then a notch whose face lies on
/// the room's: brepkit can only mesh its way to the second cut, and where
/// it did, the spike got a front panel that wasn't a solid. Here it fails.
#[test]
fn a_cut_brepkit_would_mesh_fails() {
    let args = Args {
        split_pocket: true,
        ..swept()
    };
    let mut card_box = CardBox::new(args);
    let failed = card_box.shell("front").unwrap_err();
    assert_eq!(failed.doing, "cut");
    assert!(failed.why.contains("mesh"), "{failed}");
    // The panels without pockets are as they were.
    let left = card_box.shell("left").unwrap().measure().unwrap();
    assert!((left.volume - 1427.1749492543513).abs() < 1e-6);
}
