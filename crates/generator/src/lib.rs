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
mod settings;
mod shots;
mod slicer;
mod solid;
mod step;
mod svg;
mod text;

pub use audit::{Finding, Kind, Skip, Skips, Spot};
pub use design::{ArrangeFn, Design, DrawFn, Object, Piece, View};
pub use diff::{Change, Compared, Diffs, diff};
pub use fits::{Fit, Printed};
pub use generate::{Error, File, Generated, Outputs, Progress, Request, generate};
pub use kernel::{
    Edge, EdgeId, EdgeKind, Face, Failed, Kernel, Measure, Mesh, NOTHING, Side, SolidId,
};
pub use pieces::{Kept, kept};
pub use place::{Placement, Plane};
pub use printer::Printer;
pub use profile::{Outline, Placed, Profile, Region, Segment};
pub use project::{Invalid, Project, Typed};
pub use settings::{OrcaSettings, SurfacePattern, Tuning, WallGenerator, WallSequence};
pub use shots::Look;
pub use solid::{Draw, Solid};
pub use step::{Label, labeled};
pub use svg::{svg, svg_path};
pub use text::{FontStyle, text, text_on_line};

/// Every project there is, for a front-end to list and pick from.
pub static PROJECTS: &[&dyn Project] = &[
    &projects::card_box::Project,
    &projects::card_box_fits::Project,
    &projects::clocktower_ghost::Project,
    &projects::dining_light_louver::Project,
    &projects::espresso_tray::Project,
    &projects::feast_for_odin::Project,
    &projects::fox_in_the_forest_box::Project,
    &projects::fox_in_the_forest_score::Project,
    &projects::jenga_box::Project,
    &projects::magic_octagon::Coins,
    &projects::magic_octagon::Thirds,
    &projects::magic_octagon::Gold,
    &projects::magic_octagon_rotating::Project,
    &projects::paper_s3_wallplate::Project,
    &projects::party_sign::Project,
    &projects::set_box::Project,
    &projects::the_crew::DeepSea,
    &projects::the_crew::Journey,
];
