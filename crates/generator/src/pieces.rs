//! An object's pieces, kept as they sit: to read again in another run, or
//! another build, and compare.

use crate::{Failed, Piece};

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
