//! An object's pieces, kept as they sit: to read again in another run, or
//! another build, and compare.

use serde::{Deserialize, Serialize};

use crate::{Draw, Failed, OrcaSettings, Piece, Placement};

/// What begins a file of them.
const KEPT: &[u8; 8] = b"pieces 1";

/// A piece as it was kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub name: String,
    pub color: String,
    pub parent: String,
    /// Its solid, where it sits, as its kernel dumps one.
    pub dump: Vec<u8>,
}

fn failed(why: &str) -> Failed {
    Failed {
        doing: "pieces",
        why: why.into(),
    }
}

/// All of a piece but its solid.
#[derive(Serialize, Deserialize)]
struct Rest {
    name: String,
    color: String,
    parent: String,
    orca_object: String,
    at: Placement,
    place: Placement,
    settings: OrcaSettings,
    several: bool,
}

/// Pieces whole, for [`read`] to read into another kernel of this build: for
/// each, the length of its description and of its solid, and then both.
pub(crate) fn write(pieces: &[Piece]) -> Result<Vec<u8>, Failed> {
    let mut bytes = Vec::new();
    for piece in pieces {
        let rest = Rest {
            name: piece.name.clone(),
            color: piece.color.clone(),
            parent: piece.parent.clone(),
            orca_object: piece.orca_object.clone(),
            at: piece.at,
            place: piece.place,
            settings: piece.settings.clone(),
            several: piece.several,
        };
        let rest = serde_json::to_vec(&rest).map_err(|e| failed(&e.to_string()))?;
        for field in [rest, piece.solid.dump()?] {
            bytes.extend((field.len() as u64).to_le_bytes());
            bytes.extend(field);
        }
    }
    Ok(bytes)
}

/// The pieces that [`write`] wrote.
pub(crate) fn read(draw: &Draw, mut bytes: &[u8]) -> Result<Vec<Piece>, Failed> {
    let mut field = || {
        let (length, after) = bytes.split_first_chunk::<8>()?;
        let (field, after) = after.split_at_checked(u64::from_le_bytes(*length) as usize)?;
        bytes = after;
        Some(field)
    };
    let mut pieces = Vec::new();
    while let Some(rest) = field() {
        let rest: Rest = serde_json::from_slice(rest).map_err(|e| failed(&e.to_string()))?;
        let dump = field().ok_or_else(|| failed("a drawn object is cut short"))?;
        pieces.push(Piece {
            solid: draw.load(dump)?,
            name: rest.name,
            color: rest.color,
            parent: rest.parent,
            orca_object: rest.orca_object,
            at: rest.at,
            place: rest.place,
            settings: rest.settings,
            several: rest.several,
        });
    }
    Ok(pieces)
}

/// Pieces as one file: each field its length, in eight bytes, and then
/// itself.
pub(crate) fn keep(pieces: &[Piece]) -> Result<Vec<u8>, Failed> {
    let mut bytes = KEPT.to_vec();
    let mut field = |field: &[u8]| {
        bytes.extend((field.len() as u64).to_le_bytes());
        bytes.extend(field);
    };
    for piece in pieces {
        field(piece.name.as_bytes());
        field(piece.color.as_bytes());
        field(piece.parent.as_bytes());
        field(&piece.solid.placed(&piece.at)?.dump()?);
    }
    Ok(bytes)
}

/// The pieces of such a file.
pub fn kept(bytes: &[u8]) -> Result<Vec<Kept>, Failed> {
    let mut rest = bytes
        .strip_prefix(KEPT)
        .ok_or_else(|| failed("not a file of pieces, or of another kind of them"))?;
    let mut field = || {
        let (length, after) = rest.split_first_chunk::<8>()?;
        let (field, after) = after.split_at_checked(u64::from_le_bytes(*length) as usize)?;
        rest = after;
        Some(field.to_vec())
    };
    let mut pieces = Vec::new();
    while let Some(name) = field() {
        let text = |bytes: Option<Vec<u8>>| bytes.and_then(|bytes| String::from_utf8(bytes).ok());
        let (name, color, parent) = (text(Some(name)), text(field()), text(field()));
        let (Some(name), Some(color), Some(parent), Some(dump)) = (name, color, parent, field())
        else {
            return Err(failed("the file is cut short"));
        };
        pieces.push(Kept {
            name,
            color,
            parent,
            dump,
        });
    }
    Ok(pieces)
}
