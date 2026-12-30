//! Generates and audits models. Knows nothing of any printer or setup: those
//! are its front-ends', which hand it a [`Printer`] and a [`Kernel`].
//!
//! A [`Project`] turns parameters into a [`Design`]: the objects to print and
//! the views to look at, each drawn only when it's wanted. [`generate`] draws
//! them, and returns what it made as bytes.

mod audit;
mod design;
pub mod designs;
mod diff;
mod fill;
mod fits;
mod generate;
mod kernel;
mod layout;
mod orca;
mod pieces;
mod place;
mod printer;
mod profile;
mod project;
pub mod projects;
mod scene;
mod settings;
mod shots;
mod slicer;
mod solid;
mod step;
mod svg;
mod text;

pub use audit::{Finding, Kind, Skip, Skips, Spot};
pub use design::{ArrangeFn, Design, DrawFn, Object, Piece, View};
pub use diff::{Change, Compared, Differs, Diffs, diff, parts};
pub use fits::{Fit, Printed};
pub use generate::{Error, File, Generated, Outputs, Progress, Request, generate};
pub use kernel::{
    Edge, EdgeId, EdgeKind, Face, Failed, Kernel, Measure, Mesh, NOTHING, Side, SolidId,
};
pub use pieces::{Kept, kept};
pub use place::{Placement, Plane};
pub use printer::Printer;
pub use profile::{Outline, Placed, Profile, Region, Segment};
pub use project::{DynProject, Invalid, Project};
pub use scene::{Scene, Shape, kept_shape};
pub use settings::{OrcaSettings, SurfacePattern, Tuning, WallGenerator, WallSequence};
pub use shots::Look;
pub use solid::{Draw, Solid};
pub use step::{Label, labeled};
pub use svg::{svg, svg_path};
pub use text::{FontStyle, add_font, text, text_on_line};

/// Every project there is, for a front-end to list and pick from.
pub static PROJECTS: &[&dyn DynProject] = &[
    &projects::card_box::CardBox,
    &projects::card_box_fits::CardBoxFits,
    &projects::clocktower_ghost::ClocktowerGhost,
    &projects::dining_light_louver::DiningLightLouver,
    &projects::espresso_tray::EspressoTray,
    &projects::feast_for_odin::FeastForOdin,
    &projects::fox_in_the_forest_box::FoxInTheForestBox,
    &projects::fox_in_the_forest_score::FoxInTheForestScore,
    &projects::jenga_box::JengaBox,
    &projects::magic_octagon::Coins,
    &projects::magic_octagon::Thirds,
    &projects::magic_octagon::Gold,
    &projects::magic_octagon_rotating::MagicOctagonRotating,
    &projects::paper_s3_wallplate::PaperS3Wallplate,
    &projects::party_sign::PartySign,
    &projects::sendspin_audio::SendspinAudio,
    &projects::set_box::SetBox,
    &projects::sunlight_lamp_mount::SunlightLampMount,
    &projects::the_crew::DeepSea,
    &projects::the_crew::Journey,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A project that isn't in the catalog has no link to it on the page.
    #[test]
    fn the_catalog_has_each_project_once() {
        let mut known: Vec<&str> = PROJECTS.iter().map(|project| project.name()).collect();
        let projects = catalog::CATEGORIES.iter().flat_map(|c| c.projects);
        let designs = projects.flat_map(|project| project.designs);
        let mut listed: Vec<&str> = designs.map(|design| design.generator).collect();
        known.sort_unstable();
        listed.sort_unstable();
        assert_eq!(listed, known);
    }
}
