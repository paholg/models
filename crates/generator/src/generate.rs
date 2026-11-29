//! Drawing a design, and what comes of it.

use serde_json::Value;

use crate::{Failed, Invalid, Kernel, Printer, Project, Spot, Tuning};

/// What to generate.
pub struct Request<'a> {
    pub project: &'a dyn Project,
    /// Its parameters, or null for every default.
    pub params: Value,
    pub printer: Printer,
    /// The objects and views to draw, or all of them. A view named takes the
    /// objects it uses with it.
    pub only: Option<Vec<String>>,
    pub want: Outputs,
}

/// Which files to make of what's drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Outputs {
    /// A STEP file of each object and view.
    pub step: bool,
    /// A slicer project of each object, and one of the plates.
    pub orca: bool,
    /// Look each object over for sharp edges and slivers.
    pub audit: bool,
}

/// What was made. Nothing is written anywhere: that's the front-end's.
#[derive(Debug, Default)]
pub struct Generated {
    pub files: Vec<File>,
    /// Empty unless an audit was asked for, or it found nothing.
    pub spots: Vec<Spot>,
    /// What to set by hand, the design's and each drawn object's.
    pub tuning: Vec<Tuning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// As a front-end might save it: `panels.step`.
    pub name: String,
    pub bytes: Vec<u8>,
}

/// How far along it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    Drawing { name: String },
    Drawn { name: String },
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Invalid(#[from] Invalid),
    #[error("no object or view named {0}")]
    Unknown(String),
    #[error("{name}: {failed}")]
    Failed { name: String, failed: Failed },
}

/// Draws what's asked for, in `kernel`, which holds this one design.
pub fn generate(
    request: &Request,
    kernel: impl Kernel + 'static,
    progress: &dyn Fn(Progress),
) -> Result<Generated, Error> {
    let _ = (request, kernel, progress);
    todo!("draw the design's objects and views, and write what's wanted of them")
}
