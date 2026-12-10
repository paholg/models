//! A ghost for the end of a wand, with its one last vote in its mouth, in a
//! slot, to take when it's spent.
//!
//! The wand is a hexagonal pencil, pressed into a socket in the ghost's hem
//! and pulled out again to put away: three thin walls in the socket spring
//! against three of its flats. The ghost prints standing, the vote face
//! down.
//!
//! Under the hem, the ghost stands on a rim that follows its edge and on a
//! boss round the socket, with a groove between that rises to a rounded
//! peak, higher under the hem's ripples, its sides at 45° to print without
//! support.
//!
//! The vote has a steel plate sealed in its middle, and a disc magnet above
//! the slot holds it. The ghost and the vote are separate prints, and each
//! pauses for what goes in it, then prints over.
//!
//! The ghost's face is white with black eyes and a black mouth inlaid,
//! flush with it. The slot leaves the mouth, its lips rounded over into the
//! face, its sides a long way to lead the vote in at an angle, and is lined
//! with black, so that no white shows down it.
//!
//! Each ghost has a style: its eyes, its mouth and its sheet's texture.
//! Each mouth places the slot, which is the same size wherever it is, with
//! the magnets beside it as ever, and takes in its opening. The folds fade
//! out round the eyes and mouth. The ghosts to print are each an object,
//! named for its eyes, set at random from a seed.
//!
//! A traveler's wand has a compass rose on it, in quarters of red and blue,
//! which its ghost goes on over when it dies: the socket's outline right
//! through it, to slide along the pencil. Its red is one piece, the
//! quarters joined by a core inside the blue ones, which are shells over
//! it: so that no quarter is held only by its seams.
//!
//! "fit" is the socket alone, at each of its presses, to try on a pencil:
//! the dots on each count from the loosest. The view "assembly" is every
//! ghost on its pencil, holding its vote, and "travelers" a traveler's
//! wand, alive and dead.

use std::collections::BTreeMap;

use glam::dvec3;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Failed, Invalid, Kind, Object, OrcaSettings, Piece, Placement, Printer, Project,
    Skip, SurfacePattern, View,
};

mod face;
mod ghost;
mod sheet;
mod slot;
mod styles;
mod wand;

use sheet::Style;

/// How many ghosts to print, and travelers' roses, and what the ghosts'
/// eyes, mouths and textures are paired by: with the same seed, they're
/// the same ghosts.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    pub ghosts: u32,
    pub seed: u32,
    pub travelers: u32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            ghosts: 20,
            seed: 1,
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

/// Pieces moved by `at`, in a group of their own, named for it.
fn grouped(name: &str, at: Placement, pieces: Vec<Piece>) -> Vec<Piece> {
    pieces
        .into_iter()
        .map(|mut piece| {
            piece.at = at * piece.at;
            piece.parent = if piece.parent.is_empty() {
                name.to_string()
            } else {
                format!("{name}/{name} {}", piece.parent)
            };
            piece.name = format!("{name} {}", piece.name);
            piece
        })
        .collect()
}

/// The vote in a ghost's mouth, face up.
fn held(style: &Style, vote: &[Piece]) -> Result<Vec<Piece>, Failed> {
    let holds = ghost::holds(style)?;
    Ok(vote
        .iter()
        .cloned()
        .map(|mut piece| {
            piece.at = holds * piece.at;
            piece
        })
        .collect())
}

fn pencil(draw: &Draw) -> Result<Piece, Failed> {
    Ok(Piece::builder()
        .solid(wand::pencil(draw)?)
        .name("pencil")
        .color("gray20")
        .build())
}

pub struct ClocktowerGhost;

impl Project for ClocktowerGhost {
    type Params = Params;

    fn name(&self) -> &'static str {
        "blood-on-the-clocktower-ghost"
    }

    fn description(&self) -> &'static str {
        "A ghost for the end of a wand, with its last vote in its mouth"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let wrong = |field: &str, why: String| Invalid {
            field: field.into(),
            why,
        };
        let ghosts = styles::styles(params.ghosts as usize, params.seed)
            .map_err(|why| wrong("ghosts", why))?;
        let pause = ghost::pause().map_err(|failed| wrong("", failed.to_string()))?;
        let object =
            |name: &str, description: String, count: u32, draw: Box<crate::DrawFn>| Object {
                name: name.into(),
                description,
                draw,
                count,
                settings: OrcaSettings::default(),
                tuning: Vec::new(),
                skip_audit: Vec::new(),
            };
        let mut objects = Vec::new();
        for style in &ghosts {
            let drawn = style.clone();
            objects.push(Object {
                settings: OrcaSettings::builder().pauses(vec![pause]).build(),
                // The skin is in flats, as brepkit will cut it: where the
                // eyes, the mouth and the slot cross their edges are
                // slivers, narrower than prints.
                skip_audit: vec![Skip::new("the skin's flats", |found, _| {
                    found.kind == Kind::Sliver
                })],
                ..object(
                    &style.eyes,
                    format!(
                        "{} mouth, {}; standing, pausing for its magnets",
                        style.mouth, style.texture
                    ),
                    1,
                    Box::new(move |draw| ghost::ghost(draw, &drawn, pause)),
                )
            });
        }
        objects.push(Object {
            settings: vote_settings(),
            ..object(
                "vote",
                "Face down, pausing for its insert".into(),
                params.ghosts,
                Box::new(wand::vote),
            )
        });
        objects.push(object(
            "traveler",
            "A traveler's compass rose, red and blue; flat".into(),
            params.travelers,
            Box::new(wand::traveler),
        ));
        objects.push(object(
            "fit",
            "The socket alone, at each press, to try on a pencil".into(),
            1,
            Box::new(wand::fit),
        ));
        let names: Vec<String> = ghosts.iter().map(|style| style.eyes.clone()).collect();
        let mut shown = names.clone();
        shown.push("vote".into());
        // The ghost a dead traveler is shown with.
        let dead = ghosts[0].clone();
        let all = ghosts.clone();
        Ok(Design {
            objects,
            views: vec![
                View {
                    name: "assembly".into(),
                    description: "Each ghost on its pencil, its vote in its mouth".into(),
                    uses: shown,
                    // In rows, each on its pencil, its vote in its mouth,
                    // face up.
                    arrange: Box::new(move |draw, objects| {
                        let pitch = sheet::D + 2.0 * sheet::BELL + 8.0;
                        let columns = 5;
                        let mut out = Vec::new();
                        for (k, style) in all.iter().enumerate() {
                            let at = Placement::moved(dvec3(
                                pitch * (k % columns) as f64,
                                -pitch * (k / columns) as f64,
                                0.0,
                            ));
                            let mut pieces = objects[&style.eyes].clone();
                            pieces.extend(held(style, &objects["vote"])?);
                            pieces.push(pencil(draw)?);
                            out.extend(grouped(&style.eyes, at, pieces));
                        }
                        Ok(out)
                    }),
                },
                View {
                    name: "travelers".into(),
                    description: "A traveler's wand, alive and dead".into(),
                    uses: vec![dead.eyes.clone(), "vote".into(), "traveler".into()],
                    // Alive, with its rose alone, and dead, its ghost on
                    // over it.
                    arrange: Box::new(move |draw, objects: &BTreeMap<String, Vec<Piece>>| {
                        let mut wand = objects["traveler"].clone();
                        wand.push(pencil(draw)?);
                        let mut over = wand.clone();
                        over.extend(objects[&dead.eyes].iter().cloned());
                        over.extend(held(&dead, &objects["vote"])?);
                        let beside = Placement::moved(dvec3(wand::ROSE_D + 8.0, 0.0, 0.0));
                        let mut out = grouped("alive", Placement::IDENTITY, wand);
                        out.extend(grouped("dead", beside, over));
                        Ok(out)
                    }),
                },
            ],
            // Apart: the vote's layers are thinner than the ghost's.
            plates: vec![names, vec!["vote".into()], vec!["traveler".into()]],
            ..Design::default()
        })
    }
}
