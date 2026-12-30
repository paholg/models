//! Profiles from text: a font's glyphs, set in a line.
//!
//! Fonts are the system's, found by family and style, and those a front-end
//! adds: a browser gives a page no system fonts.

use std::sync::{Arc, LazyLock, PoisonError, RwLock, RwLockReadGuard};

use fontdb::{Database, Family, Query, Weight};
use glam::DVec2;
use kurbo::{BezPath, Point};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::Profile;
use crate::fill::{Rule, filled};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontStyle {
    Regular,
    Bold,
    Italic,
    BoldItalic,
}

static FONTS: LazyLock<RwLock<Database>> = LazyLock::new(|| {
    let mut fonts = Database::new();
    fonts.load_system_fonts();
    RwLock::new(fonts)
});

fn fonts() -> RwLockReadGuard<'static, Database> {
    FONTS.read().unwrap_or_else(PoisonError::into_inner)
}

/// Adds a font file's fonts to those that text is found in.
pub fn add_font(file: Vec<u8>) {
    let source = fontdb::Source::Binary(Arc::new(file));
    FONTS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .load_font_source(source);
}

/// A glyph's outline, scaled and moved along the line.
struct Pen {
    path: BezPath,
    scale: f64,
    x: f64,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.x + self.scale * f64::from(x),
            self.scale * f64::from(y),
        )
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.at(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.at(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.path.quad_to(self.at(x1, y1), self.at(x, y));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path
            .curve_to(self.at(x1, y1), self.at(x2, y2), self.at(x, y));
    }

    fn close(&mut self) {
        self.path.close_path();
    }
}

/// How much closer, or further, a font's `kern` table sets two glyphs: the
/// only kerning looked for, as it's all build123d's text has.
fn kerning(face: &Face, left: GlyphId, right: GlyphId) -> f64 {
    let Some(kern) = face.tables().kern else {
        return 0.0;
    };
    kern.subtables
        .into_iter()
        .filter(|table| table.horizontal && !table.variable)
        .find_map(|table| table.glyphs_kerning(left, right))
        .map_or(0.0, f64::from)
}

/// A line of text, its em `em` high, centered on the origin: across by how
/// far it advances, and up and down by the font's line, not by its ink.
/// Fails for a font the system hasn't got, or a character the font hasn't.
pub fn text(line: &str, em: f64, family: &str, style: FontStyle) -> Result<Profile, String> {
    let (shape, middle) = set(line, em, family, style)?;
    Ok(shape.moved(-middle))
}

/// The same, on the origin: centered across, its baseline through it.
pub fn text_on_line(
    line: &str,
    em: f64,
    family: &str,
    style: FontStyle,
) -> Result<Profile, String> {
    let (shape, middle) = set(line, em, family, style)?;
    Ok(shape.moved(DVec2::new(-middle.x, 0.0)))
}

/// A line from the origin, along its baseline, and where its middle is.
fn set(line: &str, em: f64, family: &str, style: FontStyle) -> Result<(Profile, DVec2), String> {
    let bold = matches!(style, FontStyle::Bold | FontStyle::BoldItalic);
    let italic = matches!(style, FontStyle::Italic | FontStyle::BoldItalic);
    let query = Query {
        families: &[Family::Name(family)],
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        style: if italic {
            fontdb::Style::Italic
        } else {
            fontdb::Style::Normal
        },
        ..Query::default()
    };
    let missing = || format!("the system has no font {family} {style:?}");
    let id = fonts().query(&query).ok_or_else(missing)?;
    let set = fonts()
        .with_face_data(id, |data, index| {
            let face = Face::parse(data, index).map_err(|e| e.to_string())?;
            let scale = em / f64::from(face.units_per_em());
            let mut pen = Pen {
                path: BezPath::new(),
                scale,
                x: 0.0,
            };
            let mut glyphs = Vec::new();
            let mut last = None;
            for c in line.chars() {
                let glyph = face
                    .glyph_index(c)
                    .ok_or_else(|| format!("{family} has no {c:?}"))?;
                if let Some(last) = last {
                    pen.x += scale * kerning(&face, last, glyph);
                }
                face.outline_glyph(glyph, &mut pen);
                glyphs.push((std::mem::take(&mut pen.path), Rule::NonZero));
                pen.x += scale * f64::from(face.glyph_hor_advance(glyph).unwrap_or(0));
                last = Some(glyph);
            }
            // As build123d centers a line: across by how far it advances,
            // and up and down by the font's line, from its ascender down
            // to its descender and the gap under that.
            let (up, down) = (f64::from(face.ascender()), f64::from(face.descender()));
            let line = up - down + f64::from(face.line_gap());
            let middle = DVec2::new(pen.x / 2.0, scale * (up - line / 2.0));
            Ok::<_, String>((glyphs, middle))
        })
        .ok_or_else(missing)??;
    let (glyphs, middle) = set;
    let shape = filled(&glyphs)?.ok_or("the text is all space")?;
    Ok((shape, middle))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each glyph a region, or more, and a counter a hole in it.
    #[test]
    fn glyphs_are_regions_and_counters_holes() {
        use FontStyle::{Bold, BoldItalic};
        let expect = [
            ("S", "TeX Gyre Termes", BoldItalic, 1, 0),
            ("SET", "TeX Gyre Termes", Bold, 3, 0),
            ("AV To", "Liberation Sans", Bold, 4, 2),
            ("Fox", "TeX Gyre Bonum", Bold, 3, 1),
        ];
        for (line, family, style, regions, holes) in expect {
            let set = text(line, 10.0, family, style).unwrap();
            assert_eq!(set.regions.len(), regions, "{line}");
            let counters: usize = set.regions.iter().map(|r| r.holes.len()).sum();
            assert_eq!(counters, holes, "{line}");
        }
    }

    #[test]
    fn what_cant_be_set_says_why() {
        let none = text("a", 10.0, "No Such Font", FontStyle::Regular).unwrap_err();
        assert_eq!(none, "the system has no font No Such Font Regular");
        let space = text(" ", 10.0, "Liberation Sans", FontStyle::Regular).unwrap_err();
        assert_eq!(space, "the text is all space");
    }
}
