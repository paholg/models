//! The Feast for Odin insert, in brepkit: held to what
//! games/feast-for-odin/insert.py makes.

use generator::{Draw, Printer, Typed, projects::feast_for_odin::Project};
use glam::DVec3;
use kernel_brepkit::Brepkit;

/// An object's pieces: each one's name, color, volume, and bounds as it's
/// drawn.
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
        let placed = piece.solid.placed(&piece.place).unwrap();
        let mesh = placed.mesh(1e-4).unwrap();
        // Exactly, but for inlays, in many solids, which take brepkit long.
        let got = if piece.several {
            mesh.volume()
        } else {
            placed.measure().unwrap().volume
        };
        assert!((got - volume).abs() < within, "{name}: {got}");
        let [lo, hi] = mesh.bounds();
        for (got, want) in [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z].iter().zip(bounds) {
            assert!((got - want).abs() < 1e-3, "{name}: {lo} {hi}");
        }
    }
}

#[test]
#[rustfmt::skip]
fn the_bin_trays_are_build123ds() {
    same("half_a", 5e-3, &[
        ("half a tray", "lightsteelblue", 75986.653, [0.0, 0.0, 0.0, 149.0, 108.25, 26.2]),
        ("half a icons", "black", 51.456, [10.8, 0.0, 14.9, 132.7, 0.4, 23.7]),
    ]);
    same("half_b", 5e-3, &[
        ("half b tray", "lightsteelblue", 82998.195, [0.0, 0.0, 0.0, 155.5, 108.25, 26.2]),
        ("half b icons", "black", 94.478, [13.3, 0.0, 10.9, 141.45, 71.7667, 23.7]),
    ]);
    same("big", 5e-3, &[
        ("big tray", "lightsteelblue", 81351.985, [0.0, 0.0, 0.0, 162.0, 142.5, 23.75]),
        ("big icons", "black", 95.488, [17.1667, 0.0, 8.45, 141.3333, 0.4, 21.25]),
    ]);
    same("vikings", 5e-3, &[("vikings", "tan", 62716.595, [0.0, 0.0, 0.0, 72.0, 142.5, 38.45])]);
    same("wood", 5e-3, &[("wood", "lightsteelblue", 66096.41, [0.0, 0.0, 0.0, 90.0, 142.5, 38.45])]);
    same("misc", 5e-3, &[("misc", "tan", 10036.057, [0.0, 0.0, 0.0, 94.5, 24.6, 28.2])]);
}

#[test]
#[rustfmt::skip]
fn the_fillers_are_build123ds() {
    same("riser", 5e-3, &[("riser", "tan", 20239.006, [0.0, 0.0, 0.0, 142.5, 83.0, 14.7])]);
    same("spacer", 5e-3, &[("spacer", "tan", 11071.886, [0.0, 0.0, 0.0, 22.0, 74.0, 34.0])]);
    // Its wells' rims' chamfers are true round their square corners, where
    // build123d's twist: a tenth of a cubic millimeter between them.
    same("frame_half", 0.15, &[("frame half", "tan", 106413.996, [0.0, 0.0, 0.0, 152.25, 216.5, 18.75])]);
}

/// Not build123d's to the cubic millimeter, whose are 31936.004, 121001.88
/// and 97519.209. Each cut of each is its to a thousandth, but for the
/// chamfers of outlines with sharp corners: a notch's floor's edge, and the
/// penalty tokens' tongue's. build123d tapers an outline by lofting it to
/// its offset, side to side by how far round each is, and where one has
/// more sides than the other the loft twists: its notch's chamfer along
/// 110 mm of floor takes 7.34 mm³, and a chamfer of 0.4 mm, which this is,
/// takes 8.91. And a slot's round-overs come 2 µm past the top here.
#[test]
#[rustfmt::skip]
fn the_stack_trays_are_build123ds_but_for_its_twisted_chamfers() {
    same("boats", 5e-3, &[("boats", "lightsteelblue", 31934.390, [0.0, 0.0, 0.0, 94.5, 49.4, 28.2])]);
    same("vp", 5e-3, &[("vp", "lightsteelblue", 121002.585, [0.0, 0.0, 0.0, 72.5, 74.0, 34.0])]);
    same("strips", 5e-3, &[("strips", "tan", 97513.492, [0.0, 0.0, 0.0, 210.0, 74.0, 14.7])]);
}

#[test]
#[rustfmt::skip]
fn the_open_trays_are_build123ds() {
    same("islands", 5e-3, &[("islands", "tan", 113235.194, [0.0, 0.0, 0.0, 142.5, 142.5, 23.75])]);
    same("setup_buildings", 5e-3, &[("setup buildings", "tan", 11516.707, [0.0, 0.0, 0.0, 142.5, 59.5, 14.7])]);
}

/// The tray is build123d's, 64878.717, less a nick along it where the back
/// stack's ramp ends on the back wall, 0.0065 mm² across: see its section.
#[test]
#[rustfmt::skip]
fn the_buildings_tray_is_build123ds() {
    same("buildings", 5e-3, &[("buildings", "lightsteelblue", 64877.805, [-23.1394, 0.0, 0.0, 0.0, 142.5, 141.3])]);
    same("buildings_cap", 5e-3, &[("cap", "lightsteelblue", 3919.438, [0.0, 0.0, 0.0, 23.1394, 142.5, 5.2])]);
}

/// Each step of a board is build123d's: its pockets, their rims, its icon.
/// But its panels are 75835.416 and 171472.327, a tenth and seven tenths
/// more: a board's blank is, before anything is cut from it, as build123d
/// measures the hull of four circles it's drawn as. Here it's what a
/// rectangle with corners rounded by 45 comes to, to ten places. The
/// floors, in many solids, are meshed to measure them.
#[test]
#[rustfmt::skip]
fn the_special_boards_are_build123ds_but_for_their_blanks() {
    same("special_forge", 0.05, &[
        ("forge board panel", "lightsteelblue", 75835.303, [0.0, 0.0, 0.0, 90.0, 216.5, 5.25]),
        ("forge pocket floors", "darkslategray", 2376.205, [9.75, 52.5, 0.4, 76.05, 194.8, 3.0]),
        ("tongs' handles", "black", 94.053, [40.039, 22.7347, 4.65, 61.0, 41.7042, 5.25]),
        ("tongs' jaws and rock", "darkorange", 61.967, [29.0, 14.2958, 4.65, 43.5873, 28.0817, 5.25]),
    ]);
    same("special_others", 0.05, &[
        ("others board panel", "lightsteelblue", 171471.596, [0.0, 0.0, 0.0, 214.5, 216.5, 5.25]),
        ("others pocket floors", "darkslategray", 9004.389, [10.5, 10.5, 0.4, 196.8, 204.3, 3.0]),
    ]);
}

#[test]
#[rustfmt::skip]
fn the_card_trays_are_build123ds() {
    same("deck_setup", 5e-3, &[("setup occupations tray", "tan", 14615.077, [0.0, 0.0, 0.0, 74.0, 52.5, 46.6])]);
    same("deck_occupations", 5e-3, &[("occupations tray", "lightsteelblue", 23277.261, [0.0, 0.0, 0.0, 74.0, 105.0, 46.6])]);
    same("deck_weapons", 5e-3, &[("weapons tray", "lightsteelblue", 14615.077, [0.0, 0.0, 0.0, 74.0, 52.5, 46.6])]);
}
