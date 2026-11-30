//! The Crew's inserts, in brepkit: held to what games/the-crew makes.

use generator::Draw;
use generator::designs::crew::{BUMP, carved, insert};
use generator::projects::the_crew::side_cuts;
use kernel_brepkit::Brepkit;

/// Each insert cut square, and then whole, its edges eased and its labels'
/// pockets cut: build123d's volumes. And no edge of it left sharp, off the
/// bed, but the pockets'.
#[test]
fn the_inserts_are_build123ds() {
    for (name, journey, bump, square, whole) in [
        ("deep sea", false, BUMP, 137245.091, 137006.041),
        ("journey", true, 0.0, 96119.96, 95883.946),
    ] {
        let draw = Draw::new(Brepkit::new());
        let side = side_cuts(&draw, journey).unwrap();
        let cut = carved(&draw, side.clone(), bump).unwrap();
        let volume = cut.measure().unwrap().volume;
        assert!((volume - square).abs() < 0.02, "{name}: {volume}");
        let eased = insert(&draw, side, bump).unwrap();
        let volume = eased.measure().unwrap().volume;
        assert!((volume - whole).abs() < 0.02, "{name}: {volume}");
        let sharp = eased.edges().unwrap().into_iter().filter(|edge| {
            let pocket = edge.middle.z > 33.0 && edge.middle.y > 164.0;
            edge.convex == Some(true) && edge.turn >= 65.0 && edge.middle.z > 0.01 && !pocket
        });
        let left: Vec<_> = sharp.map(|edge| edge.middle).collect();
        assert!(left.is_empty(), "{name}: {left:.1?}");
    }
}
