//! The Crew's inserts, in brepkit: held to what games/the-crew makes, as far
//! as they're drawn.

use generator::Draw;
use generator::designs::crew::{BUMP, carved, insert};
use generator::projects::the_crew::side_cuts;
use kernel_brepkit::Brepkit;

/// How near the meshes they're measured by keep to them: their curves leave
/// a few tenths of a cubic millimeter.
const MESHED_WITHIN: f64 = 1e-4;

/// Each insert cut square: build123d's volume. And then its edges eased,
/// which brepkit can't do yet: when it can, this is to hold the whole insert
/// to build123d's, 137006.041 and 95883.946.
#[test]
fn the_inserts_cut_square_are_build123ds() {
    for (name, journey, bump, square) in [
        ("deep sea", false, BUMP, 137245.091),
        ("journey", true, 0.0, 96119.96),
    ] {
        let draw = Draw::new(Brepkit::new());
        let side = side_cuts(&draw, journey).unwrap();
        let cut = carved(&draw, side.clone(), bump).unwrap();
        let volume = cut.mesh(MESHED_WITHIN).unwrap().volume();
        assert!((volume - square).abs() < 0.5, "{name}: {volume}");
        let eased = insert(&draw, side, bump);
        assert!(eased.is_err(), "{name}: brepkit rounds its edges now");
    }
}
