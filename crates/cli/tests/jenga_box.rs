//! The Jenga box, in brepkit: held to what games/jenga/box.py makes.

use generator::{Draw, PROJECTS, Printer};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::Value;

/// Each piece's volume, and where it lies as it's printed: build123d's.
#[test]
fn the_box_is_build123ds() {
    #[rustfmt::skip]
    let expect: [(&str, &str, f64, [f64; 6]); 9] = [
        ("stacker", "stacker", 182613.366, [-30.4056, -30.4056, 0.0, 216.7282, 216.7282, 84.0]),
        ("lid", "lid shell", 188040.163, [-221.8194, -221.8194, 0.0, 29.3449, 29.3449, 84.0]),
        ("strip", "strip", 1832.146, [265.0, -39.4, -42.0, 270.7, 39.4, -37.8]),
        ("joint", "groove 0.15", 2345.223, [0.0, -12.0, 0.0, 40.0, 4.0, 4.0]),
        ("joint", "tongue 0.15", 2087.313, [-45.0, -1.1547, 0.0, -5.0, 4.0, 14.0]),
        ("joint", "groove 0.2", 2327.987, [0.0, 9.0, 0.0, 40.0, 25.0, 4.0]),
        ("joint", "tongue 0.2", 2081.03, [-45.0, 19.8453, 0.0, -5.0, 25.0, 14.0]),
        ("joint", "groove 0.3", 2299.798, [0.0, 30.0, 0.0, 40.0, 46.0, 4.0]),
        ("joint", "tongue 0.3", 2074.747, [-45.0, 40.8453, 0.0, -5.0, 46.0, 14.0]),
    ];
    let project = PROJECTS
        .iter()
        .find(|p| p.name() == "jenga-box")
        .expect("it's a project");
    let printer = Printer {
        toolheads: 4,
        bed: DVec3::splat(270.0),
        nozzle: 0.4,
        variants: 8,
    };
    let design = project.design(&Value::Null, &printer).unwrap();
    let draw = Draw::new(Brepkit::new());
    let mut drawn = Vec::new();
    for object in &design.objects {
        for piece in (object.draw)(&draw).unwrap() {
            drawn.push((object.name.clone(), piece));
        }
    }
    assert_eq!(drawn.len(), expect.len());
    for ((object, piece), (of, name, volume, bounds)) in drawn.iter().zip(expect) {
        assert_eq!((object.as_str(), piece.name.as_str()), (of, name));
        let printed = piece.solid.placed(&piece.place).unwrap().measure().unwrap();
        assert!(
            (printed.volume - volume).abs() < 2e-3,
            "{name}: {}",
            printed.volume
        );
        let [lo, hi] = printed.bounds;
        let got = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
        for (got, want) in got.iter().zip(bounds) {
            assert!(
                (got - want).abs() < 1e-3,
                "{name}: {got:?} isn't {bounds:?}"
            );
        }
    }
}
