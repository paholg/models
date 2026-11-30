//! The Clocktower ghost, in brepkit: held to what
//! games/blood-on-the-clocktower/ghost.py makes.

use generator::{Draw, Printer, Typed, projects::clocktower_ghost::Project};
use glam::DVec3;
use kernel_brepkit::Brepkit;

/// An object's pieces: each one's name, color, volume, and bounds as it's
/// printed.
type Pieces = &'static [(&'static str, &'static str, f64, [f64; 6])];

#[track_caller]
fn same(object: &str, within: f64, expect: Pieces) {
    let printer = Printer {
        toolheads: 4,
        bed: DVec3::splat(270.0),
        nozzle: 0.4,
        variants: 8,
    };
    let design = Project.design(&Default::default(), &printer).unwrap();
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
        assert!((got - volume).abs() < within, "{name}: {got}");
        let [lo, hi] = mesh.bounds();
        for (got, want) in [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z].iter().zip(bounds) {
            assert!((got - want).abs() < 1e-3, "{name}: {lo} {hi}");
        }
    }
}

#[test]
#[rustfmt::skip]
fn what_goes_with_a_ghost_is_build123ds() {
    same("vote", 0.02, &[
        ("body", "firebrick", 690.643, [-14.0, -7.6, 0.0, 14.0, 7.6, 2.7]),
        ("text", "white", 18.632, [-10.2237, -2.7042, 0.0, 10.2237, 2.7042, 2.7]),
    ]);
    same("traveler", 0.02, &[
        ("red", "firebrick", 3137.169, [-27.5, -24.5404, 0.0, 27.5, 24.5404, 6.0]),
        ("blue", "royalblue", 1220.056, [-13.1514, -27.5, 0.0, 13.1514, 27.5, 6.0]),
    ]);
    // Round, and meshed to measure them.
    same("fit", 0.05, &[
        ("press 0", "white", 1341.731, [-7.9, -7.9, 0.0, 7.9, 7.9, 11.0]),
        ("press 0.1", "white", 1371.996, [10.9, -7.9, 0.0, 26.7, 7.9, 11.0]),
        ("press 0.2", "white", 1401.756, [29.7, -7.9, 0.0, 45.5, 7.9, 11.0]),
        ("press 0.3", "white", 1431.101, [48.5, -7.9, 0.0, 64.3, 7.9, 11.0]),
    ]);
}
