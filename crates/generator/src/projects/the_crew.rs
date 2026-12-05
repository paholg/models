//! The Crew's two inserts, each one piece for the whole box, under the
//! manuals. `insert` is what they share, and has the lay of them; each
//! game's own module is what it has beside its main cards, and how it's
//! laid out. Each one's view is the insert with what goes in it.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::{Design, Draw, Failed, Invalid, Object, OrcaSettings, Piece, Solid, View};

mod deep_sea;
mod insert;
mod journey;

pub use deep_sea::DeepSea;
use insert::{Lay, check, contents, insert, pieces};
pub use journey::Journey;

/// Nothing to set: the inserts are as they are.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {}

/// A game's insert as a design: its own cuts beside the main cards, how
/// it's laid out, and what its view adds to the cards and the round tokens,
/// a game's `tokens`.
fn design(
    side: fn(&Draw) -> Result<Vec<Solid>, Failed>,
    lay: Lay,
    tokens: &'static str,
    more: fn(&Draw) -> Result<Vec<Piece>, Failed>,
) -> Result<Design, Invalid> {
    check(lay).map_err(|why| Invalid {
        field: String::new(),
        why: why.into(),
    })?;
    Ok(Design {
        objects: vec![Object {
            name: "insert".into(),
            description: "The insert, as it lies in the box".into(),
            draw: Box::new(move |draw| pieces(draw, insert(draw, side(draw)?, lay)?)),
            count: 1,
            settings: OrcaSettings::default(),
            tuning: Vec::new(),
            skip_audit: Vec::new(),
        }],
        views: vec![View {
            name: "assembly".into(),
            description: "The insert, filled".into(),
            uses: vec!["insert".into()],
            arrange: Box::new(move |draw, objects| {
                let mut out = contents(draw, &objects["insert"], tokens, lay)?;
                out.extend(more(draw)?);
                Ok(out)
            }),
        }],
        // Across a slot cut down to the bed the slicer travels without
        // retracting, after infill and inner walls, and leaves a thread each
        // time. The pinch slots go down that far to reach the bottom of a
        // stack.
        settings: OrcaSettings::builder()
            .reduce_infill_retraction(false)
            .build(),
        ..Design::default()
    })
}
