//! The Magic Octagon's coins, in brepkit: held to what
//! games/magic-octagon/{coin,coin120,gold,rotating}.py make.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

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

/// A bought part's name, color, volume, and where it sits.
type Bought = (&'static str, &'static str, f64, [f64; 6]);

const GOLD: &str = "gold";
const GRAY: &str = "#5c6470";

#[rustfmt::skip]
const ARROW_0: Piece = ("arrow 0", GRAY, "gold", 75.221, Some(0.0), [-12.0, -5.5657, 0.0, 14.5986, 5.5657, 0.6]);
#[rustfmt::skip]
const ARROW_1: Piece = ("arrow 1", GOLD, "black", 75.221, Some(90.0), [40.4343, -12.0, 0.0, 51.5657, 14.5986, 0.6]);
#[rustfmt::skip]
const THIRD_1: Piece = ("arrow 1", GOLD, "black", 75.221, Some(120.0), [37.8629, -11.2093, 0.0, 53.549, 12.7098, 0.6]);

/// Each object's pieces: build123d's.
fn check(project: &str, layers: Option<f64>, expect: &[(&str, Vec<Piece>)]) {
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
        assert_eq!(object.settings.layer_height, layers);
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
    check("magic-octagon-coin", Some(0.2), &[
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
    check("magic-octagon-coin-120", Some(0.2), &[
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
    check("magic-octagon-gold", Some(0.2), &[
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

#[test]
#[rustfmt::skip]
fn the_rotating_coins_are_build123ds() {
    let arrow_1: Piece = ("arrow 1", GOLD, "black", 75.221, Some(90.0), [39.4343, -12.0, 0.0, 50.5657, 14.5986, 0.6]);
    let hub: Piece = ("hub", GOLD, "lock", 150.511, None, [38.8, -39.95, 0.0, 51.2, -27.55, 3.8]);
    check("magic-octagon-rotating", None, &[
        ("radial", vec![
            ("half 0", GOLD, "gold", 3306.752, None, [-20.5, -20.5, 0.0, 20.5, 20.5, 3.0]),
            ("half 1", GRAY, "black", 2565.663, None, [24.5, -20.5, 0.0, 65.5, 20.5, 3.0]),
            ARROW_0,
            arrow_1,
            ("ring", GOLD, "lock", 134.087, None, [-8.9325, -42.75, 0.0, 9.0, -24.75, 0.6]),
            hub,
            ("wedge", GOLD, "lock", 53.975, None, [19.4971, -33.75, 0.0, 25.5029, -27.15, 2.6]),
        ]),
        ("axial", vec![
            ("half 0", GOLD, "gold", 3306.362, None, [-20.5, -20.5, 0.0, 20.5, 20.5, 3.0]),
            ("half 1", GRAY, "black", 3312.544, None, [24.5, -20.5, 0.0, 65.5, 20.5, 3.0]),
            ARROW_0,
            arrow_1,
            ("ring", GOLD, "lock", 136.829, None, [-9.0, -42.75, 0.0, 9.0, -24.75, 0.6]),
            hub,
            ("sleeve", GOLD, "lock", 34.17, None, [10.1355, -37.1145, 0.0, 16.8645, -30.3855, 1.9]),
            ("plunger", GOLD, "lock", 16.686, None, [24.6162, -36.1338, 0.0, 29.3838, -31.3662, 1.8]),
        ]),
    ]);
}

/// What's bought, where it sits in each view: build123d's.
#[test]
#[rustfmt::skip]
fn the_rotating_coins_views_show_whats_bought() {
    let expect: [(&str, &[Bought]); 2] = [
        ("radial", &[
            ("washer", "silver", 80.505, [-5.91, -5.91, 1.8, 5.91, 5.91, 2.8]),
            ("pin", "silver", 18.85, [-15.7, -1.0, 1.45, -9.7, 1.0, 3.45]),
            ("magnets", "dimgray", TAU, [-9.1, -1.0, 2.0, -7.1, 1.0, 4.0]),
        ]),
        ("axial", &[
            ("washer", "silver", 80.505, [-5.91, -5.91, 1.8, 5.91, 5.91, 2.8]),
            ("magnets", "dimgray", 63.617, [-14.5, -14.5, 2.3, 14.5, 14.5, 4.95]),
        ]),
    ];
    let project = PROJECTS.iter().find(|p| p.name() == "magic-octagon-rotating").unwrap();
    let printer = Printer { toolheads: 4, bed: DVec3::splat(270.0), nozzle: 0.4, variants: 8 };
    let design = project.design(&Value::Null, &printer).unwrap();
    let draw = Draw::new(Brepkit::new());
    for (view, (lock, bought)) in design.views.iter().zip(expect) {
        assert_eq!(view.name, format!("{lock}-assembly"));
        // Its object's pieces aren't looked at here: so none.
        let objects = BTreeMap::from([(lock.to_string(), Vec::new())]);
        let shown = (view.arrange)(&draw, &objects).unwrap();
        assert_eq!(shown.len(), bought.len(), "{lock}");
        for (piece, &(name, color, volume, bounds)) in shown.iter().zip(bought) {
            assert_eq!((piece.name.as_str(), piece.color.as_str()), (name, color), "{lock}");
            assert_eq!(piece.parent, "lock");
            let sits = piece.solid.placed(&piece.at).unwrap().measure().unwrap();
            assert!((sits.volume - volume).abs() < 2e-3, "{lock} {name}: {}", sits.volume);
            let [lo, hi] = sits.bounds;
            let got = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
            for (got, want) in got.iter().zip(bounds) {
                assert!((got - want).abs() < 1e-3, "{lock} {name}: {got:?} isn't {bounds:?}");
            }
        }
    }
}
