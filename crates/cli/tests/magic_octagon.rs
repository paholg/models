//! The Magic Octagon's coins, in brepkit: held to what
//! games/magic-octagon/{coin,coin120,gold}.py make.

use generator::{Draw, PROJECTS, Printer};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::Value;

/// A piece's name, color, group, volume, the direction of its bottom's
/// lines, and where it lies as it's printed.
type Piece = (
    &'static str,
    &'static str,
    &'static str,
    f64,
    Option<f64>,
    [f64; 6],
);

const GOLD: &str = "gold";
const GRAY: &str = "#5c6470";

#[rustfmt::skip]
const ARROW_0: Piece = ("arrow 0", GRAY, "gold", 75.221, Some(0.0), [-12.0, -5.5657, 0.0, 14.5986, 5.5657, 0.6]);
#[rustfmt::skip]
const ARROW_1: Piece = ("arrow 1", GOLD, "black", 75.221, Some(90.0), [40.4343, -12.0, 0.0, 51.5657, 14.5986, 0.6]);
#[rustfmt::skip]
const THIRD_1: Piece = ("arrow 1", GOLD, "black", 75.221, Some(120.0), [37.8629, -11.2093, 0.0, 53.549, 12.7098, 0.6]);

/// Each object's pieces: build123d's.
fn check(project: &str, expect: &[(&str, Vec<Piece>)]) {
    let project = PROJECTS
        .iter()
        .find(|p| p.name() == project)
        .expect("it's a project");
    let printer = Printer {
        toolheads: 4,
        bed: DVec3::splat(270.0),
        nozzle: 0.4,
        variants: 8,
    };
    let design = project.design(&Value::Null, &printer).unwrap();
    let draw = Draw::new(Brepkit::new());
    assert_eq!(design.objects.len(), expect.len());
    for (object, (name, pieces)) in design.objects.iter().zip(expect) {
        assert_eq!(object.name, *name);
        assert_eq!(object.settings.layer_height, Some(0.2));
        let drawn = (object.draw)(&draw).unwrap();
        assert_eq!(drawn.len(), pieces.len(), "{name}");
        for (piece, &(part, color, parent, volume, lines, bounds)) in drawn.iter().zip(pieces) {
            let named = format!("{name} {part}");
            assert_eq!(piece.name, part, "{named}");
            assert_eq!(
                (piece.color.as_str(), piece.parent.as_str()),
                (color, parent),
                "{named}"
            );
            assert_eq!(piece.settings.bottom_layer_direction, lines, "{named}");
            let printed = piece.solid.placed(&piece.place).unwrap().measure().unwrap();
            // The tongues and grooves lean a little otherwise than
            // build123d's: by 0.003 mm³ of a tongue's 65.
            assert!(
                (printed.volume - volume).abs() < 0.02,
                "{named}: {}",
                printed.volume
            );
            let [lo, hi] = printed.bounds;
            let got = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
            for (got, want) in got.iter().zip(bounds) {
                assert!(
                    (got - want).abs() < 1e-3,
                    "{named}: {got:?} isn't {bounds:?}"
                );
            }
        }
    }
}

#[test]
#[rustfmt::skip]
fn the_coins_are_build123ds() {
    check("magic-octagon-coin", &[
        ("octagon", vec![
            ("half 0", GOLD, "gold", 2706.854, None, [-19.9176, -19.9176, 0.0, 19.9176, 19.9176, 3.5]),
            ARROW_0,
            ("half 1", GRAY, "black", 2522.006, None, [26.0824, -19.9176, 0.0, 65.9176, 19.9176, 3.5]),
            ARROW_1,
        ]),
        ("round", vec![
            ("half 0", GOLD, "gold", 3018.837, None, [-20.0, -20.0, 0.0, 20.0, 20.0, 3.5]),
            ARROW_0,
            ("half 1", GRAY, "black", 2810.323, None, [26.0, -20.0, 0.0, 66.0, 20.0, 3.5]),
            ARROW_1,
        ]),
        ("knurled", vec![
            ("half 0", GOLD, "gold", 3007.114, None, [-20.5, -20.5, 0.0, 20.5, 20.5, 3.5]),
            ARROW_0,
            ("half 1", GRAY, "black", 2798.6, None, [25.5, -20.5, 0.0, 66.5, 20.5, 3.5]),
            ARROW_1,
        ]),
    ]);
}

#[test]
#[rustfmt::skip]
fn the_coins_a_third_apart_are_build123ds() {
    check("magic-octagon-coin-120", &[
        ("round", vec![
            ("half 0", GOLD, "gold", 3018.837, None, [-20.0, -20.0, 0.0, 20.0, 20.0, 3.5]),
            ARROW_0,
            ("half 1", GRAY, "black", 2810.323, None, [26.0, -20.0, 0.0, 66.0, 20.0, 3.5]),
            THIRD_1,
        ]),
        ("knurled", vec![
            ("half 0", GOLD, "gold", 3018.045, None, [-20.5, -20.5, 0.0, 20.5, 20.5, 3.5]),
            ARROW_0,
            ("half 1", GRAY, "black", 2809.531, None, [25.5, -20.5, 0.0, 66.5, 20.5, 3.5]),
            THIRD_1,
        ]),
    ]);
}

#[test]
#[rustfmt::skip]
fn the_gold_coins_are_build123ds() {
    let front: Piece = ("arrow 0", GRAY, "front", 75.221, Some(0.0), ARROW_0.5);
    check("magic-octagon-gold", &[
        ("arrows", vec![
            ("half 0", GOLD, "front", 2985.253, None, [-20.0, -20.0, 0.0, 20.0, 20.0, 3.5]),
            front,
            ("half 1", GOLD, "back", 2776.738, None, [26.0, -20.0, 0.0, 66.0, 20.0, 3.5]),
            ("arrow 1", GRAY, "back", 75.221, Some(90.0), ARROW_1.5),
        ]),
        ("line", vec![
            ("half 0", GOLD, "front", 2985.253, None, [-20.0, -20.0, 0.0, 20.0, 20.0, 3.5]),
            front,
            ("half 1", GOLD, "back", 2794.489, None, [26.0, -20.0, 0.0, 66.0, 20.0, 3.5]),
            ("line 1", GRAY, "back", 57.471, Some(90.0), [44.0, -12.0, 0.0, 48.0, 12.0, 0.6]),
        ]),
        ("plain", vec![
            ("half 0", GOLD, "front", 3060.474, None, [-20.0, -20.0, 0.0, 20.0, 20.0, 3.5]),
            ("half 1", GOLD, "back", 2851.96, None, [26.0, -20.0, 0.0, 66.0, 20.0, 3.5]),
        ]),
    ]);
}
