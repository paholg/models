//! The audit, of blocks drawn in brepkit: what it finds, puts together and
//! passes over.

use generator::{
    Design, Draw, Failed, Invalid, Kind, Object, OrcaSettings, Outputs, Piece, Placement, Printer,
    Profile, Request, Skip, Solid, Typed, generate,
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

impl Typed for Blocks {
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
        // Two that sit end to end: one block of 40, but for a sliver of a
        // step between them.
        let stepped = move |draw: &Draw| {
            let taller = block(draw, size + 0.02 * DVec3::Z)?;
            Ok(vec![
                piece(block(draw, size)?, DVec3::ZERO),
                piece(taller, 20.0 * DVec3::X),
            ])
        };
        Ok(Design {
            objects: vec![
                object("sharp", Vec::new(), Box::new(sharp)),
                object("eased", Vec::new(), Box::new(eased)),
                object("topless", vec![Skip::on_top("its rim")], Box::new(sharp)),
                object(
                    "joints",
                    vec![Skip::any_sharp("all joints")],
                    Box::new(stepped),
                ),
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
            ..Outputs::default()
        },
    };
    generate(&request, Brepkit::new(), &|_| {}).unwrap()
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

#[test]
fn pieces_are_audited_as_one() {
    let made = audited("joints");
    assert!(made.warnings.is_empty(), "{:?}", made.warnings);
    // The step between them: a face 0.02 mm high, and its two ends.
    let found: Vec<_> = made.spots.iter().flat_map(|s| &s.findings).collect();
    assert!(found.iter().all(|f| f.kind == Kind::Sliver));
    let said: Vec<&str> = found.iter().map(|f| f.said.as_str()).collect();
    assert_eq!(said.iter().filter(|s| **s == "edge").count(), 2, "{said:?}");
    // The faces between them aren't the object's, so nor are their edges:
    // a block's twelve, two of them in two by the step, and the step's top.
    assert_eq!(made.skipped, 15);
}
