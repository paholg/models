//! Drawing a design, and what comes of it.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::slicer::{self, Laid};
use crate::{
    Draw, Failed, Invalid, Kernel, Object, Piece, Printer, Project, Solid, Spot, Tuning, View,
};
use crate::{Fit, Printed, audit, fits};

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
    /// A slicer project of each object, and one of the design's plates, if
    /// every object on them is drawn.
    pub orca: bool,
    /// Look each object over for sharp edges and slivers.
    pub audit: bool,
    /// Measure how each view's pieces fit each other.
    pub fits: bool,
    /// Measure how each object's pieces print: what's on the bed, and what
    /// overhangs.
    pub printing: bool,
}

/// What was made. Nothing is written anywhere: that's the front-end's.
#[derive(Debug, Default)]
pub struct Generated {
    pub files: Vec<File>,
    /// Empty unless an audit was asked for, or it found nothing.
    pub spots: Vec<Spot>,
    /// How many findings the objects' `skip_audit` passed over.
    pub skipped: usize,
    /// The fits between each view's pieces, if they were asked for.
    pub fits: Vec<Fit>,
    /// How each object's pieces print, if that was.
    pub printed: Vec<Printed>,
    /// What to set by hand, the design's and each drawn object's.
    pub tuning: Vec<Tuning>,
    /// What was made, but not quite as asked: a color with no tool head of
    /// its own, say.
    pub warnings: Vec<String>,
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

/// A STEP file of pieces, each where it sits when assembled.
fn step(draw: &Draw, name: &str, pieces: &[Piece]) -> Result<File, Failed> {
    let sitting: Vec<Solid> = pieces
        .iter()
        .map(|piece| piece.solid.placed(&piece.at))
        .collect::<Result<_, _>>()?;
    Ok(File {
        name: format!("{name}.step"),
        bytes: draw.step(&sitting)?,
    })
}

/// Draws what's asked for, in `kernel`, which holds this one design.
pub fn generate(
    request: &Request,
    kernel: impl Kernel + 'static,
    progress: &dyn Fn(Progress),
) -> Result<Generated, Error> {
    let design = request.project.design(&request.params, &request.printer)?;
    let named = |name: &str| {
        request
            .only
            .as_ref()
            .is_none_or(|only| only.iter().any(|n| n == name))
    };
    let views: Vec<&View> = design.views.iter().filter(|v| named(&v.name)).collect();
    let wanted = |object: &Object| {
        named(&object.name) || views.iter().any(|v| v.uses.contains(&object.name))
    };
    // What's named is there, and what a view uses.
    let is_object = |name: &String| design.objects.iter().any(|o| &o.name == name);
    let is_view = |name: &String| design.views.iter().any(|v| &v.name == name);
    let missing = request
        .only
        .iter()
        .flatten()
        .find(|&name| !is_object(name) && !is_view(name))
        .or_else(|| {
            views
                .iter()
                .flat_map(|v| &v.uses)
                .find(|&name| !is_object(name))
        });
    if let Some(name) = missing {
        return Err(Error::Unknown(name.clone()));
    }

    let draw = Draw::new(kernel);
    let mut generated = Generated {
        tuning: design.tuning.clone(),
        ..Generated::default()
    };
    let failed = |name: &str| {
        let name = name.to_string();
        move |failed| Error::Failed { name, failed }
    };
    let mut drawn: BTreeMap<String, Vec<Piece>> = BTreeMap::new();
    let mut laid = Vec::new();
    for object in design.objects.iter().filter(|o| wanted(o)) {
        let name = &object.name;
        progress(Progress::Drawing { name: name.clone() });
        let pieces = (object.draw)(&draw).map_err(failed(name))?;
        if request.want.step {
            let file = step(&draw, name, &pieces).map_err(failed(name))?;
            generated.files.push(file);
        }
        if request.want.orca {
            let one = Laid::new(&draw, &design, object, &pieces).map_err(failed(name))?;
            laid.push(one);
        }
        if request.want.audit {
            let audited = audit::audit(name, &pieces, &object.skip_audit).map_err(failed(name))?;
            generated.spots.extend(audited.spots);
            generated.skipped += audited.skipped;
        }
        if request.want.printing {
            let printed = fits::printed(name, &pieces).map_err(failed(name))?;
            generated.printed.extend(printed);
        }
        generated.tuning.extend(object.tuning.iter().cloned());
        drawn.insert(name.clone(), pieces);
        progress(Progress::Drawn { name: name.clone() });
    }
    if request.want.orca {
        // The plates, unless some of what goes on them wasn't drawn.
        let on_plates = design.plates.iter().flatten();
        let plates = on_plates.clone().all(|name| drawn.contains_key(name));
        let (files, warnings) = slicer::projects(&laid, &design, &request.printer, plates)?;
        generated.files.extend(files);
        generated.warnings.extend(warnings);
    }
    for view in views {
        let name = &view.name;
        progress(Progress::Drawing { name: name.clone() });
        let pieces = (view.arrange)(&draw, &drawn).map_err(failed(name))?;
        if request.want.step {
            let file = step(&draw, name, &pieces).map_err(failed(name))?;
            generated.files.push(file);
        }
        if request.want.fits {
            let fits = fits::fits(name, &pieces).map_err(failed(name))?;
            generated.fits.extend(fits);
        }
        progress(Progress::Drawn { name: name.clone() });
    }
    Ok(generated)
}
