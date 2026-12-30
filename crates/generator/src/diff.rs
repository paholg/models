//! What a change does to pieces: each as it was drawn before and after,
//! compared by the kernel's booleans, and what differs laid out to look at.

use glam::DVec3;
use rayon::prelude::*;

use crate::step::{self, Label};
use crate::{Draw, Failed, FontStyle, Kept, Placement, Shape, Solid, kept_shape, text};

/// How far apart objects are laid, and how deep a label's row is.
const GAP: f64 = 20.0;
const LABEL: f64 = 12.0;
/// A solid thinner than this on average, in mm, is no change: the film a
/// boolean of two near-equal shapes can leave.
const FILM: f64 = 1e-3;
/// How far added, removed and common may be from adding up to the two
/// shapes, as a part of each, before the booleans are taken to have gone
/// wrong. A kernel may cut near-equal shapes by their meshes, and what's
/// round is then in facets: a tray of round pockets, cut so from itself with
/// two of them swapped, came to 0.02% more.
const SLACK: f64 = 1e-3;
/// How near two measures of one thing are.
const SAME: f64 = 1e-7;

const ADDED: &str = "rgb(0, 179, 0)";
const REMOVED: &str = "rgb(217, 0, 0)";
const COMMON: &str = "rgb(204, 204, 204)";

/// One object's pieces, before and after.
pub struct Compared {
    /// What to call it: `card-box panels`.
    pub label: String,
    pub old: Vec<Kept>,
    pub new: Vec<Kept>,
}

/// A piece that differs.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub label: String,
    pub piece: String,
    /// What there is of it: `added`, `removed`; or, where the booleans
    /// failed, `old` and `new`, each whole.
    pub kinds: Vec<&'static str>,
}

#[derive(Debug, Default)]
pub struct Diffs {
    /// A STEP file of what differs, an object to a spot, labeled: green
    /// for what's added, red for what's removed, gray for what stays.
    /// None if nothing differs.
    pub step: Option<Vec<u8>>,
    pub changed: Vec<Change>,
    /// The pieces the kernel couldn't cut from each other, and why: each
    /// is there old and new, whole, side by side.
    pub whole: Vec<String>,
}

/// One solid of a piece's diff, dumped: what it is, and its color.
type Part = (&'static str, &'static str, Vec<u8>);

fn volume(solid: &Option<Solid>) -> Result<f64, Failed> {
    solid.as_ref().map_or(Ok(0.0), |s| Ok(s.measure()?.volume))
}

/// What's left of one less the other: none, if nothing, or only a film.
fn less(a: &Solid, b: &Solid) -> Result<Option<Solid>, Failed> {
    let left = match a.cut(b) {
        Ok(left) => left,
        Err(failed) if failed.left_nothing() => return Ok(None),
        Err(failed) => return Err(failed),
    };
    // How thick it is on average: its volume over half its surface.
    let area: f64 = left.faces()?.iter().map(|face| face.area).sum();
    let thick = 2.0 * left.measure()?.volume / area.max(1e-12);
    Ok((thick >= FILM).then_some(left))
}

/// Whether two solids are one shape, as near as can be told without
/// cutting one from the other: in size, and in where each edge is.
fn alike(a: &Solid, b: &Solid) -> Result<bool, Failed> {
    let (ma, mb) = (a.measure()?, b.measure()?);
    let near = |a: DVec3, b: DVec3| a.distance(b) < SAME;
    if (ma.volume - mb.volume).abs() > SAME
        || !near(ma.bounds[0], mb.bounds[0])
        || !near(ma.bounds[1], mb.bounds[1])
    {
        return Ok(false);
    }
    let middles = |solid: &Solid| -> Result<Vec<DVec3>, Failed> {
        let mut middles: Vec<DVec3> = solid.edges()?.iter().map(|edge| edge.middle).collect();
        let key = |p: &DVec3| (p.x, p.y, p.z);
        middles.sort_by(|a, b| key(a).partial_cmp(&key(b)).expect("no edge is nowhere"));
        Ok(middles)
    };
    let (ea, eb) = (middles(a)?, middles(b)?);
    Ok(ea.len() == eb.len() && ea.iter().zip(&eb).all(|(&a, &b)| near(a, b)))
}

/// The parts of one piece's diff: none if it's as it was. And why its
/// booleans failed, if they did, when the parts are old and new, whole.
fn compare(
    draw: &Draw,
    old: Option<&Kept>,
    new: Option<&Kept>,
) -> Result<(Vec<Part>, Option<String>), Failed> {
    let (old, new) = match (old, new) {
        (Some(old), Some(new)) => (old, new),
        (None, Some(new)) => return Ok((vec![("added", ADDED, new.dump.clone())], None)),
        (Some(old), None) => return Ok((vec![("removed", REMOVED, old.dump.clone())], None)),
        (None, None) => return Ok((Vec::new(), None)),
    };
    if old.dump == new.dump {
        return Ok((Vec::new(), None));
    }
    let (a, b) = (draw.load(&old.dump)?, draw.load(&new.dump)?);
    if alike(&a, &b)? {
        return Ok((Vec::new(), None));
    }
    let cut = || -> Result<Vec<Part>, Failed> {
        let (added, removed) = (less(&b, &a)?, less(&a, &b)?);
        if added.is_none() && removed.is_none() {
            return Ok(Vec::new());
        }
        // What stays is the new less what's added: a cut of a few faces,
        // where what the two have in common is of all their faces in each
        // other, which a kernel may only do by their meshes, in facets.
        let stays = match &added {
            Some(added) => b.cut(added),
            None => Ok(b.clone()),
        };
        let common = match stays.or_else(|_| b.common(&a)) {
            Ok(common) => Some(common),
            Err(failed) if failed.left_nothing() => None,
            Err(failed) => return Err(failed),
        };
        let stays = volume(&common)?;
        let sums = [stays + volume(&added)?, stays + volume(&removed)?];
        let whole = [b.measure()?.volume, a.measure()?.volume];
        if (0..2).any(|i| (sums[i] - whole[i]).abs() > SLACK * whole[i]) {
            return Err(Failed {
                doing: "diff",
                why: format!(
                    "common and added come to {:.3} mm³ of {:.3}, common and removed to \
                     {:.3} of {:.3}",
                    sums[0], whole[0], sums[1], whole[1]
                ),
            });
        }
        let parts = [
            ("added", ADDED, added),
            ("removed", REMOVED, removed),
            ("common", COMMON, common),
        ];
        let dumped = parts
            .into_iter()
            .filter_map(|(kind, color, solid)| Some(solid?.dump().map(|dump| (kind, color, dump))));
        dumped.collect()
    };
    match cut() {
        Ok(parts) => Ok((parts, None)),
        Err(failed) => {
            let whole = vec![
                ("old", REMOVED, old.dump.clone()),
                ("new", ADDED, new.dump.clone()),
            ];
            Ok((whole, Some(format!("booleans failed: {failed}"))))
        }
    }
}

/// One part of what a change does to a piece: its kind, and its shape.
pub type Differs = (&'static str, Shape);

/// What a change does to one piece, to draw on a screen: each part's kind
/// and its shape, where it sits. The kinds are `added`, `removed` and
/// `common`, or, where the booleans failed, `old` and `new`, each whole; then
/// the second value says why they failed. No parts are left of a piece that
/// is as it was.
pub fn parts(
    draw: &Draw,
    old: Option<&Kept>,
    new: Option<&Kept>,
) -> Result<(Vec<Differs>, Option<String>), Failed> {
    let (parts, why) = compare(draw, old, new)?;
    let Some(kept) = new.or(old) else {
        return Ok((Vec::new(), why));
    };
    let shapes = parts.into_iter().map(|(kind, color, dump)| {
        let part = Kept {
            name: kept.name.clone(),
            color: color.to_string(),
            parent: kept.parent.clone(),
            dump,
        };
        Ok((kind, kept_shape(draw, &part)?))
    });
    Ok((shapes.collect::<Result<_, _>>()?, why))
}

/// Each object's pieces by name, old with new: those of one name, in
/// their order.
fn paired(compared: &Compared) -> Vec<(Option<&Kept>, Option<&Kept>)> {
    let mut news: Vec<Option<&Kept>> = compared.new.iter().map(Some).collect();
    let mut pairs = Vec::new();
    for old in &compared.old {
        let new = news
            .iter_mut()
            .find(|new| new.is_some_and(|new| new.name == old.name));
        pairs.push((Some(old), new.and_then(Option::take)));
    }
    pairs.extend(news.into_iter().flatten().map(|new| (None, Some(new))));
    pairs
}

/// What differs between each object's pieces, before and after: compared
/// a piece to a thread, each in a kernel of its own from `fresh`.
pub fn diff(objects: &[Compared], fresh: &(dyn Fn() -> Draw + Sync)) -> Result<Diffs, Failed> {
    let pairs: Vec<(&Compared, Option<&Kept>, Option<&Kept>)> = objects
        .iter()
        .flat_map(|compared| {
            paired(compared)
                .into_iter()
                .map(move |(o, n)| (compared, o, n))
        })
        .collect();
    let compared: Vec<_> = pairs
        .par_iter()
        .map(|&(_, old, new)| compare(&fresh(), old, new))
        .collect::<Result<_, _>>()?;

    let mut diffs = Diffs::default();
    let draw = fresh();
    // Each object that differs: its label, and its parts where they sit.
    let mut found: Vec<(&str, Vec<(Label, Solid)>)> = Vec::new();
    for (&(object, old, new), (parts, why)) in pairs.iter().zip(compared) {
        let piece = &old.or(new).expect("a pair is of one at least").name;
        if let Some(why) = why {
            diffs
                .whole
                .push(format!("{} / {piece}: {why}", object.label));
        }
        // What stays is only there to see the change by.
        let kinds: Vec<&str> = parts
            .iter()
            .map(|part| part.0)
            .filter(|&k| k != "common")
            .collect();
        if kinds.is_empty() {
            continue;
        }
        diffs.changed.push(Change {
            label: object.label.clone(),
            piece: piece.clone(),
            kinds,
        });
        if found.last().is_none_or(|(label, _)| *label != object.label) {
            found.push((&object.label, Vec::new()));
        }
        let shapes = &mut found.last_mut().expect("just there").1;
        for (kind, color, dump) in parts {
            let mut solid = draw.load(&dump)?;
            if kind == "new"
                && let Some((_, before)) = shapes.last()
            {
                // Beside the old, not in it: the one would hide the other.
                let right = before.bounds()?[1].x - solid.bounds()?[0].x;
                solid = solid.placed(&Placement::moved((right + GAP / 2.0) * DVec3::X))?;
            }
            let label = Label {
                name: format!("{piece} {kind}"),
                color: color.into(),
                parent: object.label.clone(),
            };
            shapes.push((label, solid));
        }
    }
    if found.is_empty() {
        return Ok(diffs);
    }

    // In rows, back to front, about as deep in all as they are wide.
    let mut sized = Vec::new();
    for (label, shapes) in found {
        let mut bounds = shapes[0].1.bounds()?;
        for (_, solid) in &shapes[1..] {
            let [lo, hi] = solid.bounds()?;
            bounds = [bounds[0].min(lo), bounds[1].max(hi)];
        }
        let size = bounds[1] - bounds[0];
        // No narrower than its label.
        let width = size.x.max(0.7 * 5.0 * label.len() as f64) + GAP;
        sized.push((label, shapes, bounds[0], width, size.y + GAP + LABEL));
    }
    let area: f64 = sized.iter().map(|&(.., width, depth)| width * depth).sum();
    let widest = sized
        .iter()
        .map(|&(.., width, _)| width)
        .fold(1.2 * area.sqrt(), f64::max);
    let (mut x, mut y, mut deep) = (0.0, 0.0, 0.0_f64);
    let mut labels = Vec::new();
    let mut solids = Vec::new();
    for (label, shapes, low, width, depth) in sized {
        if x > 0.0 && x + width > widest {
            (x, y, deep) = (0.0, y - deep, 0.0);
        }
        deep = deep.max(depth);
        let to = Placement::moved(DVec3::new(x, y - depth, 0.0) - low);
        for (label, solid) in shapes {
            solids.push(solid.placed(&to)?);
            labels.push(label);
        }
        // Its name, in front of it: left out, without the font.
        if let Ok(name) = text(label, 5.0, "TeX Gyre Heros", FontStyle::Regular) {
            let middle = DVec3::new(
                x + 0.35 * 5.0 * label.len() as f64,
                y - depth - LABEL / 2.0,
                0.0,
            );
            let tag = draw
                .up(&name, 0.0, 0.4)?
                .placed(&Placement::moved(middle))?;
            solids.push(tag);
            labels.push(Label {
                name: label.to_string(),
                color: "black".into(),
                parent: label.to_string(),
            });
        }
        x += width;
    }
    diffs.step = Some(step::labeled(&draw.step(&solids)?, &labels, "diff")?);
    Ok(diffs)
}
