//! The Clocktower ghost, in brepkit.

use generator::{Draw, Printer, Project, projects::clocktower_ghost::ClocktowerGhost};
use glam::DVec3;
use kernel_brepkit::Brepkit;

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
    let design = ClocktowerGhost
        .design(&Default::default(), &printer)
        .unwrap();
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
