//! The special tiles' boards: a pocket per tile, the forge tiles on their
//! own board. Their layout is special_layout.json, which pack_special.py
//! writes from manifest.md.

use glam::{DVec2, DVec3, dvec2, dvec3};
use serde::Deserialize;

use super::{INNER, SPECIAL_FLOOR, SPECIAL_H, TILE_T, TILT_D, UNIT};
use crate::designs::tray::{CHAMFER_OUT, RIM_C, carve, flare, rect, slab};
use crate::{Draw, Failed, Outline, Plane, Profile, Region, Segment, Solid, svg_path};

const LAYOUT: &str = include_str!("../../../../../games/feast-for-odin/special_layout.json");
const FORGE: &str = include_str!("../../../../../games/feast-for-odin/forge.svg");

/// Pocket depth: the tiles sit flush with the top.
const POCKET_D: f64 = TILE_T;
const POCKET_CLEAR: f64 = 0.4;
/// Under the ends of each tile the pocket floor drops by `TILT_D`, for
/// `TILT_A` in from the tile's edge: press there and the far end tips up to
/// grab. The tip angle goes as `TILT_D` / `TILT_A` (about 18 degrees), so
/// they scale together.
const TILT_A: f64 = 7.0;
/// The step down is an S: rounded over at the top, where the tile pivots,
/// and filleted at the bottom.
const TILT_R: f64 = 1.1;
/// A side of a tile can be a press end if the tile is at least this many
/// cells long that way, for leverage, and its center of mass is
/// `TILT_BALANCE` clear of the drop, so it rests flat. So most tiles tip
/// from any side, a bar from either end.
const TILT_MIN_CELLS: i32 = 2;
const TILT_BALANCE: f64 = 2.0;
/// The pocket floors, both levels and the step between, are their own
/// color this deep.
const FLOOR_SKIN: f64 = 0.4;
/// The forge board's icon, inlaid in its top face: width, depth, and
/// middle.
const FORGE_ICON_W: f64 = 32.0;
pub const FORGE_ICON_D: f64 = 0.6;
const FORGE_ICON_AT: [f64; 2] = [45.0, 28.0];

const _: () = assert!(TILT_R <= TILT_D / 2.0);

#[derive(Deserialize)]
struct Layout {
    corner_r: f64,
    boards: Boards,
}

#[derive(Deserialize)]
struct Boards {
    forge: Packed,
    others: Packed,
}

#[derive(Deserialize)]
struct Packed {
    size: [f64; 2],
    tiles: Vec<PackedTile>,
}

#[derive(Deserialize)]
struct PackedTile {
    cells: Vec<[i32; 2]>,
    at: [f64; 2],
}

/// A special tile's pocket: its cells, as (col, row), and its cell origin,
/// on its board.
struct Tile {
    cells: Vec<[i32; 2]>,
    at: DVec2,
}

/// A side of a tile's bounding box.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
    Front,
    Back,
}

impl Tile {
    /// Its cells across, and up.
    fn cells_each_way(&self) -> [i32; 2] {
        [0, 1].map(|k| self.cells.iter().map(|c| c[k]).max().unwrap_or(0) + 1)
    }

    fn size(&self) -> DVec2 {
        let [x, y] = self.cells_each_way();
        dvec2(f64::from(x), f64::from(y)) * UNIT
    }

    /// Its outline: outside corners rounded by the clearance, inside
    /// corners sharp.
    fn pocket(&self) -> Result<Profile, Failed> {
        let mut squares = Profile::default();
        for cell in &self.cells {
            let corner = self.at + dvec2(f64::from(cell[0]), f64::from(cell[1])) * UNIT;
            squares = squares.union(&rect(corner.x, corner.y, corner.x + UNIT, corner.y + UNIT))?;
        }
        squares.offset(POCKET_CLEAR)
    }

    /// Which sides of its bounding box are press ends.
    fn press_ends(&self) -> Vec<Side> {
        let n = self.cells_each_way();
        let count = self.cells.len() as f64;
        let ends = |k: usize, low: Side, high: Side| {
            let com = self
                .cells
                .iter()
                .map(|c| (f64::from(c[k]) + 0.5) * UNIT)
                .sum::<f64>()
                / count;
            let ok = n[k] >= TILT_MIN_CELLS;
            let far = f64::from(n[k]) * UNIT - TILT_A - TILT_BALANCE;
            let mut ends = Vec::new();
            if ok && com >= TILT_A + TILT_BALANCE {
                ends.push(low);
            }
            if ok && com <= far {
                ends.push(high);
            }
            ends
        };
        // In the order left, right, front, back.
        [
            ends(0, Side::Left, Side::Right),
            ends(1, Side::Front, Side::Back),
        ]
        .concat()
    }

    /// Where its floor drops: a strip along each press end.
    fn bands(&self) -> Result<Profile, Failed> {
        let size = self.size();
        let mut all = Profile::default();
        for side in self.press_ends() {
            let strip = match side {
                Side::Left => rect(-1.0, -1.0, TILT_A, size.y + 1.0),
                Side::Right => rect(size.x - TILT_A, -1.0, size.x + 1.0, size.y + 1.0),
                Side::Front => rect(-1.0, -1.0, size.x + 1.0, TILT_A),
                Side::Back => rect(-1.0, size.y - TILT_A, size.x + 1.0, size.y + 1.0),
            };
            all = all.union(&strip.moved(self.at))?;
        }
        Ok(all)
    }

    /// What cuts the drops, from their floor at z, along each press end:
    /// the tile's edge at the pocket's clearance, the S of the step
    /// `TILT_A` in. Past its own pocket's ends, and up out of it.
    fn drops(&self, draw: &Draw, z: f64) -> Result<Vec<Solid>, Failed> {
        let size = self.size();
        let mut cuts = Vec::new();
        for side in self.press_ends() {
            // Where the step's section is drawn from, which way in is, and
            // how far along the end it's drawn.
            let (from, inward, length) = match side {
                Side::Left => (dvec2(0.0, size.y + 1.0), DVec2::X, size.y + 2.0),
                Side::Right => (dvec2(size.x, -1.0), -DVec2::X, size.y + 2.0),
                Side::Front => (dvec2(-1.0, 0.0), DVec2::Y, size.x + 2.0),
                Side::Back => (dvec2(size.x + 1.0, size.y), -DVec2::Y, size.x + 2.0),
            };
            let plane = Plane {
                origin: (self.at + from).extend(z),
                x: inward.extend(0.0),
                y: DVec3::Z,
            };
            // Along the end, the way that keeps the tile on its left.
            let along = dvec3(inward.y, -inward.x, 0.0);
            let way = plane.normal().dot(along).signum();
            cuts.push(draw.extrude(&tilt_profile().on(plane), way * length)?);
        }
        Ok(cuts)
    }
}

/// The drop's section: the tile's edge at x = 0, the drop's floor at y = 0
/// and the pocket's at y = `TILT_D`; past that, up into the pocket.
fn tilt_profile() -> Profile {
    let r = TILT_R;
    // The step's wall.
    let w = TILT_A - r;
    let line = |x: f64, y: f64| Segment::Line { to: dvec2(x, y) };
    let outline = Outline {
        start: dvec2(-1.0, 0.0),
        segments: vec![
            line(w - r, 0.0),
            Segment::Arc {
                to: dvec2(w, r),
                center: dvec2(w - r, r),
                clockwise: false,
            },
            Segment::Arc {
                to: dvec2(TILT_A, TILT_D),
                center: dvec2(w + r, r),
                clockwise: true,
            },
            line(TILT_A, TILT_D + 1.0),
            line(-1.0, TILT_D + 1.0),
            line(-1.0, 0.0),
        ],
    };
    Profile {
        regions: vec![Region {
            outline,
            holes: Vec::new(),
        }],
    }
}

fn level(z: f64) -> Plane {
    Plane {
        origin: z * DVec3::Z,
        ..Plane::XY
    }
}

/// Each part of a shape on its own.
fn parts(shape: &Profile) -> impl Iterator<Item = Profile> + '_ {
    shape.regions.iter().map(|region| Profile {
        regions: vec![region.clone()],
    })
}

/// A board with a pocket for each tile, flush, and the pocket floors'
/// skin: under each pocket, `FLOOR_SKIN` deep below the drops and the rest
/// of its floor, and all of the step between them. `inlays` are cut from
/// its top, for its icon. Its body and its floors.
fn special_board(
    draw: &Draw,
    size: [f64; 2],
    r: f64,
    tiles: &[Tile],
    inlays: Option<&Profile>,
) -> Result<[Solid; 2], Failed> {
    let h = SPECIAL_H;
    let z_drop = h - POCKET_D - TILT_D;
    let z_skin = z_drop - FLOOR_SKIN;
    let z_rest = h - POCKET_D - FLOOR_SKIN;
    let mut cuts = Vec::new();
    let mut rims = Vec::new();
    let mut floors = Vec::new();
    for tile in tiles {
        let pocket = tile.pocket()?;
        let bands = tile.bands()?;
        let drops = pocket.intersection(&bands)?;
        // The body's pocket: where the floor drops, from under its skin,
        // and then all of it from under the rest's. brepkit cuts the
        // deeper first.
        for drop in parts(&drops) {
            cuts.push(draw.up(&drop, z_skin, h)?);
        }
        cuts.push(draw.up(&pocket, z_rest, h)?);
        // The pocket's rim.
        rims.push(flare(draw, &pocket, RIM_C, level(h), -1.0)?);
        // Its floors: all of the pocket from under the drops' skin up to
        // the tile, less what's under the rest's skin, and less the drops.
        let [low, high] = pocket.bounds();
        let around = rect(low.x - 1.0, low.y - 1.0, high.x + 1.0, high.y + 1.0);
        let mut under = Vec::new();
        for rest in parts(&around.difference(&bands)?) {
            under.push(draw.up(&rest, z_skin - 1.0, z_rest - z_skin + 1.0)?);
        }
        under.extend(tile.drops(draw, z_drop)?);
        let floor = draw.up(&pocket, z_skin, TILT_D + FLOOR_SKIN)?;
        floors.push(carve(floor, &under)?);
    }
    cuts.extend(rims);
    if let Some(inlays) = inlays {
        for inlay in inlays.strips(0.05)? {
            cuts.push(draw.up(&inlay, h - FORGE_ICON_D, 1.0)?);
        }
    }
    // Its corners rounded last, from a blank that's square: brepkit won't
    // cut a second pocket in a top whose edge is a wide arc, wherever the
    // pocket comes outside the arc's chord.
    let (blank, round) = board(draw, size, r)?;
    cuts.extend(round);
    Ok([carve(blank, &cuts)?, draw.fuse(&floors)?])
}

/// A board, its corners rounded by r, which can be half its width, and its
/// edges chamfered top and bottom: as a blank with square corners, and what
/// cuts those round, chamfers and all.
fn board(draw: &Draw, size: [f64; 2], r: f64) -> Result<(Solid, Vec<Solid>), Failed> {
    let ([x, y], h, c) = (size, SPECIAL_H, CHAMFER_OUT);
    // Round at both ends: so past them, for the rounding to cut all its
    // end off.
    let ends = x <= 2.0 * r + 1e-9;
    let past = if ends { 5.0 } else { 0.0 };
    let blank = slab(draw, &rect(0.0, -past, x, y + past), h, c, c)?;
    // Beyond a round of radius q about a point, in the quarter this way
    // from it, or the half, at an end: out to past the blank.
    let beyond = |center: DVec2, way: DVec2, q: f64| {
        let far = r + past + 1.0;
        let from = center + q * way.x * DVec2::X;
        // Out, round the outside, and back in to where the round ends: a
        // quarter on, or at an end a half.
        let mut points = vec![center + far * way.x * DVec2::X, center + far * way];
        let to = if ends {
            points.push(center + far * dvec2(-way.x, way.y));
            points.push(center - far * way.x * DVec2::X);
            center - q * way.x * DVec2::X
        } else {
            points.push(center + far * way.y * DVec2::Y);
            center + q * way.y * DVec2::Y
        };
        points.push(to);
        let mut segments: Vec<Segment> =
            points.into_iter().map(|to| Segment::Line { to }).collect();
        segments.push(Segment::Arc {
            to: from,
            center,
            clockwise: way.x * way.y > 0.0,
        });
        let outline = Outline {
            start: from,
            segments,
        };
        Profile {
            regions: vec![Region {
                outline,
                holes: Vec::new(),
            }],
        }
    };
    let corners: Vec<(DVec2, DVec2)> = if ends {
        vec![
            (dvec2(r, y - r), dvec2(1.0, 1.0)),
            (dvec2(r, r), dvec2(-1.0, -1.0)),
        ]
    } else {
        [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .into_iter()
            .map(|(sx, sy)| {
                let center = dvec2(
                    if sx > 0.0 { x - r } else { r },
                    if sy > 0.0 { y - r } else { r },
                );
                (center, dvec2(sx, sy))
            })
            .collect()
    };
    let mut round = Vec::new();
    for (center, way) in corners {
        let at = |q: f64, z: f64| beyond(center, way, q).on(level(z));
        round.push(draw.loft(&[at(r - c, 0.0), at(r, c), at(r, h - c), at(r - c, h)])?);
    }
    Ok((blank, round))
}

fn layout() -> Result<Layout, Failed> {
    serde_json::from_str(LAYOUT).map_err(|e| Failed {
        doing: "special layout",
        why: e.to_string(),
    })
}

/// A packed board's tiles, on a board of this size: centered.
fn tiles(packed: &Packed, size: [f64; 2]) -> Vec<Tile> {
    let at = dvec2(size[0] - packed.size[0], size[1] - packed.size[1]) / 2.0;
    packed
        .tiles
        .iter()
        .map(|tile| Tile {
            cells: tile.cells.clone(),
            at: at + DVec2::from(tile.at),
        })
        .collect()
}

/// The forge board's size: as long as its tiles' packing, and as deep as
/// the box, so it can't slide.
pub fn forge_size() -> Result<[f64; 2], Failed> {
    Ok([layout()?.boards.forge.size[0], INNER[1]])
}

/// The others' board takes what the forge's leaves of the box's length, so
/// the layer is as long as the rest.
pub fn others_size() -> Result<[f64; 2], Failed> {
    let size = [INNER[0] - forge_size()?[0], INNER[1]];
    if size[0] < layout()?.boards.others.size[0] {
        return Err(Failed {
            doing: "special layout",
            why: "the special boards are too long for the box".into(),
        });
    }
    Ok(size)
}

/// forge.svg's two colors, by id, "black" and "orange": centered on
/// `FORGE_ICON_AT`, `FORGE_ICON_W` wide, and turned half round.
fn forge_icon() -> Result<[Profile; 2], Failed> {
    let read = |id: &str| {
        svg_path(FORGE, id).map_err(|why| Failed {
            doing: "forge icon",
            why,
        })
    };
    let parts = [read("black")?, read("orange")?];
    let low = parts[0].bounds()[0].min(parts[1].bounds()[0]);
    let high = parts[0].bounds()[1].max(parts[1].bounds()[1]);
    let scale = FORGE_ICON_W / (high.x - low.x);
    Ok(parts.map(|part| {
        part.moved(-(low + high) / 2.0)
            .scaled(DVec2::splat(scale))
            .turned(180.0)
            .moved(DVec2::from(FORGE_ICON_AT))
    }))
}

/// The forge's board, its pocket floors, and its icon's two colors: the
/// tongs' handles, and their jaws and the rock.
pub fn special_forge(draw: &Draw) -> Result<[Solid; 4], Failed> {
    let layout = layout()?;
    let size = forge_size()?;
    let [handles, jaws] = forge_icon()?;
    let icon = Profile {
        regions: [handles.regions.clone(), jaws.regions.clone()].concat(),
    };
    let [body, floors] = special_board(
        draw,
        size,
        layout.corner_r,
        &tiles(&layout.boards.forge, size),
        Some(&icon),
    )?;
    let top = SPECIAL_H - FORGE_ICON_D;
    Ok([
        body,
        floors,
        draw.up(&handles, top, FORGE_ICON_D)?,
        draw.up(&jaws, top, FORGE_ICON_D)?,
    ])
}

pub fn special_others(draw: &Draw) -> Result<[Solid; 2], Failed> {
    let layout = layout()?;
    let size = others_size()?;
    special_board(
        draw,
        size,
        layout.corner_r,
        &tiles(&layout.boards.others, size),
        None,
    )
}

const _: () = assert!(SPECIAL_H == SPECIAL_FLOOR + TILT_D + POCKET_D);
