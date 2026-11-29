//! One boolean-heavy part, timed: an n by n grid of cuts, fuses or fillets.
//! bench.py draws the same in build123d, and bench.sh runs both.
//!
//!     cargo run --release --bin bench CASE N

use std::f64::consts::PI;
use std::time::Instant;

use brepkit_math::mat::Mat4;
use brepkit_math::tolerance::Tolerance;
use brepkit_math::vec::{Point3, Vec3};
use brepkit_operations::boolean::{
    BooleanOp, BooleanOptions, boolean, compound_cut, mesh_fallback_count,
};
use brepkit_operations::compound_ops::fuse_all;
use brepkit_operations::extrude::extrude;
use brepkit_operations::measure::solid_volume;
use brepkit_operations::primitives::{make_box, make_cylinder};
use brepkit_operations::transform::transform_solid;
use brepkit_operations::validate::validate_solid;
use brepkit_topology::builder::{make_face_from_wire, make_polygon_wire};
use brepkit_topology::compound::Compound;
use brepkit_topology::explorer::{solid_edges, solid_faces};
use brepkit_topology::{EdgeId, SolidId, Topology};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const PITCH: f64 = 10.0;
const THICK: f64 = 3.0;
const HOLE: f64 = 3.0; // a round hole's radius
const HEX: f64 = 4.0; // a hexagon's, to its corners
const POCKET: f64 = 8.0; // a pocket's side
const FLOOR: f64 = 1.0; // what a pocket leaves under it
const BAR: f64 = 2.0; // a lattice bar's width

fn block(topo: &mut Topology, lo: [f64; 3], hi: [f64; 3]) -> Result<SolidId> {
    let s = make_box(topo, hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2])?;
    transform_solid(topo, s, &Mat4::translation(lo[0], lo[1], lo[2]))?;
    Ok(s)
}

/// Each cell's center.
fn centers(n: usize) -> impl Iterator<Item = (f64, f64)> {
    (0..n).flat_map(move |i| {
        (0..n).map(move |j| ((i as f64 + 0.5) * PITCH, (j as f64 + 0.5) * PITCH))
    })
}

fn hexagon(x: f64, y: f64, z: f64) -> Vec<Point3> {
    (0..6)
        .map(|k| {
            let a = f64::from(k) * PI / 3.0;
            Point3::new(x + HEX * a.cos(), y + HEX * a.sin(), z)
        })
        .collect()
}

fn ends(topo: &Topology, e: EdgeId) -> Result<(Point3, Point3)> {
    let edge = topo.edge(e)?;
    Ok((topo.vertex(edge.start())?.point(), topo.vertex(edge.end())?.point()))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Rounds edges: with the v2 engine, as the older `fillet::fillet` (now
/// deprecated) returns an invalid tray without saying so.
fn round(topo: &mut Topology, solid: SolidId, edges: &[EdgeId], r: f64) -> Result<SolidId> {
    let done = brepkit_operations::blend_ops::fillet_v2(topo, solid, edges, r)?;
    if done.is_partial {
        return Err(format!("{} of {} edges not rounded", done.failed.len(), edges.len()).into());
    }
    Ok(done.solid)
}

/// The part, and its volume where that's known.
fn draw(topo: &mut Topology, case: &str, n: usize) -> Result<(SolidId, Option<f64>)> {
    let tol = Tolerance::new().linear;
    let side = n as f64 * PITCH;
    let cells = (n * n) as f64;
    let plate = |topo: &mut Topology| block(topo, [0.0; 3], [side, side, THICK]);
    let up = Vec3::new(0.0, 0.0, 1.0);
    let (what, how) = case.split_once('-').ok_or("CASE is WHAT-HOW")?;

    // What's cut from the plate, and what each takes.
    let tools = |topo: &mut Topology| -> Result<(Vec<SolidId>, f64)> {
        let mut tools = Vec::new();
        for (x, y) in centers(n) {
            tools.push(match what {
                "cyl" => {
                    let c = make_cylinder(topo, HOLE, THICK + 2.0)?;
                    transform_solid(topo, c, &Mat4::translation(x, y, -1.0))?;
                    c
                }
                "hex" => {
                    let wire = make_polygon_wire(topo, &hexagon(x, y, -1.0), tol)?;
                    let face = make_face_from_wire(topo, wire)?;
                    extrude(topo, face, up, THICK + 2.0)?
                }
                _ => {
                    let h = POCKET / 2.0;
                    block(topo, [x - h, y - h, FLOOR], [x + h, y + h, THICK + 1.0])?
                }
            });
        }
        let each = match what {
            "cyl" => PI * HOLE * HOLE * THICK,
            "hex" => 1.5 * 3f64.sqrt() * HEX * HEX * THICK,
            _ => POCKET * POCKET * (THICK - FLOOR),
        };
        Ok((tools, each))
    };

    match (what, how) {
        // One at a time, each from what the last left.
        ("cyl" | "hex" | "pocket", "seq") => {
            let (tools, each) = tools(topo)?;
            let mut solid = plate(topo)?;
            for t in tools {
                solid = boolean(topo, BooleanOp::Cut, solid, t)?;
            }
            Ok((solid, Some(side * side * THICK - cells * each)))
        }
        // All in one cut.
        ("cyl" | "hex" | "pocket", "batch") => {
            let (tools, each) = tools(topo)?;
            let solid = plate(topo)?;
            let solid = compound_cut(topo, solid, &tools, BooleanOptions::default())?;
            Ok((solid, Some(side * side * THICK - cells * each)))
        }
        // No booleans: the plate's face with the holes in it, extruded.
        ("hex", "face") => {
            let outline = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)]
                .map(|(x, y)| Point3::new(x, y, 0.0));
            let wire = make_polygon_wire(topo, &outline, tol)?;
            let face = make_face_from_wire(topo, wire)?;
            for (x, y) in centers(n) {
                let hole = make_polygon_wire(topo, &hexagon(x, y, 0.0), tol)?;
                topo.face_mut(face)?.inner_wires_mut().push(hole);
            }
            let each = 1.5 * 3f64.sqrt() * HEX * HEX * THICK;
            Ok((extrude(topo, face, up, THICK)?, Some(side * side * THICK - cells * each)))
        }
        // A tray: the pockets, their corners rounded, then their floors.
        ("tray", "fillet") => {
            let (tools, _) = tools(topo)?;
            let solid = plate(topo)?;
            let solid = compound_cut(topo, solid, &tools, BooleanOptions::default())?;
            let inside = |p: Point3| p.x() > 0.5 && p.x() < side - 0.5 && p.y() > 0.5 && p.y() < side - 0.5;
            let mut corners = Vec::new();
            for e in solid_edges(topo, solid)? {
                let (a, b) = ends(topo, e)?;
                if near(a.x(), b.x()) && near(a.y(), b.y()) && !near(a.z(), b.z()) && inside(a) {
                    corners.push(e);
                }
            }
            let solid = round(topo, solid, &corners, 2.0)?;
            let mut floors = Vec::new();
            for e in solid_edges(topo, solid)? {
                let (a, b) = ends(topo, e)?;
                if near(a.z(), FLOOR) && near(b.z(), FLOOR) {
                    floors.push(e);
                }
            }
            eprintln!("  {} corners, {} floor edges", corners.len(), floors.len());
            Ok((round(topo, solid, &floors, 0.5)?, None))
        }
        // A lattice: n bars each way, crossing, their tops and bottoms level.
        ("lattice", _) => {
            let mut bars = Vec::new();
            for k in 0..n {
                let c = (k as f64 + 0.5) * PITCH;
                let (lo, hi) = (c - BAR / 2.0, c + BAR / 2.0);
                bars.push(block(topo, [0.0, lo, 0.0], [side, hi, THICK])?);
                bars.push(block(topo, [lo, 0.0, 0.0], [hi, side, THICK])?);
            }
            let solid = if how == "seq" {
                let mut solid = bars[0];
                for &b in &bars[1..] {
                    solid = boolean(topo, BooleanOp::Fuse, solid, b)?;
                }
                solid
            } else {
                let all = topo.add_compound(Compound::new(bars));
                fuse_all(topo, all)?
            };
            let volume = 2.0 * n as f64 * side * BAR * THICK - cells * BAR * BAR * THICK;
            Ok((solid, Some(volume)))
        }
        _ => Err(format!("no case {case}").into()),
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let (case, n) = (args[1].as_str(), args[2].parse::<usize>()?);
    let mut topo = Topology::new();
    let before = mesh_fallback_count();
    let start = Instant::now();
    let drawn = draw(&mut topo, case, n);
    let seconds = start.elapsed().as_secs_f64();
    let head = format!(r#""kernel": "brepkit", "case": "{case}", "n": {n}, "seconds": {seconds:.4}"#);
    match drawn {
        Ok((solid, expect)) => {
            let volume = solid_volume(&topo, solid, 0.005)?;
            let valid = validate_solid(&topo, solid)?.is_valid();
            let faces = solid_faces(&topo, solid)?.len();
            let expect = expect.map_or("null".into(), |v| format!("{v:.6}"));
            println!(
                r#"{{{head}, "volume": {volume:.6}, "expect": {expect}, "valid": {valid}, "faces": {faces}, "fallbacks": {}}}"#,
                mesh_fallback_count() - before
            );
        }
        Err(e) => println!(r#"{{{head}, "error": {:?}}}"#, e.to_string()),
    }
    Ok(())
}
