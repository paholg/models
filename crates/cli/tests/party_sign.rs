//! The party sign, in brepkit: held to what home/party/sign.py makes.

use generator::{Draw, PROJECTS, Printer};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::Value;

/// What's printed, as it's printed: build123d's. The text's curves are
/// fitted with arcs, to a thousandth, so it and the sign it's cut from are
/// held less closely. And the sign is held to build123d's less the 0.58 mm³
/// of the text that its cut leaves behind: its sign, 66753.291, is that much
/// more than its plate less each thing it cuts from it.
#[test]
#[rustfmt::skip]
fn the_sign_is_build123ds() {
    let project = *PROJECTS.iter().find(|p| p.name() == "party-sign").expect("it's a project");
    let printer = Printer { toolheads: 4, bed: DVec3::splat(270.0), nozzle: 0.4, variants: 8 };
    let design = project.design(&Value::Null, &printer).unwrap();
    let said = &design.objects[0].description;
    assert!(said.ends_with("100 x 121.7 x 6.2 mm, leaning back 15 degrees"), "{said}");
    let pieces = (design.objects[0].draw)(&Draw::new(Brepkit::new())).unwrap();
    let expect = [
        ("sign", "white", 66752.707, 0.05, [-50.0, 0.0, 0.0, 50.0, 121.7, 6.2]),
        ("text", "black", 1721.451, 0.05, [-40.8344, 7.7125, 0.0, 40.9066, 112.9455, 0.6]),
        ("left foot", "white", 2119.894, 5e-3, [63.3601, 10.0, 0.0, 97.0, 67.0, 3.2]),
        ("right foot", "white", 2119.894, 5e-3, [103.0, 10.0, 0.0, 136.6399, 67.0, 3.2]),
    ];
    assert_eq!(pieces.len(), expect.len());
    for (piece, (name, color, volume, within, bounds)) in pieces.iter().zip(expect) {
        assert_eq!((piece.name.as_str(), piece.color.as_str()), (name, color));
        let mesh = piece.solid.placed(&piece.place).unwrap().mesh(1e-4).unwrap();
        let got = mesh.volume();
        assert!((got - volume).abs() < within, "{name}: {got}");
        let [lo, hi] = mesh.bounds();
        for (got, want) in [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z].iter().zip(bounds) {
            assert!((got - want).abs() < 1e-3, "{name}: {lo} {hi}");
        }
    }
}
