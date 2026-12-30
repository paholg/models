//! Drawing a design, and what comes of it.

use std::collections::BTreeMap;

use rayon::prelude::*;

use serde_json::Value;

use crate::slicer::{self, Laid};
use crate::{Draw, DynProject, Failed, Invalid, Kernel, Piece, Printer, Solid, Spot, Tuning, View};
use crate::{Fit, Label, Look, Printed, Scene, audit, fits, pieces, shots, step};

/// What to generate.
pub struct Request<'a> {
    pub project: &'a dyn DynProject,
    /// Its parameters, or null for every default.
    pub params: Value,
    pub printer: Printer,
    /// The objects and views to draw, or all of them. A view named takes the
    /// objects it uses with it.
    pub only: Option<Vec<String>>,
    pub want: Outputs,
    /// Where the pictures are of, close up: of the whole, if nowhere.
    pub looks: Vec<Look>,
    /// Objects drawn before, by name, each as [`Outputs::drawn`] made it of
    /// the same project and parameters: they are read instead of drawn again.
    pub drawn: BTreeMap<String, Vec<u8>>,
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
    /// Pictures of each object and view that's named, or of all if none
    /// is: from all round, or close up wherever the request looks.
    pub shots: bool,
    /// Each object's pieces as they sit, kept to compare with another
    /// drawing of them: see [`crate::diff`].
    pub pieces: bool,
    /// Each object's pieces with all that's known of them, to hand back in
    /// [`Request::drawn`].
    pub drawn: bool,
    /// Triangles and lines of each object and view, to draw on a screen.
    pub scene: bool,
}

/// What was made. Nothing is written anywhere: that's the front-end's.
#[derive(Debug, Default)]
pub struct Generated {
    pub files: Vec<File>,
    /// What to draw on a screen, if that was asked for.
    pub scenes: Vec<Scene>,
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
    let labels: Vec<Label> = pieces
        .iter()
        .map(|piece| Label {
            name: piece.name.clone(),
            color: piece.color.clone(),
            parent: piece.parent.clone(),
        })
        .collect();
    Ok(File {
        name: format!("{name}.step"),
        bytes: step::labeled(&draw.step(&sitting)?, &labels, name)?,
    })
}

/// What came of drawing one object.
struct Made {
    name: String,
    pieces: Vec<Piece>,
    files: Vec<File>,
    scene: Option<Scene>,
    laid: Option<Laid>,
    spots: Vec<Spot>,
    skipped: usize,
    printed: Vec<Printed>,
    tuning: Vec<Tuning>,
}

/// What came of arranging one view.
struct Shown {
    files: Vec<File>,
    scene: Option<Scene>,
    fits: Vec<Fit>,
}

fn failed(name: &str) -> impl Fn(Failed) -> Error {
    let name = name.to_string();
    move |failed| Error::Failed {
        name: name.clone(),
        failed,
    }
}

/// Draws what's asked for: each object in a kernel of its own, from
/// `kernels`, on a thread of its own, as far as there are threads, and
/// then each view likewise, with what it uses read into its kernel.
///
/// Each thread asks the project for its design again, so what a design
/// holds needn't cross threads: nor can what one object's drawing keeps
/// be there for another's.
pub fn generate<K: Kernel + Send + 'static>(
    request: &Request,
    kernels: impl Fn() -> K + Sync,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<Generated, Error> {
    let designed = || request.project.design(&request.params, &request.printer);
    let design = designed()?;
    let named = |name: &str| {
        request
            .only
            .as_ref()
            .is_none_or(|only| only.iter().any(|n| n == name))
    };
    let views: Vec<usize> = (0..design.views.len())
        .filter(|&i| named(&design.views[i].name))
        .collect();
    let used = |name: &String| views.iter().any(|&i| design.views[i].uses.contains(name));
    let wanted: Vec<usize> = (0..design.objects.len())
        .filter(|&i| named(&design.objects[i].name) || used(&design.objects[i].name))
        .collect();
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
                .flat_map(|&i| &design.views[i].uses)
                .find(|&name| !is_object(name))
        });
    if let Some(name) = missing {
        return Err(Error::Unknown(name.clone()));
    }

    let want = request.want;
    let object = |design: &mut Result<crate::Design, Invalid>, &i: &usize| {
        let design = design.as_ref().map_err(Clone::clone)?;
        let object = &design.objects[i];
        let name = &object.name;
        let failed = failed(name);
        progress(Progress::Drawing { name: name.clone() });
        let draw = Draw::new(kernels());
        let pieces = match request.drawn.get(name) {
            Some(drawn) => pieces::read(&draw, drawn),
            None => (object.draw)(&draw),
        }
        .map_err(&failed)?;
        let mut files = Vec::new();
        if want.step {
            files.push(step(&draw, name, &pieces).map_err(&failed)?);
        }
        if want.pieces {
            files.push(File {
                name: format!("{name}.pieces"),
                bytes: pieces::keep(&pieces).map_err(&failed)?,
            });
        }
        if want.drawn {
            files.push(File {
                name: format!("{name}.drawn"),
                bytes: pieces::write(&pieces).map_err(&failed)?,
            });
        }
        // A view's own scene shows what it uses, so only what's named has one.
        let scene = match want.scene && named(name) {
            true => Some(Scene::of(name, &pieces).map_err(&failed)?),
            false => None,
        };
        let laid = match want.orca {
            true => Some(Laid::new(&draw, design, object, &pieces).map_err(&failed)?),
            false => None,
        };
        let pictured = want.shots && named(name);
        let audited = match want.audit || (pictured && request.looks.contains(&Look::Audit)) {
            true => audit::audit(name, &pieces, &object.skip_audit).map_err(&failed)?,
            false => audit::Audited::default(),
        };
        if pictured {
            let spots = (!request.looks.is_empty()).then(|| {
                let looks = request.looks.iter().flat_map(|look| match look {
                    Look::At(at) => vec![*at],
                    Look::Audit => audited.spots.iter().map(|spot| spot.at).collect(),
                });
                looks.collect::<Vec<_>>()
            });
            files.extend(shots::shots(name, &pieces, spots.as_deref()).map_err(&failed)?);
        }
        let (spots, skipped) = match want.audit {
            true => (audited.spots, audited.skipped),
            false => (Vec::new(), 0),
        };
        let printed = match want.printing {
            true => fits::printed(name, &pieces).map_err(&failed)?,
            false => Vec::new(),
        };
        progress(Progress::Drawn { name: name.clone() });
        Ok::<_, Error>(Made {
            name: name.clone(),
            pieces,
            files,
            scene,
            laid,
            spots,
            skipped,
            printed,
            tuning: object.tuning.clone(),
        })
    };
    // In the design's order, however they're done.
    let made: Vec<Made> = wanted
        .par_iter()
        .map_init(designed, object)
        .collect::<Result<_, _>>()?;

    let mut generated = Generated {
        tuning: design.tuning.clone(),
        ..Generated::default()
    };
    let mut drawn: BTreeMap<String, Vec<Piece>> = BTreeMap::new();
    let mut laid = Vec::new();
    for made in made {
        generated.files.extend(made.files);
        generated.scenes.extend(made.scene);
        laid.extend(made.laid);
        generated.spots.extend(made.spots);
        generated.skipped += made.skipped;
        generated.printed.extend(made.printed);
        generated.tuning.extend(made.tuning);
        drawn.insert(made.name, made.pieces);
    }
    if want.orca {
        // The plates, unless some of what goes on them wasn't drawn.
        let on_plates = design.plates.iter().flatten();
        let plates = on_plates.clone().all(|name| drawn.contains_key(name));
        let (files, warnings) = slicer::projects(
            request.project.name(),
            &laid,
            &design,
            &request.printer,
            plates,
        )?;
        generated.files.extend(files);
        generated.warnings.extend(warnings);
    }

    let view = |design: &mut Result<crate::Design, Invalid>, &i: &usize| {
        let design = design.as_ref().map_err(Clone::clone)?;
        let view: &View = &design.views[i];
        let name = &view.name;
        let failed = failed(name);
        progress(Progress::Drawing { name: name.clone() });
        // What it uses, each piece read into its own kernel from the one
        // that drew it.
        let draw = Draw::new(kernels());
        let mut own: BTreeMap<String, Vec<Piece>> = BTreeMap::new();
        for used in &view.uses {
            let pieces = drawn[used].iter().map(|piece| {
                let solid = draw.load(&piece.solid.dump()?)?;
                Ok(Piece {
                    solid,
                    ..piece.clone()
                })
            });
            own.insert(
                used.clone(),
                pieces.collect::<Result<_, _>>().map_err(&failed)?,
            );
        }
        let pieces = (view.arrange)(&draw, &own).map_err(&failed)?;
        let mut files = Vec::new();
        if want.step {
            files.push(step(&draw, name, &pieces).map_err(&failed)?);
        }
        if want.shots && named(name) {
            let at = |look: &Look| match look {
                Look::At(at) => Some(*at),
                Look::Audit => None,
            };
            let spots = (!request.looks.is_empty())
                .then(|| request.looks.iter().filter_map(at).collect::<Vec<_>>());
            files.extend(shots::shots(name, &pieces, spots.as_deref()).map_err(&failed)?);
        }
        let fits = match want.fits {
            true => fits::fits(name, &pieces, &|| Draw::new(kernels())).map_err(&failed)?,
            false => Vec::new(),
        };
        progress(Progress::Drawn { name: name.clone() });
        let scene = match want.scene {
            true => Some(Scene::of(name, &pieces).map_err(&failed)?),
            false => None,
        };
        Ok::<_, Error>(Shown { files, scene, fits })
    };
    let shown: Vec<Shown> = views
        .par_iter()
        .map_init(designed, view)
        .collect::<Result<_, _>>()?;
    for shown in shown {
        generated.files.extend(shown.files);
        generated.scenes.extend(shown.scene);
        generated.fits.extend(shown.fits);
    }
    Ok(generated)
}
