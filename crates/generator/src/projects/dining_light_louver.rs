//! A honeycomb louver for each bulb of the dining table light.
//!
//! The light is a box with wood sides, open at the bottom. The louver is a
//! hexagon made of whole hexagonal cells, so its sides are bumpy: no cell is
//! cut short. Two of its six sides run along the wood, which is the way
//! round that fits the most cells.
//!
//! The honeycomb sits up inside the light. A flange around its bottom is one
//! more ring of cells, filled in, which stiffens the honeycomb and overlaps
//! whatever closes the light around it. A tab on each side of the flange
//! reaches out under the wood, and takes a screw, driven up from below.
//!
//! x is along the light, y is across it, z is up, into the light. The
//! louver's underside is at z = 0, and it prints as it is drawn.

use std::collections::HashMap;

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Edge, Failed, Invalid, Object, OrcaSettings, Piece, Plane, Printer, Profile,
    Project, Region, Skip, Solid, View,
};

/// The radius that the flange's corners are rounded to.
const FLANGE_ROUND: f64 = 1.5;
const EDGE_CHAMFER: f64 = 0.6;
/// The chamfer on the edges that print on the bed, where the first layer
/// spreads outward.
const SMALL_CHAMFER: f64 = 0.4;

/// The bulb and the wood shown in the assembly view. Nothing that is printed
/// depends on them.
const BULB_D: f64 = 95.0;
const BULB_UP: f64 = 101.6;
const SIDE_H: f64 = 140.0;
const SIDE_L: f64 = 200.0;

/// The light, and the louver under each of its bulbs, in millimeters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// The width between the light's wood sides.
    pub interior_width: f64,
    /// The thickness of the wood sides. The screws are centered in it.
    pub side: f64,
    /// A cell's opening, across its flats.
    pub cell: f64,
    /// The thickness of the walls between cells.
    pub wall: f64,
    /// The louver's height. The cells' corners face the people along the
    /// sides of the table, so no light goes further from straight down,
    /// toward them, than the angle whose tangent is a cell's opening across
    /// its corners over this.
    pub depth: f64,
    /// How many rings of cells there are around the middle one.
    #[schemars(range(min = 1, max = 12))]
    pub rings: u32,
    /// The least gap between the honeycomb and each wood side.
    pub clearance: f64,
    /// The thickness of the flange and its tabs, which hang below the wood.
    pub flange: f64,
    /// The width of each tab, which is rounded about its screw.
    pub tab_width: f64,
    /// The hole for each tab's screw.
    pub screw: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            // 4 15/16 in.
            interior_width: 125.4,
            // 3/4 in.
            side: 19.0,
            cell: 10.0,
            wall: 0.6,
            // This is for a light 50 in above the table. A bulb is about 29
            // degrees from straight down there, seen from a seat at the side
            // of a 37 in wide table. This depth cuts off at 32.7 degrees, and
            // the little light between the two goes through the cells' narrow
            // corners. A light 60 in above the table needs 24 mm.
            depth: 18.0,
            // The most that fit between the wood sides.
            rings: 6,
            clearance: 0.3,
            flange: 3.0,
            tab_width: 16.0,
            // Clearance for a #6 / 3.5 mm wood screw.
            screw: 4.0,
        }
    }
}

/// A counter-clockwise polygon grown by `d`, or shrunk if `d` is negative,
/// its corners kept sharp.
fn grown(points: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = points.len();
    let outward = |a: DVec2, b: DVec2| dvec2(b.y - a.y, a.x - b.x).normalize();
    (0..n)
        .map(|i| {
            let p = points[i];
            let before = outward(points[(i + n - 1) % n], p);
            let after = outward(p, points[(i + 1) % n]);
            p + (before + after) * (d / (1.0 + before.dot(after)))
        })
        .collect()
}

/// Whether an edge lies at this height.
fn level(edge: &Edge, z: f64) -> bool {
    [edge.middle, edge.ends[0], edge.ends[1]]
        .iter()
        .all(|p| (p.z - z).abs() < 1e-6)
}

fn at_height(profile: Profile, z: f64) -> crate::Placed {
    profile.on(Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    })
}

/// A cell of the honeycomb, before it is turned: its column along x, and its
/// place in that column, which each column to the right starts half a cell
/// higher.
type Cell = (i32, i32);

/// How far the honeycomb is turned, in degrees, from columns of cells across
/// the light. This puts rows of cells along the wood sides.
const TURN: f64 = 30.0;

/// The cells on a cell's six sides, counter-clockwise from the one between
/// its first two corners.
const SIDES: [Cell; 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];

impl Params {
    fn pitch(&self) -> f64 {
        self.cell + self.wall
    }

    fn center(&self, (column, row): Cell) -> DVec2 {
        let (column, row) = (f64::from(column), f64::from(row));
        let center = self.pitch() * dvec2(column * 3_f64.sqrt() / 2.0, row + column / 2.0);
        DVec2::from_angle(TURN.to_radians()).rotate(center)
    }

    /// A cell's corners, out to the middle of the walls around it.
    fn corners(&self, cell: Cell) -> [DVec2; 6] {
        let r = self.pitch() / 3_f64.sqrt();
        [0.0, 60.0, 120.0, 180.0, 240.0, 300.0]
            .map(|turn: f64| self.center(cell) + r * DVec2::from_angle((TURN + turn).to_radians()))
    }

    /// The cells within this many rings of the middle one.
    fn patch(rings: i32) -> Vec<Cell> {
        (-rings..=rings)
            .flat_map(|column| (-rings..=rings).map(move |row| (column, row)))
            .filter(|(column, row)| (column + row).abs() <= rings)
            .collect()
    }

    /// The bumpy outline around those cells, counter-clockwise.
    fn around(&self, rings: i32) -> Vec<DVec2> {
        let key = |p: DVec2| {
            let p = (p * 1e3).round();
            (p.x as i64, p.y as i64)
        };
        let inside =
            |(column, row): Cell| column.abs().max(row.abs()).max((column + row).abs()) <= rings;
        // The sides that no other cell shares, each by where it starts.
        let mut sides = HashMap::new();
        for cell in Self::patch(rings) {
            let corners = self.corners(cell);
            for (k, side) in SIDES.iter().enumerate() {
                if !inside((cell.0 + side.0, cell.1 + side.1)) {
                    sides.insert(key(corners[k]), (corners[k], corners[(k + 1) % 6]));
                }
            }
        }
        // The first corner of a cell at a corner of the patch is on the
        // outline.
        let start = self.corners((rings, 0))[0];
        let mut points = Vec::new();
        let mut at = key(start);
        while let Some((from, to)) = sides.remove(&at) {
            points.push(from);
            at = key(to);
        }
        points
    }

    fn rings(&self) -> i32 {
        self.rings as i32
    }

    /// The outside of the honeycomb's own wall.
    fn body(&self) -> Vec<DVec2> {
        grown(&self.around(self.rings()), self.wall / 2.0)
    }

    /// How far each screw is from the middle of the light.
    fn screw_out(&self) -> f64 {
        (self.interior_width + self.side) / 2.0
    }

    fn screws(&self) -> [DVec2; 2] {
        [-1.0, 1.0].map(|side| side * self.screw_out() * DVec2::Y)
    }

    /// The outside of the flange, with its tabs.
    fn outside(&self) -> Result<Profile, Failed> {
        let (half, out) = (self.tab_width / 2.0, self.screw_out());
        // One bar across the light makes both tabs.
        let bar = Profile::polygon(&[
            dvec2(-half, -out),
            dvec2(half, -out),
            dvec2(half, out),
            dvec2(-half, out),
        ]);
        let mut outside = Profile::polygon(&self.around(self.rings() + 1)).union(&bar)?;
        for at in self.screws() {
            outside = outside.union(&Profile::circle(at, half))?;
        }
        // Shrinking and growing rounds the corners that stick out.
        outside.offset(-FLANGE_ROUND)?.offset(FLANGE_ROUND)
    }

    fn louver(&self, draw: &Draw) -> Result<Solid, Failed> {
        let openings = Self::patch(self.rings()).into_iter().map(|cell| {
            let opening = Profile::polygon(&grown(&self.corners(cell), -self.wall / 2.0));
            opening.regions[0].outline.clone()
        });
        let honeycomb = Profile {
            regions: vec![Region {
                outline: Profile::polygon(&self.body()).regions[0].outline.clone(),
                holes: openings.collect(),
            }],
        };
        let (k, top) = (SMALL_CHAMFER, self.flange);
        let slab = draw
            .up(&self.outside()?, 0.0, top)?
            .chamfer(k, |edge| level(edge, 0.0))?
            .chamfer(EDGE_CHAMFER, |edge| level(edge, top))?;
        // The flange's inside is in the middle of the honeycomb's outer
        // wall, so that the two overlap and share no face.
        let mut cuts = vec![draw.up(
            &Profile::polygon(&self.around(self.rings())),
            -1.0,
            top + 2.0,
        )?];
        for at in self.screws() {
            let circle = |r: f64, z: f64| at_height(Profile::circle(at, r), z);
            let r = self.screw / 2.0;
            // The chamfers go on past the flange's faces, so that the cut
            // doesn't end in either face's plane.
            cuts.push(draw.loft(&[
                circle(r + 2.0 * k, -k),
                circle(r, k),
                circle(r, top - k),
                circle(r + 2.0 * k, top + k),
            ])?);
        }
        slab.cut_all(&cuts)?
            .fuse(&draw.up(&honeycomb, 0.0, self.depth)?)
    }

    /// The wood sides and the bulb.
    fn bought(&self, draw: &Draw) -> Result<Vec<Piece>, Failed> {
        let base = self.flange;
        let (inner, outer) = (
            self.interior_width / 2.0,
            self.interior_width / 2.0 + self.side,
        );
        let half = SIDE_L / 2.0;
        let piece = |solid: Solid, name: String, color: &str| {
            Piece::builder()
                .solid(solid)
                .name(name)
                .color(color)
                .build()
        };
        let mut pieces = Vec::new();
        for (name, from, to) in [("near", -outer, -inner), ("far", inner, outer)] {
            pieces.push(piece(
                draw.block(dvec3(-half, from, base), dvec3(half, to, base + SIDE_H))?,
                format!("{name} wood side"),
                "burlywood",
            ));
        }
        let round = |r: f64, z: f64| at_height(Profile::circle(DVec2::ZERO, r), z);
        pieces.push(piece(
            draw.loft(&[
                round(BULB_D / 2.0, base + BULB_UP),
                round(BULB_D / 4.0, base + BULB_UP + 60.0),
            ])?,
            "bulb".into(),
            "white",
        ));
        Ok(pieces)
    }

    fn check(&self) -> Result<(), Invalid> {
        let wrong = |field: &str, why: &str| {
            Err(Invalid {
                field: field.into(),
                why: why.into(),
            })
        };
        for (field, value) in [
            ("cell", self.cell),
            ("wall", self.wall),
            ("depth", self.depth),
            ("side", self.side),
            ("screw", self.screw),
        ] {
            if value <= 0.0 {
                return wrong(field, "it must be more than nothing");
            }
        }
        if !(1..=12).contains(&self.rings) {
            return wrong("rings", "there are between 1 and 12 rings of cells");
        }
        if self.clearance < 0.0 {
            return wrong("clearance", "the honeycomb would not fit in the light");
        }
        if self.flange <= 2.0 * EDGE_CHAMFER {
            return wrong("flange", "it is too thin for its chamfers");
        }
        if self.depth <= self.flange {
            return wrong("depth", "the honeycomb would not reach above its flange");
        }
        let across = self.body().iter().map(|p| p.y).fold(0.0, f64::max);
        if across + self.clearance > self.interior_width / 2.0 {
            return wrong("rings", "the louver is wider than the light's inside");
        }
        if self.screw + 4.0 > self.tab_width {
            return wrong("screw", "its hole leaves too little of the tab");
        }
        if self.side < self.screw {
            return wrong("side", "the wood is thinner than its screws");
        }
        Ok(())
    }
}

pub struct DiningLightLouver;

impl Project for DiningLightLouver {
    type Params = Params;

    fn name(&self) -> &'static str {
        "dining-light-louver"
    }

    fn description(&self) -> &'static str {
        "A honeycomb louver for each bulb of the dining table light"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        params.check()?;
        let p = params;
        let (louvered, shown) = (p.clone(), p.clone());
        let cutoff = |cell: f64| (cell / p.depth).atan().to_degrees();
        let louver = Object {
            name: "louver".into(),
            description: format!(
                "{} whole cells, which cut off light {:.1} degrees from straight down toward \
                 the sides of the table, and {:.1} along the light. Two screws, {:.1} mm apart, hold it up \
                 under the wood sides. Print one for each bulb",
                Params::patch(p.rings()).len(),
                cutoff(p.cell * 2.0 / 3_f64.sqrt()),
                cutoff(p.cell),
                2.0 * p.screw_out(),
            ),
            draw: Box::new(move |draw| {
                Ok(vec![
                    Piece::builder()
                        .solid(louvered.louver(draw)?)
                        .name("louver")
                        .build(),
                ])
            }),
            count: 1,
            settings: OrcaSettings::default(),
            tuning: Vec::new(),
            skip_audit: vec![Skip::new("The cells' walls are too thin to chamfer", {
                let reach = p.body().iter().map(|p| p.length()).fold(0.0, f64::max);
                move |found, _| found.at.truncate().length() < reach + 0.1
            })],
        };
        Ok(Design {
            objects: vec![louver],
            views: vec![View {
                name: "assembly".into(),
                description: "The louver under one bulb and the light's wood sides".into(),
                uses: vec!["louver".into()],
                arrange: Box::new(move |draw, objects| {
                    let mut pieces = objects["louver"].clone();
                    pieces.extend(shown.bought(draw)?);
                    Ok(pieces)
                }),
            }],
            ..Design::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_outline_goes_once_around_whole_cells() {
        let p = Params::default();
        for rings in 1..=6 {
            let cells = Params::patch(rings).len();
            assert_eq!(cells as i32, 3 * rings * (rings + 1) + 1);
            let points = p.around(rings);
            // Three sides show of each corner cell, and two of each other
            // cell of the outer ring.
            assert_eq!(points.len() as i32, 6 * (2 * rings + 1));
            let n = points.len();
            let area = (0..n)
                .map(|i| points[i].perp_dot(points[(i + 1) % n]))
                .sum::<f64>()
                / 2.0;
            let cell = p.pitch().powi(2) * 3_f64.sqrt() / 2.0;
            assert!((area - cell * cells as f64).abs() < 1e-6, "{rings}: {area}");
        }
    }

    #[test]
    fn what_cant_be_a_louver_names_the_measure() {
        assert!(Params::default().check().is_ok());
        for (params, field) in [
            (json!({"depth": 3}), "depth"),
            (json!({"rings": 7}), "rings"),
            (json!({"side": 1}), "side"),
            (json!({"screw": 14}), "screw"),
            (json!({"flange": 1}), "flange"),
        ] {
            let wrong = crate::DynProject::design(&DiningLightLouver, &params, &Printer::u1());
            assert_eq!(wrong.err().unwrap().field, field, "{params}");
        }
    }
}
