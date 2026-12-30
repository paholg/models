//! A design with one set of parameters, drawn by one build of the module:
//! what was drawn of it so far, and what can be made of that.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use futures::FutureExt;
use futures::future::{LocalBoxFuture, Shared, join_all, try_join_all};
use glam::{DAffine3, DVec3, Vec3};
use js_sys::Uint8Array;
use viewer::Edge;
use wire::{Call, Compared, Differing, Drawn, Invalid, Job, Plan, Report, Want};

use crate::js;
use crate::module::{Module, Trouble};

/// How opaque the parts of a comparison are, by their kinds.
const OPACITY: [(&str, f32); 3] = [("common", 0.18), ("old", 0.35), ("new", 0.6)];
/// How far apart the objects of a comparison are, in mm.
const GAP: f64 = 20.0;
/// How long two versions of a piece may take to cut from each other, in s.
const PATIENCE: u32 = 15;

/// What a call to draw gave.
struct Made {
    drawn: Drawn,
    buffers: Vec<Uint8Array>,
}

impl Made {
    fn file(&self, name: &str) -> Result<Uint8Array, Trouble> {
        let file = self.drawn.files.iter().find(|file| file.name == name);
        file.and_then(|file| self.buffers.get(file.bytes))
            .cloned()
            .ok_or_else(|| Trouble::Failed(format!("this design makes no {name}")))
    }

    fn shapes(&self, name: &str) -> &[wire::Shape] {
        let scene = self.drawn.scenes.iter().find(|scene| scene.name == name);
        scene.map_or(&[], |scene| &scene.shapes)
    }
}

/// An object, drawn.
struct Drawing {
    made: Made,
    /// The drawing as the module takes it back.
    drawn: Uint8Array,
    /// Its pieces, to compare.
    pieces: Uint8Array,
}

type Drawings = HashMap<String, Shared<LocalBoxFuture<'static, Result<Rc<Drawing>, Trouble>>>>;

/// The pieces of some objects, by the objects' names.
pub type Pieces = Vec<(String, Uint8Array)>;

pub struct Session {
    pub module: Rc<Module>,
    job: Job,
    pub plan: Plan,
    drawings: RefCell<Drawings>,
}

/// A file to export, as its name says: `all.3mf`, or `lid.stl`.
pub struct Export {
    pub bytes: Uint8Array,
    pub warnings: Vec<String>,
}

/// What a change does to one piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub object: String,
    pub piece: String,
    pub kinds: Vec<String>,
    /// Why it is whole rather than cut, if it is.
    pub why: Option<String>,
}

fn shape(shape: &wire::Shape, buffers: &[Uint8Array], at: DAffine3) -> viewer::Shape {
    fn read<T: bytemuck::Pod>(buffers: &[Uint8Array], at: usize) -> Vec<T> {
        buffers.get(at).map(js::numbers).unwrap_or_default()
    }
    let edges = read::<[f64; wire::EDGE]>(buffers, shape.edges);
    let edges = edges.iter().map(|numbers| {
        let point = |i| DVec3::from_slice(&numbers[i..]);
        let ends = [point(1), point(4)];
        let (middle, along, length) = (point(7), point(10), numbers[13]);
        match numbers[0] {
            wire::LINE => Edge::line(ends),
            wire::ARC => Edge::arc(ends, middle, along, length),
            _ => Edge::curve(ends, middle, along, length),
        }
    });
    viewer::Shape {
        name: shape.name.clone(),
        parent: shape.parent.clone(),
        color: shape.color,
        opacity: 1.0,
        positions: read(buffers, shape.positions),
        normals: read(buffers, shape.normals),
        faces: read(buffers, shape.faces),
        creases: read(buffers, shape.creases),
        edges: edges.collect(),
        at,
    }
}

impl Session {
    /// Asks the module what it makes of these parameters.
    pub fn plan(module: Rc<Module>, job: Job) -> Result<Result<Self, Invalid>, Trouble> {
        let plan: Result<Plan, Invalid> = module.ask(&Call::Plan(job.clone()))?;
        Ok(plan.map(|plan| Self {
            module,
            job,
            plan,
            drawings: RefCell::default(),
        }))
    }

    async fn draw(
        &self,
        only: Vec<String>,
        want: Vec<Want>,
        uses: &[String],
    ) -> Result<Made, Trouble> {
        let drawings = try_join_all(uses.iter().map(|name| self.drawing(name))).await?;
        let buffers: Vec<_> = drawings.iter().map(|one| one.drawn.clone()).collect();
        let call = Call::Draw {
            job: self.job.clone(),
            only,
            want,
            drawn: uses.to_vec(),
        };
        let reply = self.module.run(&call, &buffers, None).await?;
        Ok(Made {
            drawn: reply.read()?,
            buffers: reply.buffers,
        })
    }

    /// An object, drawn once.
    async fn drawing(&self, name: &str) -> Result<Rc<Drawing>, Trouble> {
        let start = || {
            let call = Call::Draw {
                job: self.job.clone(),
                only: vec![name.into()],
                want: vec![Want::Scene, Want::Drawn, Want::Pieces],
                drawn: Vec::new(),
            };
            let reply = self.module.run(&call, &[], None);
            let name = name.to_string();
            let making = async move {
                let reply = reply.await?;
                let made = Made {
                    drawn: reply.read()?,
                    buffers: reply.buffers,
                };
                Ok(Rc::new(Drawing {
                    drawn: made.file(&format!("{name}.drawn"))?,
                    pieces: made.file(&format!("{name}.pieces"))?,
                    made,
                }))
            };
            making.boxed_local().shared()
        };
        let making = self
            .drawings
            .borrow_mut()
            .entry(name.into())
            .or_insert_with(start)
            .clone();
        let made = making.clone().await;
        if made.is_err() {
            // It is tried again when it's next wanted.
            let mut drawings = self.drawings.borrow_mut();
            if drawings.get(name).is_some_and(|kept| kept.ptr_eq(&making)) {
                drawings.remove(name);
            }
        }
        made
    }

    /// The objects that an object or a view is made of.
    pub fn uses(&self, name: &str) -> Vec<String> {
        let view = self.plan.views.iter().find(|view| view.name == name);
        view.map_or_else(|| vec![name.into()], |view| view.uses.clone())
    }

    pub fn is_view(&self, name: &str) -> bool {
        self.plan.views.iter().any(|view| view.name == name)
    }

    fn everything(&self) -> Vec<String> {
        self.plan.objects.iter().map(|o| o.name.clone()).collect()
    }

    /// The pieces of an object or a view: as they are printed if `printed` is
    /// set, and put together otherwise.
    pub async fn shapes(&self, name: &str, printed: bool) -> Result<Vec<viewer::Shape>, Trouble> {
        if self.is_view(name) {
            let made = self
                .draw(vec![name.into()], vec![Want::Scene], &self.uses(name))
                .await?;
            let shapes = made.shapes(name).iter();
            return Ok(shapes
                .map(|one| shape(one, &made.buffers, DAffine3::from_cols_array(&one.at)))
                .collect());
        }
        let drawing = self.drawing(name).await?;
        let shapes = drawing.made.shapes(name).iter();
        Ok(shapes
            .map(|one| {
                let at = if printed { &one.place } else { &one.at };
                shape(one, &drawing.made.buffers, DAffine3::from_cols_array(at))
            })
            .collect())
    }

    /// Makes one of the design's files.
    pub async fn export(&self, file: &str) -> Result<Export, Trouble> {
        let (name, kind) = file.rsplit_once('.').unwrap_or((file, ""));
        let plates = file == "all.3mf";
        let want = match kind {
            "stl" => {
                let bytes = self.stl(name).await?;
                let warnings = Vec::new();
                return Ok(Export { bytes, warnings });
            }
            "step" => Want::Step,
            _ => Want::Orca,
        };
        let uses = if plates {
            self.everything()
        } else {
            self.uses(name)
        };
        let only = if plates {
            Vec::new()
        } else {
            vec![name.into()]
        };
        let made = self.draw(only, vec![want], &uses).await?;
        Ok(Export {
            bytes: made.file(file)?,
            warnings: made.drawn.report.warnings,
        })
    }

    /// An object's pieces as they print, as one binary STL: for a slicer
    /// other than Orca. It has no colors, and none of the settings.
    async fn stl(&self, name: &str) -> Result<Uint8Array, Trouble> {
        let shapes = self.shapes(name, true).await?;
        let count: usize = shapes.iter().map(|shape| shape.faces.len()).sum();
        let mut file = vec![0; 80];
        file.extend((count as u32).to_le_bytes());
        for shape in &shapes {
            for triangle in shape.positions.as_chunks::<9>().0 {
                // The normal stays zero, which has a reader take it from the
                // corners.
                file.extend([0; 12]);
                for corner in triangle.as_chunks::<3>().0 {
                    let at = shape
                        .at
                        .transform_point3(Vec3::from_array(*corner).as_dvec3());
                    file.extend(at.as_vec3().to_array().iter().flat_map(|v| v.to_le_bytes()));
                }
                file.extend([0; 2]);
            }
        }
        Ok(Uint8Array::from(file.as_slice()))
    }

    /// Looks for trouble in an object, or in how a view's pieces fit.
    pub async fn check(&self, name: &str) -> Result<Report, Trouble> {
        let want = match self.is_view(name) {
            true => vec![Want::Fits],
            false => vec![Want::Audit, Want::Printing],
        };
        let made = self.draw(vec![name.into()], want, &self.uses(name)).await?;
        Ok(made.drawn.report)
    }

    /// Every object's pieces, to compare with.
    pub async fn pieces(&self) -> Result<Pieces, Trouble> {
        let names = self.everything();
        let drawings = try_join_all(names.iter().map(|name| self.drawing(name))).await?;
        let pieces = drawings.iter().map(|drawing| drawing.pieces.clone());
        Ok(names.iter().cloned().zip(pieces).collect())
    }

    /// The same as another build draws it, with the parameters as they are
    /// now. `label` is what the build is called.
    pub async fn drawn_by(&self, other: Rc<Module>, label: &str) -> Result<Pieces, Trouble> {
        /// Has the build's threads stop, also when this isn't waited for to
        /// its end.
        struct Resting(Rc<Module>);
        impl Drop for Resting {
            fn drop(&mut self) {
                self.0.rest();
            }
        }
        let projects: Vec<wire::Project> = other.ask(&Call::Projects)?;
        if !projects.iter().any(|one| one.name == self.job.project) {
            return Ok(Vec::new());
        }
        let other = Resting(other);
        let there = match Self::plan(other.0.clone(), self.job.clone())? {
            Ok(there) => there,
            Err(Invalid { field, why }) => {
                let why = format!("{label} turns these parameters down: {field} {why}");
                return Err(Trouble::Failed(why));
            }
        };
        there.pieces().await
    }

    /// What a change does to one piece: exactly, or where that fails or takes
    /// too long, the piece as it was and as it is, whole.
    async fn compare_piece(
        &self,
        both: &[Uint8Array],
        number: usize,
    ) -> Result<(Compared, Vec<Uint8Array>), Trouble> {
        let run = |whole, limit| {
            self.module
                .run(&Call::Compare { number, whole }, both, limit)
        };
        let why = match run(false, Some(PATIENCE)).await {
            Ok(reply) => return Ok((reply.read()?, reply.buffers)),
            Err(Trouble::Cancelled) => return Err(Trouble::Cancelled),
            Err(Trouble::Failed(why)) => format!("it failed: {why}"),
            Err(late) => late.to_string(),
        };
        let reply = run(true, None).await?;
        let mut compared: Compared = reply.read()?;
        compared.why = Some(why);
        Ok((compared, reply.buffers))
    }

    /// What differs between these pieces and the design's: each object that
    /// does, beside the last.
    pub async fn compare(
        &self,
        before: Pieces,
    ) -> Result<(Vec<viewer::Shape>, Vec<Change>), Trouble> {
        let now = self.pieces().await?;
        let find = |all: &Pieces, name: &str| {
            let found = all.iter().find(|(one, _)| one == name);
            found.map_or_else(
                || Uint8Array::new_with_length(0),
                |(_, bytes)| bytes.clone(),
            )
        };
        let gone = before
            .iter()
            .filter(|(name, _)| now.iter().all(|(one, _)| one != name));
        let names: Vec<&String> = now.iter().chain(gone).map(|(name, _)| name).collect();
        let compared = names.iter().map(|&name| {
            let both = [find(&before, name), find(&now, name)];
            async move {
                let differing = self.module.run(&Call::Differing, &both, None).await?;
                let differing: Vec<Differing> = differing.read()?;
                let all = differing
                    .iter()
                    .map(|one| self.compare_piece(&both, one.number));
                let all = join_all(all).await;
                let all = differing
                    .iter()
                    .zip(all)
                    .map(|(one, made)| Ok((one.piece.clone(), made?)));
                all.collect::<Result<Vec<_>, Trouble>>()
            }
        });
        let compared = try_join_all(compared).await?;

        let (mut shapes, mut changes) = (Vec::new(), Vec::new());
        let mut x = 0.0;
        for (object, pieces) in names.into_iter().zip(compared) {
            let mut own = Vec::new();
            for (piece, (made, buffers)) in pieces {
                for part in &made.parts {
                    let opacity = OPACITY.iter().find(|(kind, _)| *kind == part.kind);
                    own.push(viewer::Shape {
                        name: format!("{piece} {}", part.kind),
                        parent: object.clone(),
                        opacity: opacity.map_or(1.0, |(_, opacity)| *opacity),
                        ..shape(&part.shape, &buffers, DAffine3::IDENTITY)
                    });
                }
                let kinds: Vec<String> = made
                    .parts
                    .into_iter()
                    .map(|part| part.kind)
                    .filter(|kind| kind != "common")
                    .collect();
                if !kinds.is_empty() {
                    changes.push(Change {
                        object: object.clone(),
                        piece,
                        kinds,
                        why: made.why,
                    });
                }
            }
            if !changes
                .last()
                .is_some_and(|change| change.object == *object)
            {
                continue;
            }
            let along = own
                .iter()
                .flat_map(|shape| shape.positions.iter().step_by(3));
            let (low, high) = along.fold((f32::MAX, f32::MIN), |(low, high), &x| {
                (low.min(x), high.max(x))
            });
            for shape in &mut own {
                shape.at = DAffine3::from_translation(DVec3::X * (x - f64::from(low)));
            }
            x += f64::from(high - low) + GAP;
            shapes.extend(own);
        }
        Ok((shapes, changes))
    }
}
