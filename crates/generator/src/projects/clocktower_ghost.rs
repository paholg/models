//! A ghost for the end of a wand, with its one last vote in its mouth, in a
//! slot, to take when it's spent.
//!
//! The wand is a hexagonal pencil, pressed into a socket in the ghost's hem
//! and pulled out again to put away: three thin walls in the socket spring
//! against three of its flats. The vote prints face down.
//!
//! The vote has a steel plate sealed in its middle, and a disc magnet above
//! the slot holds it. The ghost and the vote are separate prints, and each
//! pauses for what goes in it, then prints over.
//!
//! A traveler's wand has a compass rose on it, in quarters of red and blue,
//! which its ghost goes on over when it dies: the socket's outline right
//! through it, to slide along the pencil. Its red is one piece, the
//! quarters joined by a core inside the blue ones, which are shells over
//! it: so that no quarter is held only by its seams.
//!
//! "fit" is the socket alone, at each of its presses, to try on a pencil:
//! the dots on each count from the loosest.

use schemars::JsonSchema;
use serde::Deserialize;

use crate::{Design, Invalid, Object, OrcaSettings, Printer, SurfacePattern, Typed};

mod wand;

/// How many ghosts to print, and travelers' roses.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    pub ghosts: u32,
    pub travelers: u32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            ghosts: 20,
            travelers: 5,
        }
    }
}

/// The vote's layers are thin, for its chamfered edges and for the room
/// over its insert to be more than a layer.
fn vote_settings() -> OrcaSettings {
    OrcaSettings::builder()
        .layer_height(0.1)
        .top_surface_pattern(SurfacePattern::HilbertCurve)
        .bottom_surface_pattern(SurfacePattern::HilbertCurve)
        // What bridges the insert's hollow is a layer's height, not the
        // nozzle's: a thick bridge is a round thread the nozzle's width,
        // 0.4, hanging that far below the nozzle, down onto the insert's
        // top, which is 0.4 under the bridge's layer top.
        .thick_bridges(false)
        .thick_internal_bridges(false)
        .pauses(vec![wand::VOTE_PAUSE])
        .build()
}

pub struct Project;

impl Typed for Project {
    type Params = Params;

    fn name(&self) -> &'static str {
        "blood-on-the-clocktower-ghost"
    }

    fn description(&self) -> &'static str {
        "A ghost for the end of a wand, with its last vote in its mouth"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let object = |name: &str, description: &str, count: u32, draw: Box<crate::DrawFn>| Object {
            name: name.into(),
            description: description.into(),
            draw,
            count,
            settings: OrcaSettings::default(),
            tuning: Vec::new(),
            skip_audit: Vec::new(),
        };
        Ok(Design {
            objects: vec![
                Object {
                    settings: vote_settings(),
                    ..object(
                        "vote",
                        "Face down, pausing for its insert",
                        params.ghosts,
                        Box::new(wand::vote),
                    )
                },
                object(
                    "traveler",
                    "A traveler's compass rose, red and blue; flat",
                    params.travelers,
                    Box::new(wand::traveler),
                ),
                object(
                    "fit",
                    "The socket alone, at each press, to try on a pencil",
                    1,
                    Box::new(wand::fit),
                ),
            ],
            // Apart: the vote's layers are thinner than the ghost's.
            plates: vec![vec!["vote".into()], vec!["traveler".into()]],
            ..Design::default()
        })
    }
}
