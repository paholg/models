//! The Magic Octagon's coins. `designs::coin` has how they're made: two
//! halves, printed face down, with the arrows inlaid, which glue together
//! only one way.
//!
//! In each project a coin is an object, of both halves and what's inlaid in
//! them; the plate is one of each; and the view is all of them put together.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::designs::coin::{Coin, HALF_COLORS, Mark, Shape, design};
use crate::{Design, Invalid, Printer, Project};

/// Nothing to set: the coins are as they are.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {}

/// The coin with its arrows a quarter turn apart: one of each shape, the
/// octagon, the round coin and the reeded one, whose bumps are where the
/// octagon's vertices would be.
pub struct Coins;

impl Project for Coins {
    type Params = Params;

    fn name(&self) -> &'static str {
        "magic-octagon-coin"
    }

    fn description(&self) -> &'static str {
        "The Magic Octagon's coin, its arrows a quarter turn apart: octagonal, round and reeded"
    }

    fn design(&self, _: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let coins = Shape::ALL
            .map(|shape| (shape.name(), Coin::builder().shape(shape).build()))
            .to_vec();
        Ok(design(
            coins,
            "Both halves face down, and their arrows",
            "Each shape, glued",
        ))
    }
}

/// The coin with its arrows a third of a turn apart, not a quarter. Two
/// shapes: round; and round with a reeded edge, which has a bump every 30
/// degrees, so that each arrow points at one.
pub struct Thirds;

impl Project for Thirds {
    type Params = Params;

    fn name(&self) -> &'static str {
        "magic-octagon-coin-120"
    }

    fn description(&self) -> &'static str {
        "The Magic Octagon's coin, its arrows a third of a turn apart: round and reeded"
    }

    fn design(&self, _: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let coins = [Shape::Round, Shape::Knurled]
            .map(|shape| {
                let coin = Coin::builder()
                    .shape(shape)
                    .angles([0.0, 120.0])
                    .bumps(12)
                    .build();
                (shape.name(), coin)
            })
            .to_vec();
        Ok(design(
            coins,
            "Both halves face down, and their arrows",
            "Each shape, glued",
        ))
    }
}

/// The coin reeded but without the bumps, and gold on both faces. Three of
/// them, their marks black and a quarter turn apart: an arrow on each face;
/// an arrow on one and a line, an arrow without its head, on the other; and
/// one with nothing on it.
pub struct Gold;

impl Project for Gold {
    type Params = Params;

    fn name(&self) -> &'static str {
        "magic-octagon-gold"
    }

    fn description(&self) -> &'static str {
        "The Magic Octagon's coin in gold, reeded: with two arrows, an arrow and a line, and \
         plain"
    }

    fn design(&self, _: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let coins = [
            ("arrows", [Mark::Arrow, Mark::Arrow]),
            ("line", [Mark::Arrow, Mark::Line]),
            ("plain", [Mark::Nothing, Mark::Nothing]),
        ]
        .map(|(name, marks)| {
            let coin = Coin::builder()
                .shape(Shape::Knurled)
                .marks(marks)
                .colors([HALF_COLORS[0]; 2])
                .bumps(0)
                .build();
            (name, coin)
        })
        .to_vec();
        Ok(design(
            coins,
            "Both halves face down, and what's inlaid",
            "Each coin, glued",
        ))
    }
}
