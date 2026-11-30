//! A ghost's sheet: how far its skin is from its axis, with its folds and
//! its hem's ripples, and the solid that makes.

use std::rc::Rc;

use glam::{DVec2, DVec3, dvec2, dvec3};
use kurbo::{PathEl, Point};

use super::face::{EYE_OVER_MOUTH, EYE_X, eye, mouth};
use crate::{Draw, Failed, Outline, Profile, Segment, Solid};

// Ghost

/// Across the shoulders, where the dome starts. The height and the
/// shoulder's are with the oval mouth: a ghost is taller by as much as its
/// mouth reaches higher (see `lift`), its body straight up that much
/// further.
pub const D: f64 = 28.0;
pub const H: f64 = 40.0;
pub const SHOULDER: f64 = 25.0;
/// A bell: the body is this much wider each side at the hem, and the power
/// sets how late it flares, up to this height, from where it's straight up
/// to the shoulder.
pub const BELL: f64 = 4.5;
const BELL_POWER: f64 = 1.8;
const BELL_H: f64 = 25.0;
pub const R: f64 = D / 2.0;
pub const FOOT_CHAMFER: f64 = 0.4;
/// The folds fade out round the eyes and mouth, seen from in front: none
/// within `CLEAR_RIM` of their outlines, so that the face round them is
/// smooth, and all of them `CLEAR_FADE` further out.
const CLEAR_RIM: f64 = 1.2;
const CLEAR_FADE: f64 = 5.0;
/// The groove under the hem: from this radius on the bed, outside the
/// socket's springs (about 6.2), out to a rim this wide that follows the
/// hem, its sides at 45°, and its peak rounded.
const GROOVE_IN: f64 = 8.5;
const GROOVE_RIM: f64 = 2.0;
const GROOVE_ROUND: f64 = 1.0;
/// How many points round the skin it's drawn through, at each height.
const ROUND: usize = 96;

/// The sheet's folds and the hem's ripples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Texture {
    /// Folds, from the crown to the hem: how deep, how many, and how far
    /// they wind round on the way down, in degrees, and how late in the way
    /// down they do: 1 evenly, more nearer the hem.
    fold: f64,
    fold_n: f64,
    twist: f64,
    twist_power: f64,
    /// A second set of folds, out of step with the first, so that no two
    /// are alike: its share of the depth, and how it winds, for each turn
    /// of the first's.
    second: f64,
    second_twist: f64,
    /// The hem ripples below this height.
    hem_h: f64,
    hem_ripple: f64,
    hem_lobes: f64,
}

const FOLDS: Texture = Texture {
    fold: 0.9,
    fold_n: 7.0,
    twist: 40.0,
    twist_power: 1.0,
    second: 0.4,
    second_twist: -0.6,
    hem_h: 10.0,
    hem_ripple: 1.2,
    hem_lobes: 6.0,
};

/// The textures there are.
pub const TEXTURES: [&str; 10] = [
    "folds",
    "swirl",
    "pleats",
    "windswept",
    "crossed",
    "smooth",
    "tatters",
    "drapes",
    "coil",
    "rumpled",
];

#[rustfmt::skip]
pub fn texture(name: &str) -> Result<Texture, Failed> {
    Ok(match name {
        "folds" => FOLDS,
        // Wound round most of a turn, like a sheet wrung out.
        "swirl" => Texture { fold: 1.1, fold_n: 6.0, twist: 220.0, second: 0.0, ..FOLDS },
        // Straight down, close together.
        "pleats" => Texture { fold: 0.9, fold_n: 13.0, twist: 0.0, second: 0.0, ..FOLDS },
        // Few, deep and blown round at the hem.
        "windswept" => Texture { fold: 1.4, fold_n: 5.0, twist: 150.0, twist_power: 2.5, second: 0.3, ..FOLDS },
        // Two sets as deep, winding opposite ways, crossing.
        "crossed" => Texture { fold: 1.1, fold_n: 5.0, twist: 160.0, second: 0.5, second_twist: -1.0, ..FOLDS },
        // No folds, and a hem of big, slow waves.
        "smooth" => Texture { fold: 0.0, hem_h: 13.0, hem_ripple: 1.8, hem_lobes: 5.0, ..FOLDS },
        // A ragged hem of many deep scallops, and the folds.
        "tatters" => Texture { hem_h: 13.0, hem_ripple: 1.6, hem_lobes: 11.0, ..FOLDS },
        // A few big, deep folds, straight down, like heavy curtains.
        "drapes" => Texture { fold: 2.4, fold_n: 5.0, twist: 0.0, second: 0.25, second_twist: 0.0, ..FOLDS },
        // Bands wound round and round, like a sheet wrapped on.
        "coil" => Texture { fold: 0.8, fold_n: 3.0, twist: 540.0, second: 0.0, ..FOLDS },
        // Many small folds, crossing every which way.
        "rumpled" => Texture { fold: 0.9, fold_n: 8.0, twist: 70.0, second: 0.5, second_twist: -1.6, ..FOLDS },
        other => {
            return Err(Failed { doing: "texture", why: format!("there's no {other} texture") });
        }
    })
}

/// Which eyes, mouth and texture a ghost has.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Style {
    pub eyes: String,
    pub mouth: String,
    pub texture: String,
}

/// The body's radius below the shoulder, without the ripples or folds.
fn body_r(z: f64) -> f64 {
    R + BELL * (1.0 - z / BELL_H).max(0.0).powf(BELL_POWER)
}

/// The sheet's radius z high, without the hem's ripples or the folds, on a
/// ghost taller by `taller`.
pub fn profile(z: f64, taller: f64) -> f64 {
    if z >= SHOULDER + taller {
        let up = (z - SHOULDER - taller) / (H - SHOULDER);
        return R * (1.0 - up * up).max(0.0).sqrt();
    }
    body_r(z)
}

/// The sheet without its folds.
fn plain(z: f64, a: f64, t: &Texture, taller: f64) -> f64 {
    if z >= SHOULDER + taller {
        return profile(z, taller);
    }
    let hem = (1.0 - z / t.hem_h).max(0.0).powi(2);
    body_r(z) + t.hem_ripple * (t.hem_lobes * a).to_radians().cos() * hem
}

/// The skin's distance from the axis, z high and a degrees round from +x,
/// with `folded` of its folds there, on a ghost taller by `taller`.
fn sheet(z: f64, a: f64, t: &Texture, folded: f64, taller: f64) -> f64 {
    // Two sets of folds, out of step, fading out toward the crown.
    let tall = H + taller;
    let turn = t.twist * (1.0 - z / tall).powf(t.twist_power);
    let first = (t.fold_n * (a + turn)).to_radians().cos();
    let second = ((t.fold_n + 4.0) * (a + t.second_twist * turn) + 40.0)
        .to_radians()
        .cos();
    let folds = t.fold
        * (1.0 - z / tall).powf(0.6)
        * folded
        * ((1.0 - t.second) * first + t.second * second);
    folds + plain(z, a, t, taller)
}

/// How high a mouth reaches.
pub fn mouth_top(name: &str) -> Result<f64, Failed> {
    Ok(mouth(name)?.outline.bounds()[1].y)
}

/// How much taller the ghost is than with the oval mouth: as much as its
/// mouth reaches higher, and no less.
pub fn lift(name: &str) -> Result<f64, Failed> {
    Ok((mouth_top(name)? - mouth_top("oval")?).max(0.0))
}

/// Each eye's outline on the face, over its mouth.
pub fn eye_outlines(eyes: &str, mouth: &str) -> Result<[Profile; 2], Failed> {
    let z = mouth_top(mouth)? + EYE_OVER_MOUTH;
    Ok([
        eye(eyes, -1.0)?.moved(dvec2(-EYE_X, z)),
        eye(eyes, 1.0)?.moved(dvec2(EYE_X, z)),
    ])
}

/// An outline's corners in flats, each as long as stays within so far of
/// it: longer where it's straighter, and its own corners kept.
pub fn flats(outline: &Outline, within: f64) -> Vec<DVec2> {
    let mut corners: Vec<DVec2> = Vec::new();
    kurbo::flatten(path(outline), within, |el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => {
            let p = dvec2(p.x, p.y);
            if corners.last().is_none_or(|last| last.distance(p) > 1e-9) {
                corners.push(p);
            }
        }
        _ => {}
    });
    if corners.len() > 1 && corners[0].distance(corners[corners.len() - 1]) < 1e-9 {
        corners.pop();
    }
    corners
}

/// An outline as 400 points round it, evenly, each through f.
pub fn seen(outline: &Outline, f: &dyn Fn(DVec2) -> DVec2) -> Vec<DVec2> {
    let mut fine = Vec::new();
    kurbo::flatten(path(outline), 1e-5, |el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => fine.push(dvec2(p.x, p.y)),
        _ => {}
    });
    evenly(&fine, f)
}

fn path(outline: &Outline) -> kurbo::BezPath {
    let mut path = kurbo::BezPath::new();
    path.move_to(Point::new(outline.start.x, outline.start.y));
    let mut from = outline.start;
    for segment in &outline.segments {
        match *segment {
            Segment::Line { to } => path.line_to(Point::new(to.x, to.y)),
            Segment::Quadratic { control, to } => {
                path.quad_to(Point::new(control.x, control.y), Point::new(to.x, to.y));
            }
            Segment::Cubic { control, to } => path.curve_to(
                Point::new(control[0].x, control[0].y),
                Point::new(control[1].x, control[1].y),
                Point::new(to.x, to.y),
            ),
            Segment::Arc {
                to,
                center,
                clockwise,
            } => {
                let (a, b) = (from - center, to - center);
                let mut sweep = a.perp_dot(b).atan2(a.dot(b));
                if sweep <= 0.0 || from.distance(to) < 1e-9 {
                    sweep += std::f64::consts::TAU;
                }
                if clockwise {
                    sweep -= std::f64::consts::TAU;
                    if sweep == 0.0 {
                        sweep = -std::f64::consts::TAU;
                    }
                }
                let arc = kurbo::Arc::new(
                    Point::new(center.x, center.y),
                    (a.length(), a.length()),
                    a.to_angle(),
                    sweep,
                    0.0,
                );
                path.extend(arc.append_iter(1e-6));
            }
        }
        from = match *segment {
            Segment::Line { to }
            | Segment::Arc { to, .. }
            | Segment::Quadratic { to, .. }
            | Segment::Cubic { to, .. } => to,
        };
    }
    path.close_path();
    path
}

/// 400 points evenly along a line of many, each through f.
fn evenly(fine: &[DVec2], f: &dyn Fn(DVec2) -> DVec2) -> Vec<DVec2> {
    let lengths: Vec<f64> = fine.windows(2).map(|p| p[0].distance(p[1])).collect();
    let all: f64 = lengths.iter().sum();
    let mut out = Vec::new();
    let (mut k, mut passed) = (0, 0.0);
    for i in 0..400 {
        let want = all * f64::from(i) / 400.0;
        while k + 1 < lengths.len() && passed + lengths[k] < want {
            passed += lengths[k];
            k += 1;
        }
        let along = if lengths[k] > 0.0 {
            (want - passed) / lengths[k]
        } else {
            0.0
        };
        out.push(f(fine[k].lerp(fine[k + 1], along.clamp(0.0, 1.0))));
    }
    out
}

/// How far a point is from polygons: nothing, in one.
fn apart(polygons: &[Vec<DVec2>], at: DVec2) -> f64 {
    let mut nearest = f64::MAX;
    for polygon in polygons {
        let mut turns = 0;
        for (i, &a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            // How many times it winds round the point.
            if a.y <= at.y {
                if b.y > at.y && (b - a).perp_dot(at - a) > 0.0 {
                    turns += 1;
                }
            } else if b.y <= at.y && (b - a).perp_dot(at - a) < 0.0 {
                turns -= 1;
            }
            let along = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-18)).clamp(0.0, 1.0);
            nearest = nearest.min(at.distance(a.lerp(b, along)));
        }
        if turns != 0 {
            return 0.0;
        }
    }
    nearest
}

/// How far inside a polygon a point is, from its edge: less than nothing,
/// outside it.
pub fn inside(polygon: &[DVec2], at: DVec2) -> f64 {
    let outside = apart(std::slice::from_ref(&polygon.to_vec()), at);
    if outside > 0.0 {
        return -outside;
    }
    (0..polygon.len())
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            let along = ((at - a).dot(b - a) / (b - a).length_squared().max(1e-18)).clamp(0.0, 1.0);
            at.distance(a.lerp(b, along))
        })
        .fold(f64::MAX, f64::min)
}

/// A ghost's skin, as a field: how far from the axis it is.
pub struct Skin {
    texture: Texture,
    /// How much taller it is than with the oval mouth.
    pub taller: f64,
    /// The eyes' and the mouth's outlines, unrolled: see `clear`.
    features: Rc<Vec<Vec<DVec2>>>,
}

impl Skin {
    pub fn new(style: &Style) -> Result<Self, Failed> {
        let taller = lift(&style.mouth)?;
        // The outlines, which are seen from in front, are unrolled, so that
        // the distance is about as it is on the sheet, and grows all the
        // way round to the back.
        let unrolled = move |p: DVec2| {
            let q = profile(p.y, taller);
            dvec2(q * (p.x / q).clamp(-1.0, 1.0).asin(), p.y)
        };
        let mut outlines = vec![mouth(&style.mouth)?.outline];
        outlines.extend(eye_outlines(&style.eyes, &style.mouth)?);
        let features = outlines
            .iter()
            .flat_map(|outline| &outline.regions)
            .map(|region| seen(&region.outline, &unrolled))
            .collect();
        Ok(Self {
            texture: texture(&style.texture)?,
            taller,
            features: Rc::new(features),
        })
    }

    /// How much of the folds there are at a point on the sheet: none near
    /// the eyes and mouth, all further out, and between, a smooth step of
    /// the distance from their outlines. The point is so far round the
    /// sheet from the face's middle, to the right, and z high.
    fn clear(&self, x: f64, z: f64) -> f64 {
        let k = ((apart(&self.features, dvec2(x, z)) - CLEAR_RIM) / CLEAR_FADE).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    }

    /// The skin, its folds fading out round the eyes and mouth: z high, and
    /// a degrees round from +x.
    pub fn radius(&self, z: f64, a: f64) -> f64 {
        let off_face = (a - 270.0 + 180.0).rem_euclid(360.0) - 180.0;
        let around = profile(z, self.taller) * off_face.to_radians();
        sheet(z, a, &self.texture, self.clear(around, z), self.taller)
    }

    /// The skin round at height z, drawn in by `inset`: so many points of
    /// it.
    fn ring(&self, z: f64, inset: f64) -> Vec<DVec3> {
        (0..ROUND)
            .map(|j| {
                let a = 360.0 * j as f64 / ROUND as f64;
                let out = (self.radius(z, a) - inset) * DVec2::from_angle(a.to_radians());
                out.extend(z)
            })
            .collect()
    }

    /// The ghost's whole outside, solid: a 45° chamfer at the foot, the
    /// body up through rings, and the dome closing to a point at the crown.
    ///
    /// build123d's is smooth, a surface through the same rings of the same
    /// points. This is flat from each point to the next, within a fiftieth
    /// of a millimeter of that: brepkit can't be relied on to cut into the
    /// smooth one.
    ///
    /// Its underside has the groove under the hem in it, not cut from it
    /// after, which is brepkit's slowest cut of all: inside a rim that
    /// follows the hem, closing in at 45°, and outside a cone round the
    /// socket, opening out at 45°. Its peak is where they meet, higher
    /// where the hem ripples out, and rounded. The rim is drawn in toward
    /// the axis, not offset, which would pinch where the ripples curve
    /// tightly.
    pub fn solid(&self, draw: &Draw) -> Result<Solid, Failed> {
        const ARC: usize = 6;
        let top = SHOULDER + self.taller;
        let tall = H + self.taller;
        let mut heights = vec![FOOT_CHAMFER];
        heights.extend((0..((top - 1.0) / 1.5) as usize).map(|k| 1.0 + 1.5 * k as f64));
        heights.extend(
            (0..88)
                .step_by(6)
                .map(|a| top + (tall - top) * f64::from(a).to_radians().sin()),
        );
        // Under it, from the socket's boss out: the cone's foot, round the
        // groove's peak, and the rim's inside. Each ring of so many points.
        let under = ARC + 3;
        let mut points = Vec::new();
        for k in 0..under {
            for j in 0..ROUND {
                let a = 360.0 * j as f64 / ROUND as f64;
                let edge = self.radius(0.0, a) - FOOT_CHAMFER - GROOVE_RIM;
                let peak = dvec2((edge + GROOVE_IN) / 2.0, (edge - GROOVE_IN) / 2.0);
                let center = peak - GROOVE_ROUND * 2f64.sqrt() * DVec2::Y;
                // Out from the axis, and up.
                let at = match k {
                    0 => dvec2(GROOVE_IN, 0.0),
                    k if k == under - 1 => dvec2(edge, 0.0),
                    k => {
                        let turn = (135.0 - 90.0 * (k - 1) as f64 / ARC as f64).to_radians();
                        center + GROOVE_ROUND * DVec2::from_angle(turn)
                    }
                };
                points.push((at.x * DVec2::from_angle(a.to_radians())).extend(at.y));
            }
        }
        points.extend(self.ring(0.0, FOOT_CHAMFER));
        for &z in &heights {
            points.extend(self.ring(z, 0.0));
        }
        let rings = under + heights.len() + 1;
        let (crown, foot) = (points.len() as u32, points.len() as u32 + 1);
        points.extend([dvec3(0.0, 0.0, tall), DVec3::ZERO]);
        let at = |ring: usize, j: usize| (ring * ROUND + j % ROUND) as u32;
        let mut triangles = Vec::new();
        for j in 0..ROUND {
            for ring in 0..rings - 1 {
                let (a, b) = (at(ring, j), at(ring, j + 1));
                let (c, d) = (at(ring + 1, j + 1), at(ring + 1, j));
                triangles.extend([[a, b, c], [a, c, d]]);
            }
            triangles.push([at(rings - 1, j), at(rings - 1, j + 1), crown]);
            triangles.push([at(0, j + 1), at(0, j), foot]);
        }
        draw.facets(&points, &triangles)
    }

    /// Where the skin is shrunk about, for what's so far inside it: the
    /// shoulder's middle.
    pub fn middle(&self) -> DVec3 {
        (SHOULDER + self.taller) * DVec3::Z
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// build123d's, for the happy ghost: a grin, rumpled.
    #[test]
    fn the_skin_is_build123ds() {
        let style = Style {
            eyes: "happy".into(),
            mouth: "grin".into(),
            texture: "rumpled".into(),
        };
        let skin = Skin::new(&style).unwrap();
        assert!((skin.taller - 0.42355940752375076).abs() < 1e-6);
        for (z, a, r) in [
            (5.0, 0.0, 17.261937795183893),
            (5.0, 270.0, 16.661937795183896),
            (20.0, 250.0, 14.248351339063019),
            (30.0, 270.0, 13.323849542188126),
            (30.0, 90.0, 13.289117434304341),
            (12.0, 300.0, 15.38681500611083),
        ] {
            let got = skin.radius(z, a);
            assert!((got - r).abs() < 2e-3, "{z} {a}: {got} isn't {r}");
        }
    }
}
