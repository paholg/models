//! Pictures of pieces as they sit: from all round, or close up at a spot,
//! the rest cut away. For looking at what an audit finds, without a CAD
//! program: drawn from the pieces' meshes, shaded, with a line along each
//! crease and round each outline.

use std::collections::HashMap;

use glam::{DVec2, DVec3};

use crate::step::rgb;
use crate::{Failed, File, Mesh, Piece, Side, Solid};

/// Where to look at something close up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    At(DVec3),
    /// At each spot its audit finds: nowhere, for a view, which has none.
    Audit,
}

/// Views of the whole: the way to the eye, from the middle.
const WHOLE: [(&str, [f64; 3]); 5] = [
    ("top", [0.01, -0.02, 1.0]),
    ("front-left", [-1.0, -1.3, 1.2]),
    ("front-right", [1.0, -1.3, 1.2]),
    ("back-left", [-1.0, 1.3, 1.2]),
    ("back-right", [1.0, 1.3, 1.2]),
];
/// What a close-up shows: this far each way from its spot.
const REACH: f64 = 7.0;
/// Across a picture, in pixels, and its margin.
const PIXELS: usize = 1400;
const MARGIN: f64 = 40.0;
/// How near its solid a mesh is.
const MESHED_WITHIN: f64 = 0.01;
/// Two triangles that turn by more than this, in degrees, meet in a crease.
const CREASE: f64 = 25.0;
/// What isn't given a color.
const PLAIN: [f64; 3] = [0.84, 0.84, 0.82];
/// Where a close-up cuts through a piece: its inside.
const CUT: [f64; 3] = [0.45, 0.33, 0.33];
const LINE: [f64; 3] = [0.08, 0.08, 0.1];
const MARK: [f64; 3] = [0.9, 0.0, 0.0];

struct Sat {
    solid: Solid,
    mesh: Mesh,
    color: [f64; 3],
    /// Its creases, end to end.
    creases: Vec<[DVec3; 2]>,
}

/// The sides of a mesh's triangles where it turns sharply, or isn't closed.
pub(crate) fn creases(mesh: &Mesh) -> Vec<[DVec3; 2]> {
    // Corners at one place are one, whatever the mesh calls them.
    let mut places: HashMap<[i64; 3], u32> = HashMap::new();
    let welded: Vec<u32> = mesh
        .points
        .iter()
        .map(|p| {
            let key = (*p * 1e4).round().to_array().map(|v| v as i64);
            let next = places.len() as u32;
            *places.entry(key).or_insert(next)
        })
        .collect();
    let mut sides: HashMap<(u32, u32), (Vec<DVec3>, [DVec3; 2])> = HashMap::new();
    for &[a, b, c] in &mesh.triangles {
        let at = |i: u32| mesh.points[i as usize];
        let normal = (at(b) - at(a)).cross(at(c) - at(a)).normalize_or_zero();
        if normal == DVec3::ZERO {
            continue;
        }
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let (i, j) = (welded[from as usize], welded[to as usize]);
            let key = (i.min(j), i.max(j));
            let side = sides.entry(key).or_insert((Vec::new(), [at(from), at(to)]));
            side.0.push(normal);
        }
    }
    let turn = CREASE.to_radians().cos();
    sides
        .into_values()
        .filter(|(normals, _)| normals.len() != 2 || normals[0].dot(normals[1]) < turn)
        .map(|(_, ends)| ends)
        .collect()
}

/// One picture, as it's drawn.
struct Picture {
    /// Red, green and blue, a row at a time from the top.
    pixels: Vec<[f64; 3]>,
    /// How near the eye what's drawn at each is, and which triangle of all
    /// it's of: none where nothing is.
    depth: Vec<f64>,
    of: Vec<u32>,
    /// To the eye, and across and up the picture: each of length one.
    way: DVec3,
    right: DVec3,
    up: DVec3,
    look: DVec3,
    /// Pixels to a millimeter.
    scale: f64,
    /// A close-up's spot: only what's within `REACH` of it is drawn.
    near: Option<DVec3>,
}

impl Picture {
    fn new(way: DVec3, look: DVec3, reach: f64, near: Option<DVec3>) -> Self {
        // From straight above, the top of the picture is y.
        let hint = if way.z.abs() > 0.99 {
            DVec3::Y
        } else {
            DVec3::Z
        };
        let right = hint.cross(way).normalize();
        Self {
            pixels: vec![[1.0; 3]; PIXELS * PIXELS],
            depth: vec![f64::NEG_INFINITY; PIXELS * PIXELS],
            of: vec![u32::MAX; PIXELS * PIXELS],
            way,
            right,
            up: way.cross(right),
            look,
            scale: (PIXELS as f64 / 2.0 - MARGIN) / reach,
            near,
        }
    }

    /// Where a point is in the picture, in pixels, and how near the eye.
    fn seen(&self, point: DVec3) -> (DVec2, f64) {
        let from = point - self.look;
        let half = PIXELS as f64 / 2.0;
        let at = DVec2::new(
            half + from.dot(self.right) * self.scale,
            half - from.dot(self.up) * self.scale,
        );
        (at, from.dot(self.way))
    }

    fn shown(&self, point: DVec3) -> bool {
        self.near
            .is_none_or(|near| (point - near).abs().max_element() <= REACH)
    }

    fn triangle(&mut self, corners: [DVec3; 3], color: [f64; 3], id: u32) {
        let [a, b, c] = corners;
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let facing = normal.dot(self.way);
        // Lit from over the eye's left shoulder. What faces away is seen
        // only where a close-up cuts a piece open.
        let light = (self.way + 0.5 * self.up - 0.35 * self.right).normalize();
        let color = if facing < 0.0 {
            CUT
        } else {
            color.map(|c| c * (0.5 + 0.5 * normal.dot(light).max(0.0)))
        };
        let [(pa, da), (pb, db), (pc, dc)] = corners.map(|p| self.seen(p));
        let area = (pb - pa).perp_dot(pc - pa);
        if area.abs() < 1e-9 {
            return;
        }
        let edge = PIXELS as f64 - 1.0;
        let lo = pa.min(pb).min(pc).floor().max(DVec2::ZERO);
        let hi = pa.max(pb).max(pc).ceil().min(DVec2::splat(edge));
        for y in lo.y as usize..=hi.y.max(lo.y) as usize {
            for x in lo.x as usize..=hi.x.max(lo.x) as usize {
                let p = DVec2::new(x as f64, y as f64);
                let wa = (pb - p).perp_dot(pc - p) / area;
                let wb = (pc - p).perp_dot(pa - p) / area;
                let wc = 1.0 - wa - wb;
                if wa < -1e-9 || wb < -1e-9 || wc < -1e-9 {
                    continue;
                }
                let depth = wa * da + wb * db + wc * dc;
                let i = y * PIXELS + x;
                if depth > self.depth[i] && self.shown(wa * a + wb * b + wc * c) {
                    self.depth[i] = depth;
                    self.pixels[i] = color;
                    self.of[i] = id;
                }
            }
        }
    }

    /// A dot, `wide` pixels across.
    fn dot(&mut self, at: DVec2, wide: i64, color: [f64; 3]) {
        let (x, y) = (at.x.round() as i64, at.y.round() as i64);
        for (dx, dy) in (0..wide).flat_map(|dx| (0..wide).map(move |dy| (dx, dy))) {
            let (x, y) = (x + dx - wide / 2, y + dy - wide / 2);
            if (0..PIXELS as i64).contains(&x) && (0..PIXELS as i64).contains(&y) {
                self.pixels[y as usize * PIXELS + x as usize] = color;
            }
        }
    }

    /// A line along a crease, where nothing is in front of it.
    fn crease(&mut self, ends: [DVec3; 2]) {
        let [(from, _), (to, _)] = ends.map(|p| self.seen(p));
        let steps = (to - from).length().ceil().max(1.0) as usize;
        for step in 0..=steps {
            let point = ends[0].lerp(ends[1], step as f64 / steps as f64);
            let (at, depth) = self.seen(point);
            let (x, y) = (at.x.round(), at.y.round());
            let edge = PIXELS as f64 - 1.0;
            if !(0.0..=edge).contains(&x) || !(0.0..=edge).contains(&y) || !self.shown(point) {
                continue;
            }
            // Nearly as near as what's drawn there: it's of that.
            let drawn = self.depth[y as usize * PIXELS + x as usize];
            if depth >= drawn - (0.02 + 2.5 / self.scale) {
                self.dot(at, 2, LINE);
            }
        }
    }

    /// A line wherever what's drawn ends, or something farther off shows
    /// behind it.
    fn outline(&mut self) {
        let step = 8.0 / self.scale + 0.05;
        let mut edges = Vec::new();
        for y in 0..PIXELS - 1 {
            for x in 0..PIXELS - 1 {
                let i = y * PIXELS + x;
                for j in [i + 1, i + PIXELS] {
                    let (a, b) = (self.depth[i], self.depth[j]);
                    let apart = if a.is_finite() && b.is_finite() {
                        self.of[i] != self.of[j] && (a - b).abs() > step
                    } else {
                        a.is_finite() != b.is_finite()
                    };
                    if apart {
                        edges.push(i);
                    }
                }
            }
        }
        for i in edges {
            let at = DVec2::new((i % PIXELS) as f64, (i / PIXELS) as f64);
            self.dot(at, 2, LINE);
        }
    }

    /// A ring round what's looked at.
    fn mark(&mut self) {
        let radius = REACH / 15.0 * self.scale;
        let middle = DVec2::splat(PIXELS as f64 / 2.0);
        let steps = (radius * 8.0) as usize;
        for step in 0..steps {
            let turn = std::f64::consts::TAU * step as f64 / steps as f64;
            self.dot(middle + radius * DVec2::from_angle(turn), 4, MARK);
        }
    }

    fn png(&self) -> Result<Vec<u8>, Failed> {
        let failed = |e: png::EncodingError| Failed {
            doing: "shots",
            why: e.to_string(),
        };
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, PIXELS as u32, PIXELS as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(failed)?;
        let data: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|pixel| pixel.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8))
            .collect();
        writer.write_image_data(&data).map_err(failed)?;
        writer.finish().map_err(failed)?;
        Ok(bytes)
    }
}

/// What sits there, from `way`, looking at `look`.
fn picture(sat: &[Sat], way: DVec3, look: DVec3, near: Option<DVec3>) -> Result<Vec<u8>, Failed> {
    let way = way.normalize();
    // As much as is to be seen: all of it, or a close-up's reach, corner
    // to corner.
    let reach = match near {
        Some(_) => 1.6 * REACH,
        None => {
            let frame = Picture::new(way, look, 1.0, None);
            let half = PIXELS as f64 / 2.0;
            let points = sat.iter().flat_map(|sat| &sat.mesh.points);
            let far = points.map(|&p| (frame.seen(p).0 - half).abs().max_element());
            far.fold(1e-3, f64::max) / frame.scale
        }
    };
    let mut drawn = Picture::new(way, look, reach, near);
    let mut id = 0;
    for sat in sat {
        for &[a, b, c] in &sat.mesh.triangles {
            let corners = [a, b, c].map(|i| sat.mesh.points[i as usize]);
            drawn.triangle(corners, sat.color, id);
            id += 1;
        }
    }
    drawn.outline();
    for sat in sat {
        for &ends in &sat.creases {
            drawn.crease(ends);
        }
    }
    if near.is_some() {
        drawn.mark();
    }
    drawn.png()
}

/// Two ways to look at a spot from, of those all round and above it, none
/// square on to a box's faces: the ones with the least of the pieces
/// between the spot and the eye, and, of those, far from each other.
fn ways(sat: &[Sat], at: DVec3) -> Result<[DVec3; 2], Failed> {
    let around: Vec<DVec3> = [0.9, 1.8, 0.4]
        .into_iter()
        .flat_map(|rise| {
            (25..385).step_by(45).map(move |turn| {
                let (sin, cos) = f64::from(turn).to_radians().sin_cos();
                DVec3::new(cos, sin, rise).normalize()
            })
        })
        .collect();
    const STEPS: usize = 18;
    let along = |way: DVec3| (0..STEPS).map(move |i| at + way * (0.3 + i as f64 * REACH / 10.0));
    let points: Vec<DVec3> = around.iter().flat_map(|&way| along(way)).collect();
    let mut inside = vec![false; points.len()];
    for sat in sat {
        for (inside, side) in inside.iter_mut().zip(sat.solid.sides(&points, 1e-6)?) {
            *inside |= side == Side::Inside;
        }
    }
    let hidden = |i: usize| {
        inside[i * STEPS..(i + 1) * STEPS]
            .iter()
            .filter(|&&h| h)
            .count()
    };
    let mut scored: Vec<usize> = (0..around.len()).collect();
    scored.sort_by_key(|&i| hidden(i));
    let first = around[scored[0]];
    // The other: as clear as the second best, and the farthest round.
    let least = hidden(scored[1]);
    let rest = scored[1..].iter().filter(|&&i| hidden(i) == least);
    let second = rest
        .map(|&i| around[i])
        .max_by(|a, b| a.distance(first).total_cmp(&b.distance(first)))
        .expect("the second best is one");
    Ok([first, second])
}

/// Pictures of pieces together, as they sit, as `<name>-<view>.png`: from
/// all round, or, with spots, close up at each from two sides.
pub(crate) fn shots(
    name: &str,
    pieces: &[Piece],
    spots: Option<&[DVec3]>,
) -> Result<Vec<File>, Failed> {
    let sat: Vec<Sat> = pieces
        .iter()
        .map(|piece| {
            let solid = piece.solid.placed(&piece.at)?;
            let mesh = solid.mesh(MESHED_WITHIN)?;
            Ok(Sat {
                creases: creases(&mesh),
                color: rgb(&piece.color).unwrap_or(PLAIN),
                solid,
                mesh,
            })
        })
        .collect::<Result<_, Failed>>()?;
    let file = |view: &str, bytes| File {
        name: format!("{name}-{view}.png"),
        bytes,
    };
    let Some(spots) = spots else {
        let points = sat.iter().flat_map(|sat| &sat.mesh.points);
        let first = points.clone().next().copied().unwrap_or_default();
        let [lo, hi] = points.fold([first; 2], |[lo, hi], &p| [lo.min(p), hi.max(p)]);
        let middle = (lo + hi) / 2.0;
        let whole = WHOLE
            .iter()
            .map(|&(view, way)| Ok(file(view, picture(&sat, DVec3::from(way), middle, None)?)));
        return whole.collect();
    };
    let mut files = Vec::new();
    for (i, &at) in spots.iter().enumerate() {
        for (side, way) in ["a", "b"].into_iter().zip(ways(&sat, at)?) {
            let view = format!("{}{side}", i + 1);
            files.push(file(&view, picture(&sat, way, at, Some(at))?));
        }
    }
    Ok(files)
}
