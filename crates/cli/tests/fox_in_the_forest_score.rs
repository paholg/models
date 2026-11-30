//! The Fox in the Forest's score tracker, in brepkit: held to what
//! games/fox-in-the-forest/score.py makes, for magnets and, with its
//! `detent` changed, for arms.
//!
//! But for the numbers. build123d's are 135.403 mm³, and cutting them from
//! the top takes 137.236 out of it; cut one label at a time, 135.591, which
//! is what the labels' areas come to, each on its own. So the numbers are
//! held to that, and the top to build123d's before they're cut, less that.

use generator::{Draw, PROJECTS, Printer};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::{Value, json};

/// An object's pieces: each one's name, color, volume, and bounds as it's
/// printed.
type Pieces = &'static [(&'static str, &'static str, f64, [f64; 6])];

#[track_caller]
fn same(params: Value, object: &str, expect: Pieces) {
    let project = *PROJECTS
        .iter()
        .find(|p| p.name() == "fox-in-the-forest-score")
        .expect("it's a project");
    let printer = Printer {
        toolheads: 4,
        bed: DVec3::splat(270.0),
        nozzle: 0.4,
        variants: 8,
    };
    let design = project.design(&params, &printer).unwrap();
    let object = design.objects.iter().find(|o| o.name == object).unwrap();
    let pieces = (object.draw)(&Draw::new(Brepkit::new())).unwrap();
    assert_eq!(pieces.len(), expect.len());
    for (piece, &(name, color, volume, bounds)) in pieces.iter().zip(expect) {
        assert_eq!((piece.name.as_str(), piece.color.as_str()), (name, color));
        let mesh = piece
            .solid
            .placed(&piece.place)
            .unwrap()
            .mesh(1e-4)
            .unwrap();
        let got = mesh.volume();
        // As near as round walls are meshed: the back's magnets' pockets,
        // and the top's rounded edges.
        assert!((got - volume).abs() < 0.06, "{name}: {got}");
        let [lo, hi] = mesh.bounds();
        for (got, want) in [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z].iter().zip(bounds) {
            assert!((got - want).abs() < 1e-3, "{name}: {lo} {hi}");
        }
    }
}

#[test]
#[rustfmt::skip]
fn with_magnets_its_build123ds() {
    same(Value::Null, "sliders", &[
        ("slider 0", "darkgreen", 270.494, [-7.0, -5.5, 0.0, 7.0, 5.5, 6.5]),
        ("slider 1", "darkgreen", 270.494, [12.0, -5.5, 0.0, 26.0, 5.5, 6.5]),
        ("slider 2", "darkgreen", 270.494, [-7.0, 10.5, 0.0, 7.0, 21.5, 6.5]),
        ("slider 3", "darkgreen", 270.494, [12.0, 10.5, 0.0, 26.0, 21.5, 6.5]),
    ]);
    same(Value::Null, "rupees", &[
        ("rupee 0 0", "magenta", 172.225, [-4.5, -7.5, 0.0, 4.5, 4.5, 3.5]),
        ("rupee 0 1", "magenta", 172.225, [8.5, -7.5, 0.0, 17.5, 4.5, 3.5]),
        ("rupee 1 0", "cyan", 172.225, [-4.5, 8.5, 0.0, 4.5, 20.5, 3.5]),
        ("rupee 1 1", "cyan", 172.225, [8.5, 8.5, 0.0, 17.5, 20.5, 3.5]),
    ]);
    same(Value::Null, "back", &[
        ("back", "darkgreen", 8729.358, [-31.65, -44.65, 0.0, 31.65, 44.65, 3.2]),
    ]);
    same(Value::Null, "top", &[
        ("top plate", "darkgreen", 15122.719 - 135.591, [-33.0, -46.0, 0.0, 33.0, 46.0, 5.2]),
        ("numbers", "yellow", 135.591, [-24.5, -42.946, 0.0, 24.5849, 30.912, 0.6]),
    ]);
    same(Value::Null, "test", &[
        ("top plate", "darkgreen", 5767.448, [-20.0, -29.05, 0.0, 20.0, 29.05, 5.2]),
        ("back", "darkgreen", 3138.281, [25.35, -27.7, 0.0, 62.65, 27.7, 3.2]),
        ("sliders", "darkgreen", 809.598, [-39.0, -24.2, 0.0, -25.0, 24.2, 6.5]),
        ("rupees", "magenta", 516.674, [-50.5, -20.59, 0.0, -41.5, 17.59, 3.5]),
    ]);
}

#[test]
#[rustfmt::skip]
fn with_arms_its_build123ds() {
    let arms = || json!({"detent": "arms"});
    same(arms(), "sliders", &[
        ("slider 0", "darkgreen", 276.433, [-7.0, -6.05, 0.0, 7.0, 6.05, 6.5]),
        ("slider 1", "darkgreen", 276.433, [12.0, -6.05, 0.0, 26.0, 6.05, 6.5]),
        ("slider 2", "darkgreen", 276.433, [-7.0, 9.95, 0.0, 7.0, 22.05, 6.5]),
        ("slider 3", "darkgreen", 276.433, [12.0, 9.95, 0.0, 26.0, 22.05, 6.5]),
    ]);
    same(arms(), "back", &[
        ("back", "darkgreen", 9287.13, [-31.65, -44.65, 0.0, 31.65, 44.65, 3.2]),
    ]);
    same(arms(), "top", &[
        ("top plate", "darkgreen", 15017.416 - 135.591, [-33.0, -46.0, 0.0, 33.0, 46.0, 5.2]),
        ("numbers", "yellow", 135.591, [-24.5, -42.946, 0.0, 24.5849, 30.912, 0.6]),
    ]);
    same(arms(), "test", &[
        ("top plate", "darkgreen", 5727.604, [-20.0, -29.05, 0.0, 20.0, 29.05, 5.2]),
        ("back", "darkgreen", 3347.472, [25.35, -27.7, 0.0, 62.65, 27.7, 3.2]),
        ("sliders", "darkgreen", 827.418, [-39.0, -24.65, 0.0, -25.0, 24.85, 6.5]),
        ("rupees", "magenta", 516.674, [-50.5, -20.59, 0.0, -41.5, 17.59, 3.5]),
    ]);
}
