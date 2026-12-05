//! Drawn objects as slicer projects: one of each object, in the middle of
//! the bed, and one of the design's plates.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{DAffine3, DMat3, DVec3};

use crate::layout::{self, Spot};
use crate::orca::{self, Level, Setting};
use crate::{Design, Draw, Error, Failed, File, Mesh, Object, Piece, Printer};

/// How far a mesh may be from the solid it's of.
const MESH_WITHIN: f64 = 0.02;

/// An object of ours as it's printed: its pieces meshed where they print.
pub(crate) struct Laid {
    name: String,
    count: u32,
    /// The slicer's objects of it.
    groups: Vec<Group>,
    /// The corners of the box round it.
    bounds: [DVec3; 2],
    /// The design's settings, under its own.
    settings: Vec<Setting>,
    pauses: Vec<f64>,
}

/// What the slicer lists as one object: the pieces that name it, or those
/// that name none.
struct Group {
    /// None for the object of everything left, which is named for ours.
    name: String,
    /// What its pieces set that the slicer keeps for a whole object.
    settings: Vec<Setting>,
    parts: Vec<Part>,
}

struct Part {
    name: String,
    mesh: Arc<Mesh>,
    color: String,
    settings: Vec<Setting>,
}

fn failed(name: &str, doing: &'static str, why: String) -> Error {
    Error::Failed {
        name: name.to_string(),
        failed: Failed { doing, why },
    }
}

/// `over`'s settings, and those of `under` it doesn't set.
fn merged(under: Vec<Setting>, over: Vec<Setting>) -> Vec<Setting> {
    let mut all: Vec<Setting> = under
        .into_iter()
        .filter(|u| !over.iter().any(|o| o.name == u.name))
        .collect();
    all.extend(over);
    all
}

fn pauses<'a>(of: impl IntoIterator<Item = &'a Vec<f64>>) -> Vec<f64> {
    let mut all: Vec<f64> = of.into_iter().flatten().copied().collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    all
}

impl Laid {
    /// Meshes an object's pieces, as printed.
    pub(crate) fn new(
        draw: &Draw,
        design: &Design,
        object: &Object,
        pieces: &[Piece],
    ) -> Result<Self, Failed> {
        let mut groups: Vec<Group> = Vec::new();
        let (mut low, mut high) = (DVec3::MAX, DVec3::MIN);
        for piece in pieces {
            let mesh = draw.mesh(&piece.solid.placed(&piece.place)?, MESH_WITHIN)?;
            for &point in &mesh.points {
                (low, high) = (low.min(point), high.max(point));
            }
            let (mut own, mut whole) = (Vec::new(), Vec::new());
            for setting in piece.settings.listed() {
                match setting.level {
                    Level::Part => own.push(setting),
                    Level::Object => whole.push(setting),
                    Level::Project => {
                        let why = format!(
                            "{} sets {}, which a slicer keeps one of for everything it prints",
                            piece.name, setting.name
                        );
                        return Err(Failed { doing: "orca", why });
                    }
                }
            }
            let part = Part {
                name: piece.name.clone(),
                mesh: Arc::new(mesh),
                color: piece.color.clone(),
                settings: own,
            };
            match groups.iter_mut().find(|g| g.name == piece.orca_object) {
                Some(group) => {
                    group.settings = merged(std::mem::take(&mut group.settings), whole);
                    group.parts.push(part);
                }
                None => groups.push(Group {
                    name: piece.orca_object.clone(),
                    settings: whole,
                    parts: vec![part],
                }),
            }
        }
        if groups.is_empty() {
            let why = "it has no pieces".to_string();
            return Err(Failed { doing: "orca", why });
        }
        let piece_pauses = pieces.iter().map(|p| &p.settings.pauses);
        Ok(Self {
            name: object.name.clone(),
            count: object.count,
            groups,
            bounds: [low, high],
            settings: merged(design.settings.listed(), object.settings.listed()),
            pauses: pauses(
                [&design.settings.pauses, &object.settings.pauses]
                    .into_iter()
                    .chain(piece_pauses),
            ),
        })
    }

    /// Its colors, in the order it first uses them.
    fn colors(&self) -> Vec<String> {
        let mut colors: Vec<String> = Vec::new();
        for part in self.groups.iter().flat_map(|g| &g.parts) {
            if !colors.contains(&part.color) {
                colors.push(part.color.clone());
            }
        }
        colors
    }

    /// Its size on the bed.
    fn size(&self) -> [f64; 2] {
        let size = self.bounds[1] - self.bounds[0];
        [size.x, size.y]
    }

    /// The slicer's objects of it, moved by `at`, the one of everything left
    /// called `name`, each with the settings in `own` beside its own.
    fn objects(
        &self,
        name: &str,
        at: DAffine3,
        heads: &BTreeMap<String, u32>,
        own: &[Setting],
    ) -> Vec<orca::Object> {
        let part = |part: &Part| orca::Part {
            name: part.name.clone(),
            mesh: part.mesh.clone(),
            filament: heads.get(&part.color).copied().unwrap_or(1),
            settings: part.settings.clone(),
        };
        let object = |group: &Group| orca::Object {
            name: if group.name.is_empty() {
                name.to_string()
            } else {
                group.name.clone()
            },
            parts: group.parts.iter().map(part).collect(),
            at,
            settings: merged(own.to_vec(), group.settings.clone()),
        };
        self.groups.iter().map(object).collect()
    }

    /// Where it goes for its box's front left corner to be at (x, y) on the
    /// bed, and its bottom on it: after a quarter turn counter-clockwise
    /// from above, if `turned`.
    fn at(&self, x: f64, y: f64, turned: bool) -> DAffine3 {
        let [low, high] = self.bounds;
        if turned {
            let turn = DMat3::from_cols(DVec3::Y, -DVec3::X, DVec3::Z);
            DAffine3::from_mat3_translation(turn, DVec3::new(x + high.y, y - low.x, -low.z))
        } else {
            DAffine3::from_translation(DVec3::new(x - low.x, y - low.y, -low.z))
        }
    }
}

/// A plate's name: the project, what's on it, and the filament for each tool
/// head. The slicer names what it slices after it.
fn plate_name(project: &str, on_it: &[&Laid], heads: &BTreeMap<String, u32>) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for laid in on_it {
        match counts.iter_mut().find(|(name, _)| *name == laid.name) {
            Some((_, n)) => *n += 1,
            None => counts.push((&laid.name, 1)),
        }
    }
    let parts: Vec<String> = counts
        .iter()
        .map(|&(name, n)| match n {
            1 => name.to_string(),
            n => format!("{name} x{n}"),
        })
        .collect();
    let mut tools: Vec<(u32, String)> = on_it
        .iter()
        .flat_map(|laid| laid.colors())
        .map(|color| (heads.get(&color).copied().unwrap_or(1), color))
        .collect();
    tools.sort();
    tools.dedup();
    let tools: Vec<String> = tools
        .iter()
        .map(|(head, color)| {
            let color = if color.is_empty() { "plain" } else { color };
            format!("T{head} {color}")
        })
        .collect();
    format!("{project}: {}: {}", parts.join(", "), tools.join(", "))
}

/// The slicer projects of what's laid: `NAME.3mf` of each, and `plates.3mf`
/// of the design's plates, if `plates`. And what to warn of.
pub(crate) fn projects(
    project: &str,
    laid: &[Laid],
    design: &Design,
    printer: &Printer,
    plates: bool,
) -> Result<(Vec<File>, Vec<String>), Error> {
    let bed = [printer.bed.x, printer.bed.y];
    let find = |name: &String| laid.iter().position(|l| &l.name == name);
    // The plates: each group's objects, as many of each as it prints, on as
    // few as they fit.
    let mut packed: Vec<Vec<(&Laid, Spot)>> = Vec::new();
    for group in design.plates.iter().filter(|_| plates) {
        let of: Vec<&Laid> = group
            .iter()
            .filter_map(find)
            .flat_map(|i| std::iter::repeat_n(&laid[i], laid[i].count as usize))
            .collect();
        let sizes: Vec<[f64; 2]> = of.iter().map(|l| l.size()).collect();
        let spots = layout::pack(&sizes, bed, design.plate_gap).map_err(|part| {
            let [x, y] = sizes[part];
            let why = format!("it's too big for the bed: {x:.1} by {y:.1} mm");
            failed(&of[part].name, "plates", why)
        })?;
        for plate in spots {
            packed.push(plate.into_iter().map(|s| (of[s.part], s)).collect());
        }
    }

    // A color is on one tool head in every project, the plates' too.
    let mut together: Vec<Vec<String>> = laid.iter().map(Laid::colors).collect();
    for plate in &packed {
        let mut colors: Vec<String> = plate.iter().flat_map(|(l, _)| l.colors()).collect();
        colors.sort();
        colors.dedup();
        together.push(colors);
    }
    let (heads, crowded) = layout::heads(&together, printer.toolheads);
    let mut warnings: Vec<String> = crowded
        .iter()
        .map(|color| {
            format!(
                "no tool head is free for {color}, of {} colors for {}: it goes on the first",
                heads.len(),
                printer.toolheads
            )
        })
        .collect();

    let mut files = Vec::new();
    let mut write = |name: &str, orca: orca::Project| {
        let bytes = orca::write(&orca).map_err(|why| failed(name, "orca", why))?;
        files.push(File {
            name: format!("{name}.3mf"),
            bytes,
        });
        Ok::<(), Error>(())
    };
    for one in laid {
        // In the middle of the bed.
        let [w, h] = one.size();
        let at = one.at((bed[0] - w) / 2.0, (bed[1] - h) / 2.0, false);
        let orca = orca::Project {
            bed,
            variants: printer.variants,
            settings: one.settings.clone(),
            plates: vec![orca::Plate {
                name: plate_name(project, &[one], &heads),
                objects: one.objects(&one.name, at, &heads, &[]),
                pauses: one.pauses.clone(),
            }],
        };
        write(&one.name, orca)?;
    }
    if packed.is_empty() {
        return Ok((files, warnings));
    }

    // One project has one set of settings: those its objects agree on. The
    // rest go on each one's own objects, where the slicer lets an object
    // have one.
    let mut on_plates: Vec<&Laid> = Vec::new();
    for (one, _) in packed.iter().flatten() {
        if !on_plates.iter().any(|l| std::ptr::eq(*l, *one)) {
            on_plates.push(one);
        }
    }
    let shared: Vec<Setting> = on_plates[0]
        .settings
        .iter()
        .filter(|s| on_plates.iter().all(|l| l.settings.contains(s)))
        .cloned()
        .collect();
    fn beyond<'a>(one: &'a Laid, shared: &'a [Setting]) -> impl Iterator<Item = &'a Setting> {
        one.settings.iter().filter(move |s| !shared.contains(s))
    }
    let rest = |one| beyond(one, &shared);
    let mut dropped: Vec<&str> = on_plates
        .iter()
        .flat_map(|l| rest(l))
        .filter(|s| s.level == Level::Project)
        .map(|s| s.name)
        .collect();
    dropped.sort();
    dropped.dedup();
    if !dropped.is_empty() {
        warnings.push(format!(
            "plates.3mf leaves out {}, which its objects don't share, and an object can't have \
             of its own",
            dropped.join(", ")
        ));
    }
    let mut copies: BTreeMap<&str, usize> = BTreeMap::new();
    let mut orca = orca::Project {
        bed,
        variants: printer.variants,
        settings: shared.clone(),
        plates: Vec::new(),
    };
    for plate in &packed {
        let mut objects = Vec::new();
        for (one, spot) in plate {
            let copy = copies.entry(&one.name).or_default();
            *copy += 1;
            let name = match *copy {
                1 => one.name.clone(),
                n => format!("{} {n}", one.name),
            };
            let own: Vec<Setting> = rest(one)
                .filter(|s| s.level < Level::Project)
                .cloned()
                .collect();
            let at = one.at(spot.x, spot.y, spot.turned);
            objects.extend(one.objects(&name, at, &heads, &own));
        }
        let on_it: Vec<&Laid> = plate.iter().map(|(one, _)| *one).collect();
        orca.plates.push(orca::Plate {
            name: plate_name(project, &on_it, &heads),
            objects,
            pauses: pauses(on_it.iter().map(|l| &l.pauses)),
        });
    }
    write("plates", orca)?;
    Ok((files, warnings))
}
