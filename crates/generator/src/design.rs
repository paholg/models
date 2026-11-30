//! What a project makes: objects to print, and views to look at.

use std::collections::BTreeMap;

use bon::Builder;

use crate::{Draw, Failed, OrcaSettings, Placement, Skip, Solid, Tuning};

/// Draws an object's pieces.
pub type DrawFn = dyn Fn(&Draw) -> Result<Vec<Piece>, Failed>;

/// Arranges a view, from its objects' pieces by their objects' names.
pub type ArrangeFn = dyn Fn(&Draw, &BTreeMap<String, Vec<Piece>>) -> Result<Vec<Piece>, Failed>;

/// What a project makes of its parameters. Nothing in it is drawn yet.
pub struct Design {
    pub objects: Vec<Object>,
    pub views: Vec<View>,
    /// The names of the objects to print together, a plate each; a group that
    /// doesn't fit one plate goes on several.
    pub plates: Vec<Vec<String>>,
    /// How far apart objects go on a plate.
    pub plate_gap: f64,
    /// Applied to every object.
    pub settings: OrcaSettings,
    /// What to set by hand before printing any of it.
    pub tuning: Vec<Tuning>,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            objects: Vec::new(),
            views: Vec::new(),
            plates: Vec::new(),
            plate_gap: 5.0,
            settings: OrcaSettings::default(),
            tuning: Vec::new(),
        }
    }
}

/// Something to print: one or more pieces, which a slicer shows as one
/// object's parts.
pub struct Object {
    pub name: String,
    /// Shown beside its name.
    pub description: String,
    /// Called only when it's wanted. It makes every solid it uses with the
    /// `Draw` it's given, and keeps none from outside.
    pub draw: Box<DrawFn>,
    /// How many to print: a plate it's on gets that many.
    pub count: u32,
    pub settings: OrcaSettings,
    /// What to set by hand before printing it.
    pub tuning: Vec<Tuning>,
    /// What it leaves sharp on purpose.
    pub skip_audit: Vec<Skip>,
}

/// Objects as they go together, with whatever isn't printed, bought hardware
/// say. It draws nothing of an object's.
pub struct View {
    pub name: String,
    pub description: String,
    /// The objects it shows.
    pub uses: Vec<String>,
    /// Given each of those objects' pieces, where they sit when assembled:
    /// what to show.
    pub arrange: Box<ArrangeFn>,
}

/// One part of an object, as it's drawn.
#[derive(Builder, Clone, Debug)]
pub struct Piece {
    pub solid: Solid,
    #[builder(into)]
    pub name: String,
    /// A CSS color's name, or none for its filament's own.
    #[builder(into, default)]
    pub color: String,
    /// Its group in a CAD program's tree: `lid/lid front`.
    #[builder(into, default)]
    pub parent: String,
    /// The slicer's object it's a part of, where one of ours is several of
    /// its: none for one named for ours.
    #[builder(into, default)]
    pub orca_object: String,
    /// From where it's drawn to where it sits when assembled.
    #[builder(default)]
    pub at: Placement,
    /// From where it's drawn to where it's printed.
    #[builder(default)]
    pub place: Placement,
    #[builder(default)]
    pub settings: OrcaSettings,
    /// Whether it's meant to be several solids apart, an inlay's letters
    /// say: one that isn't, and is, is found by an audit.
    #[builder(default)]
    pub several: bool,
}
