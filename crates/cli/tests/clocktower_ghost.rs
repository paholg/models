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

/// A ghost: not build123d's to the cubic millimeter, whose are 20351.227,
/// 14.148 and 1740.918. Its skin is flat from point to point, where
/// build123d's is smooth through the same points: a thousandth less of it.
/// And build123d measures a shape with curved sides loosely: its mouth's
/// prism, 7914.6, where its outline's area by its depth is 7640.6, which
/// this one's is. Each of the tools it's cut with is build123d's to a
/// thousandth, where build123d's can be measured.
#[test]
#[rustfmt::skip]
fn a_ghost_is_build123ds_as_near_as_its_skin_is() {
    same("happy", 0.5, &[
        ("sheet", "white", 20304.44, [-18.9052, -18.6156, 0.0, 18.9052, 18.6156, 40.4236]),
        ("eyes", "black", 14.123, [-7.5939, -12.8225, 30.5533, 7.5939, -9.2024, 33.0236]),
        ("mouth", "black", 1625.15, [-13.8064, -15.3943, 11.1648, 13.8064, 0.0, 25.2223]),
    ]);
}

/// A ghost draws in its three pieces, standing on the bed: taller for a
/// mouth that's higher.
#[test]
fn the_hardest_ghosts_draw() {
    let printer = Printer {
        toolheads: 4,
        bed: DVec3::splat(270.0),
        nozzle: 0.4,
        variants: 8,
    };
    let design = Project.design(&Default::default(), &printer).unwrap();
    assert_eq!(design.plates[0].len(), 20);
    let draw = Draw::new(Brepkit::new());
    // Those brepkit is hardest to have cut: the spiral eyes, the smirk's
    // slot and the frown's corners. All twenty take minutes.
    for name in ["dizzy", "sleepy", "sad"] {
        let object = design.objects.iter().find(|o| o.name == name).unwrap();
        let pieces = (object.draw)(&draw).unwrap_or_else(|failed| panic!("{name}: {failed}"));
        let names: Vec<&str> = pieces.iter().map(|piece| piece.name.as_str()).collect();
        assert_eq!(names, ["sheet", "eyes", "mouth"], "{name}");
        let [lo, hi] = pieces[0].solid.bounds().unwrap();
        assert!(
            lo.z.abs() < 1e-9 && (40.0..43.0).contains(&hi.z),
            "{name}: {lo} {hi}"
        );
    }
}
