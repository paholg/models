//! The PaperS3's wall plate, in brepkit: held to what
//! home/paper-s3/wallplate.py makes.

use std::collections::BTreeMap;

use generator::{Design, Draw, PROJECTS, Printer, Project};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::{Value, json};

/// A piece's name, color, volume, and bounds.
type Piece = (&'static str, &'static str, f64, [f64; 6]);

fn project() -> &'static dyn Project {
    *PROJECTS
        .iter()
        .find(|p| p.name() == "paper-s3-wallplate")
        .expect("it's a project")
}

fn design(params: Value) -> Result<Design, generator::Invalid> {
    let printer = Printer {
        toolheads: 4,
        bed: DVec3::splat(270.0),
        nozzle: 0.4,
        variants: 8,
    };
    project().design(&params, &printer)
}

#[track_caller]
fn same(piece: &generator::Piece, by: &generator::Placement, expect: Piece) {
    let (name, color, volume, bounds) = expect;
    assert_eq!((piece.name.as_str(), piece.color.as_str()), (name, color));
    let placed = piece.solid.placed(by).unwrap().measure().unwrap();
    assert!(
        (placed.volume - volume).abs() < 5e-3,
        "{name}: {}",
        placed.volume
    );
    let [lo, hi] = placed.bounds;
    let got = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
    for (got, want) in got.iter().zip(bounds) {
        assert!(
            (got - want).abs() < 1e-3,
            "{name}: {got:?} isn't {bounds:?}"
        );
    }
}

/// What's printed, as it's printed, and what's bought, where it sits:
/// build123d's.
#[test]
#[rustfmt::skip]
fn the_plate_is_build123ds() {
    let design = design(Value::Null).unwrap();
    let draw = Draw::new(Brepkit::new());
    let said = &design.objects[0].description;
    assert!(said.ends_with("138.27 x 139.5 mm, the frame 16 mm out from the wall"), "{said}");
    let plate = (design.objects[0].draw)(&draw).unwrap();
    same(&plate[0], &plate[0].place, ("plate", "", 71904.558, [-57.3, -69.75, 0.0, 80.97, 69.75, 16.0]));
    let cap = (design.objects[1].draw)(&draw).unwrap();
    same(&cap[0], &cap[0].place, ("cap", "", 5978.7, [-38.55, -6.5, 0.0, 38.55, 4.5, 9.0]));
    let objects = BTreeMap::from([("plate".to_string(), Vec::new()), ("cap".to_string(), Vec::new())]);
    let bought = (design.views[0].arrange)(&draw, &objects).unwrap();
    let expect: [Piece; 4] = [
        ("PaperS3", "dimgray", 62658.65, [-56.2, -60.75, 7.0, 11.5, 60.75, 14.7]),
        ("plug", "orange", 179.2, [-6.4, 60.75, 7.35, 6.4, 62.75, 14.35]),
        ("screws", "silver", 283.921, [-49.75, -68.0, 2.8, 5.75, -62.5, 15.8]),
        ("outlet", "ivory", 10951.708, [-16.5, -33.2, 0.0, 16.5, 33.2, 5.0]),
    ];
    assert_eq!(bought.len(), expect.len());
    for (piece, expect) in bought.iter().zip(expect) {
        same(piece, &piece.at, expect);
    }
}

#[test]
fn gangs_are_checked_and_a_covered_opening_is_said() {
    for gangs in ["RR", "PP", "RPR", "PX"] {
        let wrong = design(json!({ "gangs": gangs })).err().unwrap();
        assert_eq!(wrong.field, "gangs", "{gangs}");
    }
    let plain = design(Value::Null).unwrap();
    assert!(!plain.objects[0].description.contains("WARNING"));
    // On the right, the frame reaches left, over the rocker's opening.
    let covered = design(json!({"gangs": "RP"})).unwrap();
    let said = &covered.objects[0].description;
    assert!(
        said.contains("115.90 x 139.5 mm") && said.ends_with("opening by 31.06 mm"),
        "{said}"
    );
    let plate = (covered.objects[0].draw)(&Draw::new(Brepkit::new())).unwrap();
    let bounds = [-34.93, -69.75, 0.0, 80.97, 69.75, 16.0];
    same(&plate[0], &plate[0].place, ("plate", "", 62515.412, bounds));
}
