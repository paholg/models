//! What a kernel's STEP file hasn't got: each solid a part of its own, with
//! a name and a color, in the groups its piece is in. A CAD program shows
//! one solid of many, unnamed, without.
//!
//! The kernel writes its solids, in the order it's given them, as
//! `MANIFOLD_SOLID_BREP`s of one representation of one product. That end
//! of the file is written again here, as an assembly.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::Failed;

/// What one solid of a STEP file is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Label {
    pub name: String,
    /// A CSS color, or none.
    pub color: String,
    /// The groups it's in, outermost first: `lid/lid front`.
    pub parent: String,
}

/// A CSS color's red, green and blue, each of 0 to 1: none for one that
/// isn't any.
pub(crate) fn rgb(color: &str) -> Option<[f64; 3]> {
    // X11's grays, by how light: `gray20`.
    let gray = color
        .strip_prefix("gray")
        .and_then(|light| light.parse::<f64>().ok());
    if let Some(light) = gray {
        return Some([light / 100.0; 3]);
    }
    let [r, g, b, _] = csscolorparser::parse(color).ok()?.to_array();
    Some([r, g, b].map(f64::from))
}

fn failed(why: &str) -> Failed {
    Failed {
        doing: "step",
        why: why.into(),
    }
}

/// A string as STEP writes one.
fn quoted(text: &str) -> String {
    let plain: String = text
        .chars()
        .map(|c| if c.is_ascii() && c != '\\' { c } else { '_' })
        .collect();
    format!("'{}'", plain.replace('\'', "''"))
}

/// The ids a record refers to, in order.
fn refs(record: &str) -> Vec<u64> {
    let after = record.split_once('=').map_or(record, |(_, after)| after);
    after
        .split('#')
        .skip(1)
        .filter_map(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}

struct Writer {
    text: String,
    next: u64,
}

impl Writer {
    fn add(&mut self, record: &str) -> u64 {
        let id = self.next;
        self.next += 1;
        writeln!(self.text, "#{id} = {record};").expect("a string takes it");
        id
    }
}

/// A kernel's STEP file of solids, as an assembly of them: one label to a
/// solid, in the file's order.
pub fn labeled(step: &[u8], labels: &[Label], title: &str) -> Result<Vec<u8>, Failed> {
    let text = std::str::from_utf8(step).map_err(|_| failed("its file isn't text"))?;
    let lines: Vec<&str> = text.lines().collect();
    let record = |kind: &str| {
        let is = |line: &&str| {
            line.split_once('=')
                .is_some_and(|(_, after)| after.trim_start().starts_with(kind))
        };
        let found = lines.iter().rposition(is);
        found.ok_or_else(|| failed(&format!("its file has no {kind}")))
    };
    // Its one representation: the solids, then their context.
    let shape = record("ADVANCED_BREP_SHAPE_REPRESENTATION")?;
    let mut solids = refs(lines[shape]);
    let context = solids.pop().ok_or_else(|| failed("no context"))?;
    if solids.len() != labels.len() {
        return Err(failed("its file hasn't a solid to a label"));
    }
    // Its one product: the assembly's.
    let product = record("PRODUCT(")?;
    let made = *refs(lines[product])
        .first()
        .ok_or_else(|| failed("no product context"))?;
    let defined = record("PRODUCT_DEFINITION(")?;
    let [_, design] = refs(lines[defined])[..] else {
        return Err(failed("its product's definition isn't as expected"));
    };
    // A record's own id.
    let own = |line: usize| {
        let id = lines[line].trim_start().strip_prefix('#');
        let id = id.and_then(|id| id.split([' ', '=']).next()?.parse::<u64>().ok());
        id.ok_or_else(|| failed("a record has no id"))
    };
    let root = own(defined)?;
    let product_id = own(product)?;

    let mut out = Writer {
        text: String::new(),
        next: own(shape)?,
    };
    for (i, line) in lines[..shape].iter().enumerate() {
        if i == product {
            let name = quoted(title);
            writeln!(
                out.text,
                "#{product_id} = PRODUCT({name}, {name}, '', (#{made}));"
            )
        } else if line.starts_with("FILE_SCHEMA") {
            // The schema that has colors.
            writeln!(
                out.text,
                "FILE_SCHEMA(('AUTOMOTIVE_DESIGN {{ 1 0 10303 214 1 1 1 1 }}'));"
            )
        } else {
            writeln!(out.text, "{line}")
        }
        .expect("a string takes it");
    }
    let origin = out.add("CARTESIAN_POINT('', (0., 0., 0.))");
    let up = out.add("DIRECTION('', (0., 0., 1.))");
    let across = out.add("DIRECTION('', (1., 0., 0.))");
    let axes = out.add(&format!(
        "AXIS2_PLACEMENT_3D('', #{origin}, #{up}, #{across})"
    ));
    // A product of its own, and how it's shaped: its definition's id.
    let part = |out: &mut Writer, name: &str, items: &str, kind: &str| {
        let name = quoted(name);
        let product = out.add(&format!("PRODUCT({name}, {name}, '', (#{made}))"));
        let formed = out.add(&format!("PRODUCT_DEFINITION_FORMATION('', '', #{product})"));
        let defined = out.add(&format!(
            "PRODUCT_DEFINITION('design', '', #{formed}, #{design})"
        ));
        let shaped = out.add(&format!("PRODUCT_DEFINITION_SHAPE('', '', #{defined})"));
        let shape = out.add(&format!("{kind}('', ({items}), #{context})"));
        out.add(&format!(
            "SHAPE_DEFINITION_REPRESENTATION(#{shaped}, #{shape})"
        ));
        (defined, shape)
    };
    // One in another, where it's drawn.
    let mut used = 0;
    let mut within = |out: &mut Writer, name: &str, whole: (u64, u64), part: (u64, u64)| {
        used += 1;
        let name = quoted(name);
        let usage = out.add(&format!(
            "NEXT_ASSEMBLY_USAGE_OCCURRENCE('{used}', {name}, '', #{}, #{}, $)",
            whole.0, part.0
        ));
        let shaped = out.add(&format!("PRODUCT_DEFINITION_SHAPE('', '', #{usage})"));
        let moved = out.add(&format!(
            "ITEM_DEFINED_TRANSFORMATION('', '', #{axes}, #{axes})"
        ));
        let related = out.add(&format!(
            "( REPRESENTATION_RELATIONSHIP('', '', #{}, #{}) \
             REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{moved}) \
             SHAPE_REPRESENTATION_RELATIONSHIP() )",
            part.1, whole.1
        ));
        out.add(&format!(
            "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{related}, #{shaped})"
        ));
    };
    let whole_shape = out.add(&format!("SHAPE_REPRESENTATION('', (#{axes}), #{context})"));
    let whole_shaped = out.add(&format!("PRODUCT_DEFINITION_SHAPE('', '', #{root})"));
    out.add(&format!(
        "SHAPE_DEFINITION_REPRESENTATION(#{whole_shaped}, #{whole_shape})"
    ));
    let whole = (root, whole_shape);

    // Groups by their paths, each made when first it's wanted.
    let mut groups: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut styled = Vec::new();
    for (label, solid) in labels.iter().zip(solids) {
        let mut holder = whole;
        let mut path = String::new();
        for group in label.parent.split('/').filter(|group| !group.is_empty()) {
            path = format!("{path}/{group}");
            holder = match groups.get(&path) {
                Some(&made) => made,
                None => {
                    let items = format!("#{axes}");
                    let made = part(&mut out, group, &items, "SHAPE_REPRESENTATION");
                    within(&mut out, group, holder, made);
                    groups.insert(path.clone(), made);
                    made
                }
            };
        }
        let items = format!("#{axes}, #{solid}");
        let made = part(
            &mut out,
            &label.name,
            &items,
            "ADVANCED_BREP_SHAPE_REPRESENTATION",
        );
        within(&mut out, &label.name, holder, made);
        if let Some([r, g, b]) = rgb(&label.color) {
            let color = out.add(&format!("COLOUR_RGB('', {r:.4}, {g:.4}, {b:.4})"));
            let fill = out.add(&format!("FILL_AREA_STYLE_COLOUR('', #{color})"));
            let area = out.add(&format!("FILL_AREA_STYLE('', (#{fill}))"));
            let filled = out.add(&format!("SURFACE_STYLE_FILL_AREA(#{area})"));
            let side = out.add(&format!("SURFACE_SIDE_STYLE('', (#{filled}))"));
            let usage = out.add(&format!("SURFACE_STYLE_USAGE(.BOTH., #{side})"));
            let style = out.add(&format!("PRESENTATION_STYLE_ASSIGNMENT((#{usage}))"));
            styled.push(out.add(&format!("STYLED_ITEM('', (#{style}), #{solid})")));
        }
    }
    if !styled.is_empty() {
        let all: Vec<String> = styled.iter().map(|id| format!("#{id}")).collect();
        out.add(&format!(
            "MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('', ({}), #{context})",
            all.join(", ")
        ));
    }
    out.text.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    Ok(out.text.into_bytes())
}
