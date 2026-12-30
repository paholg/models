//! What the page and the module that draws say to each other.
//!
//! They are two wasm modules, so that the one that draws can be replaced
//! while the page stays as it is. The page may also call modules that were
//! built from older commits, to compare with, so a field added here needs a
//! default.
//!
//! A call and its reply are each JSON, and beside it a list of byte buffers
//! that the JSON refers to by their places in the list. Triangles and files go
//! in buffers, because a browser hands those between threads without copying.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A buffer's place in the list that goes with the JSON.
pub type Buffer = usize;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Call {
    /// Every project the module has: a `Vec<Project>`.
    Projects,
    /// What a project makes of its parameters: a `Result<Plan, Invalid>`.
    Plan(Job),
    /// Draws objects and views: a [`Drawn`].
    Draw {
        job: Job,
        /// What to draw, or all of it if this is empty.
        only: Vec<String>,
        want: Vec<Want>,
        /// The objects whose drawings are handed back rather than drawn
        /// again: each one's buffer holds what [`Want::Drawn`] made of it.
        drawn: Vec<String>,
    },
    /// Which pieces may differ between two [`Want::Pieces`] files, which are
    /// the two buffers: a `Vec<Differing>`. Either is empty for an object that
    /// wasn't or isn't there.
    Differing,
    /// What a change does to one of those pieces, with the same buffers: a
    /// [`Compared`].
    Compare {
        number: usize,
        /// Whether to give the piece as it was and as it is, for one that
        /// takes too long to cut from itself.
        whole: bool,
    },
}

/// A project, and what to make it with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub project: String,
    /// Those that differ from their defaults: null if none do.
    pub params: Value,
    pub printer: Printer,
}

/// A Snapmaker U1, for whatever is left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Printer {
    pub toolheads: u8,
    pub bed: [f64; 3],
    pub nozzle: f64,
    pub variants: u8,
}

impl Default for Printer {
    fn default() -> Self {
        Self {
            toolheads: 4,
            bed: [270.0; 3],
            nozzle: 0.4,
            variants: 8,
        }
    }
}

/// Something to make of what is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Want {
    Step,
    Orca,
    Pieces,
    Drawn,
    Scene,
    Audit,
    Fits,
    Printing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub description: String,
    /// Its parameters, as JSON Schema.
    pub schema: Value,
}

/// Why a project turns its parameters down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Invalid {
    /// The path of the parameter at fault, or nothing if no one parameter is.
    pub field: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Plan {
    pub objects: Vec<Object>,
    pub views: Vec<View>,
    pub plates: Vec<Vec<String>>,
    pub tuning: Vec<Tuning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub name: String,
    pub description: String,
    pub count: u32,
    pub tuning: Vec<Tuning>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub name: String,
    pub description: String,
    /// The objects it shows.
    pub uses: Vec<String>,
}

/// Something to set by hand before printing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    pub name: String,
    pub value: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Drawn {
    pub files: Vec<File>,
    pub scenes: Vec<Scene>,
    pub report: Report,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub name: String,
    pub bytes: Buffer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub shapes: Vec<Shape>,
}

/// One piece, to show. Its buffers are described at the generator's `Shape`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub name: String,
    pub parent: String,
    pub color: Option<[f64; 3]>,
    /// Of `f32`s, as `normals` and `creases` are.
    pub positions: Buffer,
    pub normals: Buffer,
    /// Of `u32`s.
    pub faces: Buffer,
    pub creases: Buffer,
    /// Of `f64`s, [`EDGE`] to an edge: its kind, its ends, its middle, which
    /// way it runs there, and its length.
    pub edges: Buffer,
    /// The columns of a matrix, and then a move.
    pub at: [f64; 12],
    pub place: [f64; 12],
}

/// How many numbers an edge is.
pub const EDGE: usize = 14;
/// The kinds of edge, as the first of those numbers.
pub const LINE: f64 = 0.0;
pub const ARC: f64 = 1.0;
pub const CURVE: f64 = 2.0;

/// What was found by looking at what was drawn.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Report {
    pub spots: Vec<Spot>,
    /// How many spots are left as they are on purpose.
    pub skipped: usize,
    pub fits: Vec<Fit>,
    pub printed: Vec<Printed>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub said: String,
    pub at: [f64; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fit {
    pub pieces: [String; 2],
    pub gap: f64,
    pub overlap: bool,
    pub at: [f64; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Printed {
    pub piece: String,
    pub bed: f64,
    pub overhang: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Differing {
    pub piece: String,
    pub number: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Compared {
    pub parts: Vec<Part>,
    /// Why the piece is whole rather than cut, if it is.
    pub why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// `common`, `added` or `removed`, or `old` or `new` for a whole piece.
    pub kind: String,
    pub shape: Shape,
}

/// What a worker says to the page, as JSON. A reply's buffers come with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Said {
    Ready,
    Done {
        /// The reply, or why there is none.
        reply: Result<String, String>,
        /// How much memory the module has grown to, in bytes.
        memory: usize,
    },
    /// The module panicked, which it can't go on from.
    Panicked(String),
}
