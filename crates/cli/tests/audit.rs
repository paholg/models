//! The audit, of blocks drawn in brepkit: what it finds, puts together and
//! passes over.

use std::collections::BTreeMap;

use generator::{
    Design, Draw, Failed, Invalid, Kind, Object, OrcaSettings, Outputs, Piece, Placement, Printer,
    Profile, Project, Request, Skip, Solid, generate,
};
use glam::{DVec2, DVec3};
use kernel_brepkit::Brepkit;
use serde_json::Value;

/// From the origin.
fn block(draw: &Draw, size: DVec3) -> Result<Solid, Failed> {
    let base = Profile::polygon(&[
        DVec2::ZERO,
        DVec2::new(size.x, 0.0),
        DVec2::new(size.x, size.y),
        DVec2::new(0.0, size.y),
    ]);
    draw.extrude(&base.on(generator::Plane::XY), size.z)
}

fn piece(solid: Solid, at: DVec3) -> Piece {
    Piece::builder()
        .solid(solid)
        .name("block")
        .at(Placement::moved(at))
        .build()
}

fn object(name: &str, skip: Vec<Skip>, draw: Box<generator::DrawFn>) -> Object {
    Object {
        name: name.into(),
        description: String::new(),
        draw,
        count: 1,
        settings: OrcaSettings::default(),
        tuning: Vec::new(),
        skip_audit: skip,
    }
}

struct Blocks;

impl Project for Blocks {
    type Params = ();

    fn name(&self) -> &'static str {
        "blocks"
    }

    fn description(&self) -> &'static str {
        "Blocks to audit"
    }

    fn design(&self, _: &(), _: &Printer) -> Result<Design, Invalid> {
        let size = DVec3::new(20.0, 10.0, 5.0);
        let sharp = move |draw: &Draw| Ok(vec![piece(block(draw, size)?, DVec3::ZERO)]);
        let eased = move |draw: &Draw| {
            let solid = block(draw, size)?.chamfer(0.6, |_| true)?;
            Ok(vec![piece(solid, DVec3::ZERO)])
        };
        // Two that sit end to end: one block of 40.
        let joined = move |draw: &Draw| {
            Ok(vec![
                piece(block(draw, size)?, DVec3::ZERO),
                piece(block(draw, size)?, 20.0 * DVec3::X),
            ])
        };
        // Two that meet in a mitre, each a knife's edge there alone: a
        // square corner between them.
        let mitred = move |draw: &Draw| {
            let wedge = |points: [(f64, f64); 4]| {
                let base = Profile::polygon(&points.map(DVec2::from));
                draw.extrude(&base.on(generator::Plane::XY), 5.0)
            };
            Ok(vec![
                piece(
                    wedge([(0.0, 0.0), (10.0, 0.0), (10.0, 2.0), (2.0, 2.0)])?,
                    DVec3::ZERO,
                ),
                piece(
                    wedge([(0.0, 0.0), (2.0, 2.0), (2.0, 10.0), (0.0, 10.0)])?,
                    DVec3::ZERO,
                ),
            ])
        };
        // A block with a pocket in its top, and what fills it, flush.
        let inlaid = move |draw: &Draw| {
            let inlay = block(draw, DVec3::new(6.0, 4.0, 1.0))?;
            let at = Placement::moved(DVec3::new(7.0, 3.0, 4.0));
            let pocket = inlay.placed(&at)?;
            let mut holder = piece(block(draw, size)?.cut(&pocket)?, DVec3::ZERO);
            holder.name = "holder".into();
            Ok(vec![holder, piece(inlay, DVec3::new(7.0, 3.0, 4.0))])
        };
        // One piece of two blocks, a gap between them: and the same, meant.
        let two = move |meant: bool| {
            move |draw: &Draw| {
                let far = block(draw, size)?.placed(&Placement::moved(30.0 * DVec3::X))?;
                let mut both = piece(draw.fuse(&[block(draw, size)?, far])?, DVec3::ZERO);
                both.several = meant;
                Ok(vec![both])
            }
        };
        // A block with a hollow sealed in it.
        let hollow = move |draw: &Draw| {
            let inside = block(draw, DVec3::new(4.0, 4.0, 2.0))?
                .placed(&Placement::moved(DVec3::new(8.0, 3.0, 1.5)))?;
            Ok(vec![piece(block(draw, size)?.cut(&inside)?, DVec3::ZERO)])
        };
        // A block on a narrower one, whose rim overhangs, but for where a
        // peg stands under it; a post half a millimeter off its end; and a
        // pin in the middle of it. Each printed where it sits.
        let tee = move |draw: &Draw| {
            let stem = block(draw, DVec3::new(10.0, 10.0, 5.0))?;
            let top = block(draw, size)?.placed(&Placement::moved(DVec3::new(-5.0, 0.0, 5.0)))?;
            let part = |name: &str, solid: Solid, at: DVec3| {
                let mut part = piece(solid, at);
                part.name = name.into();
                part.place = part.at;
                part
            };
            let small = |high: f64| block(draw, DVec3::new(2.0, 2.0, high));
            Ok(vec![
                part("tee", stem.fuse(&top)?, DVec3::ZERO),
                part("peg", small(5.0)?, DVec3::new(10.5, 0.0, 0.0)),
                part("post", small(2.0)?, DVec3::new(15.5, 0.0, 6.0)),
                part("pin", small(2.0)?, DVec3::new(4.0, 4.0, 7.0)),
            ])
        };
        let shown = generator::View {
            name: "together".into(),
            description: String::new(),
            uses: vec!["tee".into()],
            arrange: Box::new(|_, objects| Ok(objects["tee"].clone())),
        };
        Ok(Design {
            views: vec![shown],
            objects: vec![
                object(
                    "two",
                    vec![Skip::anywhere("not looked at")],
                    Box::new(two(false)),
                ),
                object("pair", Vec::new(), Box::new(two(true))),
                object("hollow", Vec::new(), Box::new(hollow)),
                object("tee", vec![Skip::anywhere("not looked at")], Box::new(tee)),
                object("sharp", Vec::new(), Box::new(sharp)),
                object("eased", Vec::new(), Box::new(eased)),
                object("topless", vec![Skip::on_top("its rim")], Box::new(sharp)),
                object("joined", Vec::new(), Box::new(joined)),
                object(
                    "joints",
                    vec![Skip::any_sharp("all joints")],
                    Box::new(joined),
                ),
                object("mitred", Vec::new(), Box::new(mitred)),
                object("inlaid", Vec::new(), Box::new(inlaid)),
            ],
            ..Design::default()
        })
    }
}

fn audited(name: &str) -> generator::Generated {
    let request = Request {
        project: &Blocks,
        params: Value::Null,
        printer: Printer {
            toolheads: 4,
            bed: DVec3::splat(270.0),
            nozzle: 0.4,
            variants: 8,
        },
        only: Some(vec![name.into()]),
        want: Outputs {
            audit: true,
            fits: true,
            printing: true,
            ..Outputs::default()
        },
        looks: Vec::new(),
        drawn: BTreeMap::new(),
    };
    generate(&request, Brepkit::new, &|_| {}).unwrap()
}

#[test]
fn a_blocks_edges_are_sharp_and_a_chamfered_ones_arent() {
    let made = audited("sharp");
    let found: Vec<_> = made.spots.iter().flat_map(|s| &s.findings).collect();
    assert_eq!(found.len(), 12);
    assert!(found.iter().all(|f| f.kind == Kind::Sharp));
    assert!(made.spots.iter().all(|s| s.object == "sharp"));
    let said = made.spots[0].to_string();
    assert!(said.contains("sharp: ") && said.starts_with('('), "{said}");

    let made = audited("eased");
    assert_eq!((made.spots.len(), made.skipped), (0, 0), "{:?}", made.spots);
}

#[test]
fn what_an_object_skips_is_counted() {
    let made = audited("topless");
    let found: Vec<_> = made.spots.iter().flat_map(|s| &s.findings).collect();
    assert_eq!((found.len(), made.skipped), (8, 4));
    assert!(found.iter().all(|f| f.low < 5.0 - 1e-3));
}

/// How many sharp edges an object's audit found, and passed over.
fn sharp(name: &str) -> (usize, usize) {
    let made = audited(name);
    assert!(made.warnings.is_empty(), "{:?}", made.warnings);
    let found: Vec<_> = made.spots.iter().flat_map(|s| &s.findings).collect();
    assert!(found.iter().all(|f| f.kind == Kind::Sharp), "{found:?}");
    (found.len(), made.skipped)
}

#[test]
fn an_edge_another_piece_is_flush_with_isnt_the_objects() {
    // Each block's eight that aren't in the face between them.
    assert_eq!(sharp("joined"), (16, 0));
    // The holder's twelve: not its pocket's rim, nor its floor's edges, nor
    // any of the inlay's.
    assert_eq!(sharp("inlaid"), (12, 0));
}

#[test]
fn a_ridge_two_pieces_make_is_found_once() {
    let made = audited("mitred");
    let found: Vec<_> = made.spots.iter().flat_map(|s| &s.findings).collect();
    // Up the corner where the mitre comes out: both pieces' edge, and
    // neither's alone.
    let ridge = |f: &&&generator::Finding| f.at.truncate().length() < 1e-6;
    assert_eq!(found.iter().filter(ridge).count(), 1, "{found:?}");
    // And nothing up the mitre's inside end, a corner the two fill.
    let inside = |f: &&&generator::Finding| f.at.truncate().distance(DVec2::splat(2.0)) < 1e-6;
    assert_eq!(found.iter().filter(inside).count(), 0);
}

#[test]
fn no_sharp_edge_is_looked_for_where_all_are_passed_over() {
    assert_eq!(sharp("joints"), (0, 0));
}

#[test]
fn a_piece_in_two_is_found_whatever_is_passed_over_unless_its_meant() {
    let made = audited("two");
    let found: Vec<_> = made.spots.iter().flat_map(|s| &s.findings).collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, Kind::Apart);
    assert_eq!(found[0].said, "block is 2 solids apart");
    assert!(
        made.spots[0]
            .to_string()
            .ends_with("block is 2 solids apart")
    );
    // Meant, it's two blocks' sharp edges and no more.
    assert_eq!(sharp("pair"), (24, 0));
    // A hollow in a block is no solid of its own: the block's edges, as
    // those in it are no ridges.
    assert_eq!(sharp("hollow"), (12, 0));
}

#[test]
fn fits_are_gaps_under_a_millimeter_and_overlaps() {
    let made = audited("together");
    let fits: Vec<_> = made
        .fits
        .iter()
        .map(|f| (f.pieces.clone(), f.overlap))
        .collect();
    let pair = |a: &str, b: &str| [a.to_string(), b.to_string()];
    // Not the peg, which only touches it.
    assert_eq!(
        fits,
        [(pair("tee", "post"), false), (pair("tee", "pin"), true)]
    );
    assert!((made.fits[0].gap - 0.5).abs() < 1e-9, "{:?}", made.fits[0]);
    assert_eq!(made.fits[1].gap, 0.0);
    assert!(made.fits.iter().all(|f| f.view == "together"));
}

#[test]
fn printing_is_what_is_on_the_bed_and_what_overhangs() {
    let made = audited("tee");
    let of = |name: &str| made.printed.iter().find(|p| p.piece == name).unwrap();
    // The stem's foot, and the top's rim round it: but for where the peg
    // stands under it.
    let tee = of("tee");
    assert!((tee.bed - 100.0).abs() < 1e-6, "{tee:?}");
    // To within the bits it's asked about in.
    assert!(
        (tee.overhang - (200.0 - 100.0 - 4.0)).abs() < 0.3,
        "{tee:?}"
    );
    assert!((of("peg").bed - 4.0).abs() < 1e-6);
    // The pin is in the tee, off the bed, and held all over; the post is
    // in the air.
    assert_eq!((of("pin").bed, of("pin").overhang), (0.0, 0.0));
    assert!((of("post").overhang - 4.0).abs() < 1e-6);
}
