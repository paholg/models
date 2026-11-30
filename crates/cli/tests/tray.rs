//! The trays' building blocks, in brepkit: held to what
//! python/designs/tray.py makes.

use generator::Draw;
use generator::designs::tray::well;
use glam::DVec2;
use kernel_brepkit::Brepkit;

#[test]
fn wells_are_build123ds() {
    let draw = Draw::new(Brepkit::new());
    for (y, scoop, volume) in [(20.0, 0.0, 20230.195), (40.0, 15.0, 37622.521)] {
        let made = well(&draw, DVec2::ZERO, 30.0, y, 1.2, 34.0, scoop, scoop).unwrap();
        let measured = made.measure().unwrap();
        assert!(
            (measured.volume - volume).abs() < 2e-3,
            "{y}: {}",
            measured.volume
        );
    }
}
