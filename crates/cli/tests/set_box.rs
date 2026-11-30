//! The SET box, in brepkit: held to what games/set/box.py makes.

use generator::{Draw, PROJECTS, Printer};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::Value;

/// How near the meshes the pieces are measured by keep to them.
const MESHED_WITHIN: f64 = 1e-4;

/// A piece's name, color, group, volume, the direction of its bottom's
/// lines, and bounds on the bed.
type Piece = (
    &'static str,
    &'static str,
    &'static str,
    f64,
    Option<f64>,
    [f64; 6],
);

/// Each piece of the body and of the lid: build123d's.
#[test]
#[rustfmt::skip]
fn the_box_is_build123ds() {
    let expect: [(&str, Vec<Piece>); 2] = [
        ("body", vec![
            ("front panel", "purple", "body/front", 10586.543, Some(90.0), [0.3, 41.5, 0.0, 65.28, 101.78, 3.4]),
            ("back panel", "purple", "body/back", 16805.551, Some(90.0), [70.88, 0.3, 0.0, 135.86, 85.58, 3.4]),
            ("left panel", "purple", "body", 7505.003, Some(116.5651), [19.0, 107.38, 0.0, 101.78, 163.58, 2.04]),
            ("right panel", "purple", "body", 7505.003, Some(63.4349), [107.38, 107.38, 0.0, 190.16, 163.58, 2.04]),
            ("floor panel", "purple", "body", 7198.812, None, [0.3, 169.18, 0.0, 65.28, 225.38, 2.04]),
            ("cards", "white", "body/front", 688.1, Some(78.0), [2.9402, 54.5343, 0.0, 62.6398, 91.5457, 0.6]),
            ("diamonds", "green", "body/front", 62.887, Some(78.0), [6.4752, 66.8012, 0.0, 20.957, 87.3873, 0.6]),
            ("ovals", "red", "body/front", 44.664, Some(78.0), [26.472, 66.1066, 0.0, 39.108, 79.9734, 0.6]),
        ]),
        ("lid", vec![
            ("lid front panel", "lavender", "lid/lid front", 7023.411, Some(90.0), [0.3, 0.3, 0.0, 65.28, 39.0, 3.4]),
            ("lid back panel", "lavender", "lid/lid back", 1600.051, Some(90.0), [70.88, 88.08, 0.0, 135.86, 101.78, 3.4]),
            ("lid left panel", "lavender", "lid", 2636.363, Some(116.5651), [0.3, 107.38, 0.0, 39.0, 163.58, 2.04]),
            ("lid right panel", "lavender", "lid", 2636.363, Some(63.4349), [170.16, 107.38, 0.0, 208.86, 163.58, 2.04]),
            ("top panel", "lavender", "lid/top", 6751.238, Some(0.0), [70.88, 169.18, 0.0, 135.86, 225.38, 2.04]),
            ("logo", "purple", "lid/top", 230.453, Some(0.0), [76.6342, 190.0442, 0.0, 129.37, 210.6289, 0.6]),
            ("logo white", "white", "lid/top", 217.122, Some(0.0), [77.37, 191.3932, 0.0, 128.6342, 204.5158, 0.6]),
        ]),
    ];
    let project = PROJECTS.iter().find(|p| p.name() == "set-box").expect("it's a project");
    let printer = Printer { toolheads: 4, bed: DVec3::splat(270.0), nozzle: 0.4, variants: 8 };
    let design = project.design(&Value::Null, &printer).unwrap();
    assert_eq!(design.plates, [["body"], ["lid"]]);
    let draw = Draw::new(Brepkit::new());
    for (object, (name, pieces)) in design.objects.iter().zip(expect) {
        assert_eq!(object.name, name);
        let drawn = (object.draw)(&draw).unwrap();
        assert_eq!(drawn.len(), pieces.len(), "{name}");
        for (piece, (part, color, parent, volume, lines, bounds)) in drawn.iter().zip(pieces) {
            assert_eq!(piece.name, part);
            assert_eq!((piece.color.as_str(), piece.parent.as_str()), (color, parent), "{part}");
            assert_eq!(piece.settings.solid_infill_direction, lines, "{part}");
            // By its mesh: brepkit is slow to take art's exact volume.
            let printed = piece.solid.placed(&piece.place).unwrap().mesh(MESHED_WITHIN).unwrap();
            // build123d's cuts lose a little of a panel to its art.
            assert!((printed.volume() - volume).abs() < 0.05, "{part}: {}", printed.volume());
            let [lo, hi] = printed.bounds();
            let got = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
            for (got, want) in got.iter().zip(bounds) {
                assert!((got - want).abs() < 2e-3, "{part}: {got:?} isn't {bounds:?}");
            }
        }
    }
}
