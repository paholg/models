//! Bin trays: rows of bins, each scooped to slide its tiles out on, and the
//! icons inlaid in their fronts.

use std::f64::consts::PI;

use glam::{DVec2, DVec3, dvec2, dvec3};

use super::{FLOOR_T, MAX_FILL, SCOOP_MAX, SCOOP_MIN, TILE_T, WALL};
use crate::designs::tray::{CHAMFER_OUT, FILLET_R, RIM_C, block, carve, rim, well, well_across};
use crate::{Draw, Failed, Plane, Profile, Solid};

// Icons: a tile's cells as (col, row), col across, drawn on an `ICON_CELL`
// grid in `ICON_LINE` wide lines, centered. A grid is outlined squares, and
// money, a coin, linked octagons.

const ICON_CELL: f64 = 4.0;
const ICON_LINE: f64 = 0.8;
/// Inlaid `ICON_D` deep, `ICON_TOP` below the rim.
pub const ICON_D: f64 = 0.4;
const ICON_TOP: f64 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Grid,
    Coin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    pub kind: IconKind,
    pub cells: Vec<(u32, u32)>,
}

fn cells(c: u32, r: u32) -> Vec<(u32, u32)> {
    (0..r).flat_map(|y| (0..c).map(move |x| (x, y))).collect()
}

pub fn grid(c: u32, r: u32) -> Icon {
    Icon {
        kind: IconKind::Grid,
        cells: cells(c, r),
    }
}

pub fn coin(c: u32, r: u32) -> Icon {
    Icon {
        kind: IconKind::Coin,
        cells: cells(c, r),
    }
}

pub fn u_icon() -> Icon {
    Icon {
        kind: IconKind::Grid,
        cells: vec![(0, 0), (1, 0), (2, 0), (0, 1), (2, 1)],
    }
}

fn square(center: DVec2, side: f64) -> Profile {
    let half = DVec2::splat(side / 2.0);
    let (lo, hi) = (center - half, center + half);
    Profile::polygon(&[lo, dvec2(hi.x, lo.y), hi, dvec2(lo.x, hi.y)])
}

/// Its flats `across` apart, and facing along x and y.
fn octagon(center: DVec2, across: f64) -> Profile {
    let r = across / 2.0 / (PI / 8.0).cos();
    let corners: Vec<DVec2> = (0..8)
        .map(|i| center + r * DVec2::from_angle((22.5 + 45.0 * f64::from(i)).to_radians()))
        .collect();
    Profile::polygon(&corners)
}

impl Icon {
    fn size(&self) -> (u32, u32) {
        let across = self.cells.iter().map(|c| c.0).max().unwrap_or(0) + 1;
        let up = self.cells.iter().map(|c| c.1).max().unwrap_or(0) + 1;
        (across, up)
    }

    /// About the origin.
    pub fn sketch(&self) -> Result<Profile, Failed> {
        let (nx, ny) = self.size();
        let (k, w) = (ICON_CELL, ICON_LINE);
        let mut all = Profile::default();
        for &(c, r) in &self.cells {
            let at = dvec2(
                (f64::from(c) - f64::from(nx) / 2.0 + 0.5) * k,
                (f64::from(r) - f64::from(ny) / 2.0 + 0.5) * k,
            );
            let ring = match self.kind {
                IconKind::Grid => square(at, k + w).difference(&square(at, k - w))?,
                // Flat to flat one cell, so neighbors share an edge.
                IconKind::Coin => octagon(at, k + w).difference(&octagon(at, k - w))?,
            };
            all = all.union(&ring)?;
        }
        Ok(all)
    }

    /// Its middle's height, on a tray h tall.
    pub fn z(&self, h: f64) -> f64 {
        h - ICON_TOP - (f64::from(self.size().1) * ICON_CELL + ICON_LINE) / 2.0
    }

    /// As it is in a tray's front face, centered on x there, on a tray h
    /// tall: across, and up.
    fn on_front(&self, x: f64, h: f64) -> Result<Profile, Failed> {
        Ok(self.sketch()?.moved(dvec2(x, self.z(h))))
    }
}

/// What's drawn across and up, in from the face at `y`, `deep`: from `out`
/// outside it.
pub fn into_front(
    draw: &Draw,
    shape: &Profile,
    y: f64,
    deep: f64,
    out: f64,
) -> Result<Solid, Failed> {
    let plane = Plane {
        origin: dvec3(0.0, y - out, 0.0),
        x: DVec3::X,
        y: DVec3::Z,
    };
    // Its normal is out of the face.
    draw.extrude(&shape.clone().on(plane), -(deep + out))
}

/// A bin in a tray: `width` none shares what's left of its row equally. Its
/// tiles' footprint sizes its scoops and the check on how full it is. With
/// an icon, a bin in the front row shows it on the tray's front face.
#[derive(Debug, Clone, PartialEq)]
pub struct Bin {
    pub name: String,
    pub width: Option<f64>,
    pub tile: [f64; 2],
    pub count: u32,
    pub icon: Option<Icon>,
    /// Its back wall square, wherever the tray scoops its back walls.
    pub front_only: bool,
}

impl Bin {
    pub fn new(name: &str, width: Option<f64>, tile: [f64; 2]) -> Self {
        Self {
            name: name.into(),
            width,
            tile,
            count: 0,
            icon: None,
            front_only: false,
        }
    }

    pub fn of(mut self, count: u32, icon: Icon) -> Self {
        (self.count, self.icon) = (count, Some(icon));
        self
    }
}

/// A row of bins: `depth` none shares what's left of the tray.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub depth: Option<f64>,
    pub bins: Vec<Bin>,
}

/// Each of sizes, a none sharing what's left of the room equally, with a
/// wall of `walls` between each and round them all.
fn shares(sizes: &[Option<f64>], room: f64, walls: f64) -> Vec<f64> {
    let fixed: f64 = sizes.iter().flatten().sum();
    let n = sizes.iter().filter(|s| s.is_none()).count().max(1);
    let fill = (room - walls * (sizes.len() + 1) as f64 - fixed) / n as f64;
    sizes.iter().map(|s| s.unwrap_or(fill)).collect()
}

/// A bin where it is in its tray: its row, and its corner and size.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed<'a> {
    pub row: usize,
    pub bin: &'a Bin,
    pub at: DVec2,
    pub size: DVec2,
}

/// A tray of bins, x by y, h tall, from the origin. Every bin's scoop has
/// the radius `scoop`, or if none one that leaves its tile room to lie
/// flat, within `SCOOP_MIN` and `SCOOP_MAX`. `back` scoops the back walls
/// too; `sides` scoops the left and right walls instead of the front and
/// back.
#[derive(Debug, Clone, PartialEq)]
pub struct Tray {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub rows: Vec<Row>,
    pub scoop: Option<f64>,
    pub back: bool,
    pub sides: bool,
    pub wall: f64,
    pub rim: f64,
    /// The chamfer on the body's top edges.
    pub top: f64,
    /// Its tiles are thrown in loose, so it says if they'd be packed tight.
    pub loose: bool,
}

impl Tray {
    pub fn new(name: &str, size: [f64; 2], h: f64, rows: Vec<Row>) -> Self {
        Self {
            name: name.into(),
            x: size[0],
            y: size[1],
            h,
            rows,
            scoop: None,
            back: false,
            sides: false,
            wall: WALL,
            rim: RIM_C,
            top: CHAMFER_OUT,
            loose: true,
        }
    }

    pub fn bins(&self) -> Vec<Placed<'_>> {
        let depths: Vec<Option<f64>> = self.rows.iter().map(|r| r.depth).collect();
        let mut out = Vec::new();
        let mut y = self.wall;
        for (i, (row, d)) in self
            .rows
            .iter()
            .zip(shares(&depths, self.y, self.wall))
            .enumerate()
        {
            let widths: Vec<Option<f64>> = row.bins.iter().map(|b| b.width).collect();
            let mut x = self.wall;
            for (bin, w) in row.bins.iter().zip(shares(&widths, self.x, self.wall)) {
                out.push(Placed {
                    row: i,
                    bin,
                    at: dvec2(x, y),
                    size: dvec2(w, d),
                });
                x += w + self.wall;
            }
            y += d + self.wall;
        }
        out
    }

    pub fn scoop_for(&self, depth: f64, tile: f64) -> f64 {
        self.scoop
            .unwrap_or_else(|| (depth - tile).clamp(SCOOP_MIN, SCOOP_MAX))
    }

    /// What to cut for its bins, the tray's corner at `at`.
    pub fn cuts(&self, draw: &Draw, at: DVec2) -> Result<Vec<Solid>, Failed> {
        let mut out = Vec::new();
        for b in self.bins() {
            let (corner, w, d) = (at + b.at, b.size.x, b.size.y);
            let hollow = if self.sides {
                let s = self.scoop_for(w, b.bin.tile[0]);
                well_across(draw, corner, d, w, FLOOR_T, self.h, s, s)?
            } else {
                let s = self.scoop_for(d, b.bin.tile[1]);
                let back = if self.back && !b.bin.front_only {
                    s
                } else {
                    0.0
                };
                well(draw, corner, w, d, FLOOR_T, self.h, s, back)?
            };
            out.push(hollow);
            out.push(rim(draw, corner, w, d, self.h, self.rim, FILLET_R)?);
        }
        Ok(out)
    }

    /// Its front row's icons, as they are in its front face, the tray's
    /// corner at x.
    pub fn icons(&self, x: f64) -> Result<Vec<Profile>, Failed> {
        let mut out = Vec::new();
        for b in self.bins() {
            if let (0, Some(icon)) = (b.row, &b.bin.icon) {
                out.push(icon.on_front(x + b.at.x + b.size.x / 2.0, self.h)?);
            }
        }
        Ok(out)
    }

    /// Which bins would be packed tight with their tiles thrown in.
    pub fn tight(&self) -> Vec<String> {
        let mut out = Vec::new();
        for b in self.bins() {
            if b.bin.count == 0 || !self.loose {
                continue;
            }
            let (w, d) = (b.size.x, b.size.y);
            let s = self.scoop_for(d, b.bin.tile[1]);
            let scoops = if self.back { 2.0 } else { 1.0 } * (1.0 - PI / 4.0) * s * s * w;
            let room = w * d * (self.h - FLOOR_T) - scoops;
            let fill = f64::from(b.bin.count) * b.bin.tile[0] * b.bin.tile[1] * TILE_T / room;
            if fill > MAX_FILL {
                out.push(format!(
                    "{} {} is {:.0}% full",
                    self.name,
                    b.bin.name,
                    100.0 * fill
                ));
            }
        }
        out
    }

    /// The tray, less its bins and its icons' pockets.
    pub fn body(&self, draw: &Draw) -> Result<Solid, Failed> {
        let mut cuts = self.cuts(draw, DVec2::ZERO)?;
        cuts.extend(icon_cuts(draw, &self.icons(0.0)?)?);
        carve(block(draw, self.x, self.y, self.h, self.top)?, &cuts)
    }

    /// Its icons, inlaid.
    pub fn inlays(&self, draw: &Draw) -> Result<Solid, Failed> {
        inlays(draw, &self.icons(0.0)?)
    }
}

/// What to cut from a tray's front for these icons, which runs on out of
/// the face.
pub fn icon_cuts(draw: &Draw, icons: &[Profile]) -> Result<Vec<Solid>, Failed> {
    let mut cuts = Vec::new();
    for icon in icons {
        // In strips: brepkit won't cut with a tool with more than four
        // holes, which a grid of six cells has.
        for strip in icon.strips(0.1)? {
            cuts.push(into_front(draw, &strip, 0.0, ICON_D, 1.0)?);
        }
    }
    Ok(cuts)
}

/// These icons, in a tray's front face.
pub fn inlays(draw: &Draw, icons: &[Profile]) -> Result<Solid, Failed> {
    let all = Profile {
        regions: icons.iter().flat_map(|i| i.regions.clone()).collect(),
    };
    into_front(draw, &all, 0.0, ICON_D, 0.0)
}
