//! What the page asks for, asked of the generator.

use bytemuck::Pod;
use generator::{
    Draw, DynProject, EdgeKind, Kept, Outputs, PROJECTS, Placement, Printer, Request, Shape,
    Tuning, generate, kept, kept_shape, parts,
};
use glam::DVec3;
use js_sys::{Array, Uint8Array};
use kernel_brepkit::Brepkit;
use serde::Serialize;
use wire::{Buffer, Call, Job, Want};

fn said(why: impl std::fmt::Display) -> String {
    why.to_string()
}

fn text(reply: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(reply).map_err(said)
}

/// Answers a call, and adds its answer's buffers to `made`.
pub fn answer(call: Call, given: &[Uint8Array], made: &Array) -> Result<String, String> {
    match call {
        Call::Projects => text(
            &PROJECTS
                .iter()
                .map(|project| wire::Project {
                    name: project.name().into(),
                    description: project.description().into(),
                    schema: project.params().into(),
                })
                .collect::<Vec<_>>(),
        ),
        Call::Plan(job) => text(&plan(&job)?),
        Call::Draw {
            job,
            only,
            want,
            drawn,
        } => {
            let wants = |one: Want| want.contains(&one);
            let request = Request {
                project: project(&job.project)?,
                printer: printer(&job.printer),
                params: job.params,
                only: (!only.is_empty()).then_some(only),
                want: Outputs {
                    step: wants(Want::Step),
                    orca: wants(Want::Orca),
                    audit: wants(Want::Audit),
                    fits: wants(Want::Fits),
                    printing: wants(Want::Printing),
                    shots: false,
                    pieces: wants(Want::Pieces),
                    drawn: wants(Want::Drawn),
                    scene: wants(Want::Scene),
                },
                looks: Vec::new(),
                drawn: drawn
                    .into_iter()
                    .zip(given)
                    .map(|(name, bytes)| (name, bytes.to_vec()))
                    .collect(),
            };
            text(&draw(&request, made)?)
        }
        Call::Differing => {
            let mut all = Vec::new();
            for (number, (old, new)) in pairs(given)?.iter().enumerate() {
                let same = old.as_ref().map(|old| &old.dump) == new.as_ref().map(|new| &new.dump);
                if let Some(piece) = old.as_ref().or(new.as_ref())
                    && !same
                {
                    let piece = piece.name.clone();
                    all.push(wire::Differing { piece, number });
                }
            }
            text(&all)
        }
        Call::Compare { number, whole } => {
            let pairs = pairs(given)?;
            let (old, new) = pairs
                .get(number)
                .ok_or_else(|| format!("there is no piece {number}"))?;
            text(&compare(old.as_ref(), new.as_ref(), whole, made)?)
        }
    }
}

fn project(name: &str) -> Result<&'static dyn DynProject, String> {
    PROJECTS
        .iter()
        .copied()
        .find(|p| p.name() == name)
        .ok_or_else(|| format!("no project named {name}"))
}

fn printer(on: &wire::Printer) -> Printer {
    Printer {
        toolheads: on.toolheads,
        bed: DVec3::from_array(on.bed),
        nozzle: on.nozzle,
        variants: on.variants,
    }
}

fn tuning(tuning: &[Tuning]) -> Vec<wire::Tuning> {
    tuning
        .iter()
        .map(|t| wire::Tuning {
            name: t.name.clone(),
            value: t.value.clone(),
            why: t.why.clone(),
        })
        .collect()
}

fn plan(job: &Job) -> Result<Result<wire::Plan, wire::Invalid>, String> {
    let made = project(&job.project)?.design(&job.params, &printer(&job.printer));
    Ok(made
        .map(|design| wire::Plan {
            objects: design
                .objects
                .iter()
                .map(|o| wire::Object {
                    name: o.name.clone(),
                    description: o.description.clone(),
                    count: o.count,
                    tuning: tuning(&o.tuning),
                })
                .collect(),
            views: design
                .views
                .iter()
                .map(|v| wire::View {
                    name: v.name.clone(),
                    description: v.description.clone(),
                    uses: v.uses.clone(),
                })
                .collect(),
            tuning: tuning(&design.tuning),
            plates: design.plates,
        })
        .map_err(|invalid| wire::Invalid {
            field: invalid.field,
            why: invalid.why,
        }))
}

/// Adds a buffer, and says where it is.
fn add<T: Pod>(made: &Array, numbers: &[T]) -> Buffer {
    let bytes = Uint8Array::from(bytemuck::cast_slice::<T, u8>(numbers));
    made.push(&bytes) as Buffer - 1
}

fn shape(made: &Array, shape: &Shape) -> wire::Shape {
    let edges: Vec<f64> = shape
        .edges
        .iter()
        .flat_map(|edge| {
            let kind = match edge.kind {
                EdgeKind::Line => wire::LINE,
                EdgeKind::Arc => wire::ARC,
                EdgeKind::Other => wire::CURVE,
            };
            let [from, to] = edge.ends;
            let points = [from, to, edge.middle, edge.along];
            std::iter::once(kind)
                .chain(points.into_iter().flat_map(|p| p.to_array()))
                .chain([edge.length])
        })
        .collect();
    let matrix = |to: &Placement| to.as_affine().to_cols_array();
    wire::Shape {
        name: shape.name.clone(),
        parent: shape.parent.clone(),
        color: shape.color,
        positions: add(made, &shape.positions),
        normals: add(made, &shape.normals),
        faces: add(made, &shape.faces),
        creases: add(made, &shape.creases),
        edges: add(made, &edges),
        at: matrix(&shape.at),
        place: matrix(&shape.place),
    }
}

fn draw(request: &Request, made: &Array) -> Result<wire::Drawn, String> {
    let drawn = generate(request, Brepkit::new, &|_| {}).map_err(said)?;
    Ok(wire::Drawn {
        files: drawn
            .files
            .iter()
            .map(|file| wire::File {
                name: file.name.clone(),
                bytes: add(made, &file.bytes),
            })
            .collect(),
        scenes: drawn
            .scenes
            .iter()
            .map(|scene| wire::Scene {
                name: scene.name.clone(),
                shapes: scene.shapes.iter().map(|one| shape(made, one)).collect(),
            })
            .collect(),
        report: wire::Report {
            spots: drawn
                .spots
                .iter()
                .map(|spot| wire::Spot {
                    said: spot.to_string(),
                    at: spot.at.to_array(),
                })
                .collect(),
            skipped: drawn.skipped,
            fits: drawn
                .fits
                .iter()
                .map(|fit| wire::Fit {
                    pieces: fit.pieces.clone(),
                    gap: fit.gap,
                    overlap: fit.overlap,
                    at: fit.at.to_array(),
                })
                .collect(),
            printed: drawn
                .printed
                .iter()
                .map(|printed| wire::Printed {
                    piece: printed.piece.clone(),
                    bed: printed.bed,
                    overhang: printed.overhang,
                })
                .collect(),
            warnings: drawn.warnings,
        },
    })
}

type Pair = (Option<Kept>, Option<Kept>);

/// The pieces of an object as it was and as it is, those of one name
/// together, in their order.
fn pairs(given: &[Uint8Array]) -> Result<Vec<Pair>, String> {
    let [old, new] = given else {
        return Err("two files are needed to compare".into());
    };
    let read = |file: &Uint8Array| match file.length() {
        0 => Ok(Vec::new()),
        _ => kept(&file.to_vec()).map_err(said),
    };
    let mut news: Vec<Option<Kept>> = read(new)?.into_iter().map(Some).collect();
    let mut pairs: Vec<Pair> = Vec::new();
    for old in read(old)? {
        let mut same = news
            .iter_mut()
            .filter(|new| new.as_ref().is_some_and(|new| new.name == old.name));
        let new = same.next().and_then(Option::take);
        pairs.push((Some(old), new));
    }
    pairs.extend(news.into_iter().flatten().map(|new| (None, Some(new))));
    Ok(pairs)
}

fn compare(
    old: Option<&Kept>,
    new: Option<&Kept>,
    whole: bool,
    made: &Array,
) -> Result<wire::Compared, String> {
    // Roughly: a piece and itself changed are more than brepkit cuts from
    // each other exactly.
    let kernel = Draw::new(Brepkit::rough());
    let mut all = Vec::new();
    let mut why = None;
    if whole {
        let colored = [
            ("old", "rgb(217, 0, 0)", old),
            ("new", "rgb(0, 179, 0)", new),
        ];
        for (kind, color, kept) in colored {
            let Some(kept) = kept else { continue };
            let kept = Kept {
                color: color.into(),
                ..kept.clone()
            };
            all.push((kind, kept_shape(&kernel, &kept).map_err(said)?));
        }
    } else {
        (all, why) = parts(&kernel, old, new).map_err(said)?;
    }
    Ok(wire::Compared {
        parts: all
            .iter()
            .map(|(kind, one)| wire::Part {
                kind: (*kind).into(),
                shape: shape(made, one),
            })
            .collect(),
        why,
    })
}
