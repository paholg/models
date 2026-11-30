//! The dining light's louver, in brepkit: held to what
//! home/dining-light/louver.py makes.

use generator::{Draw, PROJECTS, Printer};
use glam::{DVec3, dvec3};
use kernel_brepkit::Brepkit;
use serde_json::{Value, json};

fn printer() -> Printer {
    Printer {
        toolheads: 4,
        bed: DVec3::splat(270.0),
        nozzle: 0.4,
        variants: 8,
    }
}

fn project() -> &'static dyn generator::Project {
    *PROJECTS
        .iter()
        .find(|p| p.name() == "dining-light-louver")
        .expect("it's a project")
}

/// Its volume and its size: build123d's.
#[test]
fn the_louver_is_build123ds() {
    let design = project().design(&Value::Null, &printer()).unwrap();
    let object = &design.objects[0];
    assert!(object.description.contains("30.5 degrees"));
    assert!(object.description.contains("34.2 across corners"));
    let pieces = (object.draw)(&Draw::new(Brepkit::new())).unwrap();
    let [piece] = &pieces[..] else {
        panic!("{} pieces", pieces.len());
    };
    let drawn = piece.solid.measure().unwrap();
    assert!((drawn.volume - 81984.976).abs() < 2e-3, "{}", drawn.volume);
    let [lo, hi] = drawn.bounds;
    assert!(lo.distance(dvec3(-132.5, -80.2, 0.0)) < 1e-6, "{lo}");
    assert!(hi.distance(dvec3(132.5, 80.2, 17.0)) < 1e-6, "{hi}");
}

#[test]
fn what_cant_be_a_louver_names_the_measure() {
    for (params, field) in [
        (json!({"stretch": 0.5}), "stretch"),
        (json!({"screw": 20}), "screw"),
        (json!({"rail": 70}), "interior_width"),
    ] {
        let wrong = project().design(&params, &printer()).err().unwrap();
        assert!(format!("{wrong:?}").contains(field), "{wrong:?}");
    }
}
