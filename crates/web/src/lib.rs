//! The browser's front-end to `generator`, compiled to wasm: `web/` has the
//! page that calls it, from its workers.
//!
//! Parameters, printers and descriptions cross as JSON text. Triangles and
//! files cross as typed arrays, which a worker can hand to the page without
//! copying them.
//!
//! A panic stops a wasm module for good, so whoever calls this has to load it
//! again after one. The panic's message is thrown first, as far as it can be:
//! see `start`.

use std::collections::BTreeMap;

use generator::{
    Draw, DynProject, EdgeKind, Outputs, PROJECTS, Printer, Request, Shape, Tuning, generate, kept,
    parts,
};
use glam::DVec3;
use js_sys::{Array, Float32Array, Float64Array, Object, Reflect, Uint8Array, Uint32Array};
use kernel_brepkit::Brepkit;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn log_error(text: &str);
}

/// Runs once, as the module loads.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|panic| log_error(&panic.to_string())));
}

fn error(why: impl std::fmt::Display) -> JsError {
    JsError::new(&why.to_string())
}

fn project(name: &str) -> Result<&'static dyn DynProject, JsError> {
    PROJECTS
        .iter()
        .copied()
        .find(|p| p.name() == name)
        .ok_or_else(|| error(format!("no project named {name}")))
}

/// Parameters as JSON, or an empty string for every default.
fn json(text: &str) -> Result<Value, JsError> {
    match text {
        "" => Ok(Value::Null),
        text => serde_json::from_str(text).map_err(error),
    }
}

/// A Snapmaker U1, for whatever the page leaves out.
fn printer(text: &str) -> Result<Printer, JsError> {
    let given = json(text)?;
    let number = |name: &str, default: f64| given[name].as_f64().unwrap_or(default);
    let bed = |i: usize| given["bed"][i].as_f64().unwrap_or(270.0);
    Ok(Printer {
        toolheads: number("toolheads", 4.0) as u8,
        bed: DVec3::new(bed(0), bed(1), bed(2)),
        nozzle: number("nozzle", 0.4),
        variants: number("variants", 8.0) as u8,
    })
}

fn tuning(tuning: &[Tuning]) -> Value {
    tuning
        .iter()
        .map(|t| json!({"name": t.name, "value": t.value, "why": t.why}))
        .collect()
}

/// Adds a font file: a page has no system fonts, so text needs its own.
#[wasm_bindgen]
pub fn add_font(file: Vec<u8>) {
    generator::add_font(file);
}

/// Every project's name, description and parameters' JSON Schema.
#[wasm_bindgen]
pub fn projects() -> String {
    let all = PROJECTS
        .iter()
        .map(|p| json!({"name": p.name(), "description": p.description(), "schema": p.params()}));
    all.collect::<Value>().to_string()
}

/// What a project makes of these parameters, as JSON: or, for parameters it
/// turns down, `{"invalid": {"field", "why"}}`.
#[wasm_bindgen]
pub fn design(name: &str, params: &str, on: &str) -> Result<String, JsError> {
    let design = match project(name)?.design(&json(params)?, &printer(on)?) {
        Ok(design) => design,
        Err(invalid) => {
            let invalid = json!({"field": invalid.field, "why": invalid.why});
            return Ok(json!({"invalid": invalid}).to_string());
        }
    };
    let objects = design.objects.iter().map(|o| {
        json!({
            "name": o.name,
            "description": o.description,
            "count": o.count,
            "tuning": tuning(&o.tuning),
        })
    });
    let views = design
        .views
        .iter()
        .map(|v| json!({"name": v.name, "description": v.description, "uses": v.uses}));
    Ok(json!({
        "objects": objects.collect::<Value>(),
        "views": views.collect::<Value>(),
        "plates": design.plates,
        "tuning": tuning(&design.tuning),
    })
    .to_string())
}

/// A JavaScript object of these fields.
fn object<const N: usize>(fields: [(&str, JsValue); N]) -> Object {
    let object = Object::new();
    for (name, value) in fields {
        Reflect::set(&object, &name.into(), &value).expect("a new object takes any field");
    }
    object
}

fn shape(shape: &Shape) -> Object {
    // An edge is its kind, its ends, its middle, which way it runs there and
    // its length: fourteen numbers, which web/geometry.js reads.
    let edges: Vec<f64> = shape
        .edges
        .iter()
        .flat_map(|edge| {
            let kind = match edge.kind {
                EdgeKind::Line => 0.0,
                EdgeKind::Arc => 1.0,
                EdgeKind::Other => 2.0,
            };
            let [from, to] = edge.ends;
            [kind, from.x, from.y, from.z, to.x, to.y, to.z]
                .into_iter()
                .chain(edge.middle.to_array())
                .chain(edge.along.to_array())
                .chain([edge.length])
        })
        .collect();
    let matrix = |to: &generator::Placement| {
        Float64Array::from(&glam::DMat4::from(to.as_affine()).to_cols_array()[..]).into()
    };
    let color = shape
        .color
        .map_or(JsValue::NULL, |color| Float64Array::from(&color[..]).into());
    object([
        ("name", shape.name.as_str().into()),
        ("parent", shape.parent.as_str().into()),
        ("color", color),
        ("positions", Float32Array::from(&shape.positions[..]).into()),
        ("normals", Float32Array::from(&shape.normals[..]).into()),
        ("faces", Uint32Array::from(&shape.faces[..]).into()),
        ("creases", Float32Array::from(&shape.creases[..]).into()),
        ("edges", Float64Array::from(&edges[..]).into()),
        ("at", matrix(&shape.at)),
        ("place", matrix(&shape.place)),
    ])
}

/// Draws objects and views, and makes what `want` names of them: any of
/// `step`, `orca`, `pieces`, `drawn`, `scene`, `audit`, `fits` and `printing`.
///
/// `names` are what to draw, or all of it if there are none. `drawn` is an
/// object of what the `drawn` files of an earlier call hold, by object: those
/// aren't drawn again.
#[wasm_bindgen]
pub fn draw(
    name: &str,
    params: &str,
    on: &str,
    names: Vec<String>,
    want: Vec<String>,
    drawn: &Object,
) -> Result<Object, JsError> {
    let mut known = BTreeMap::new();
    for entry in Object::entries(drawn).iter() {
        let entry: Array = entry.unchecked_into();
        let name = entry.get(0).as_string().unwrap_or_default();
        known.insert(name, Uint8Array::new(&entry.get(1)).to_vec());
    }
    let wants = |name: &str| want.iter().any(|w| w == name);
    let request = Request {
        project: project(name)?,
        params: json(params)?,
        printer: printer(on)?,
        only: (!names.is_empty()).then_some(names),
        want: Outputs {
            step: wants("step"),
            orca: wants("orca"),
            audit: wants("audit"),
            fits: wants("fits"),
            printing: wants("printing"),
            shots: false,
            pieces: wants("pieces"),
            drawn: wants("drawn"),
            scene: wants("scene"),
        },
        looks: Vec::new(),
        drawn: known,
    };
    let made = generate(&request, Brepkit::new, &|_| {}).map_err(error)?;
    let files: Array = made
        .files
        .iter()
        .map(|file| {
            object([
                ("name", file.name.as_str().into()),
                ("bytes", Uint8Array::from(&file.bytes[..]).into()),
            ])
        })
        .collect();
    let scenes: Array = made
        .scenes
        .iter()
        .map(|scene| {
            object([
                ("name", scene.name.as_str().into()),
                (
                    "shapes",
                    scene.shapes.iter().map(shape).collect::<Array>().into(),
                ),
            ])
        })
        .collect();
    let at = |at: DVec3| at.to_array();
    let spots = made
        .spots
        .iter()
        .map(|s| json!({"object": s.object, "at": at(s.at), "said": s.to_string()}));
    let fits = made.fits.iter().map(|f| {
        json!({"view": f.view, "pieces": f.pieces, "gap": f.gap, "overlap": f.overlap, "at": at(f.at)})
    });
    let printed = made.printed.iter().map(
        |p| json!({"object": p.object, "piece": p.piece, "bed": p.bed, "overhang": p.overhang}),
    );
    let report = json!({
        "spots": spots.collect::<Value>(),
        "skipped": made.skipped,
        "fits": fits.collect::<Value>(),
        "printed": printed.collect::<Value>(),
        "warnings": made.warnings,
        "tuning": tuning(&made.tuning),
    });
    Ok(object([
        ("files", files.into()),
        ("scenes", scenes.into()),
        ("report", report.to_string().into()),
    ]))
}

/// What a change does to one object's pieces, from two of its `pieces`
/// files: either may be empty, for an object that wasn't or isn't there. The
/// files may come from different builds of this module.
#[wasm_bindgen]
pub fn compare(old: &[u8], new: &[u8]) -> Result<Array, JsError> {
    let read = |bytes: &[u8]| match bytes {
        [] => Ok(Vec::new()),
        bytes => kept(bytes).map_err(error),
    };
    let (olds, news) = (read(old)?, read(new)?);
    // Pieces of one name pair up in their order.
    let mut rest: Vec<_> = news.iter().map(Some).collect();
    let mut pairs = Vec::new();
    for old in &olds {
        let mut same = rest
            .iter_mut()
            .filter(|new| new.is_some_and(|new| new.name == old.name));
        pairs.push((Some(old), same.next().and_then(Option::take)));
    }
    pairs.extend(rest.into_iter().flatten().map(|new| (None, Some(new))));
    let all = Array::new();
    for (old, new) in pairs {
        // Roughly: a piece and itself changed are more than brepkit cuts
        // from each other exactly.
        let draw = Draw::new(Brepkit::rough());
        let (made, why) = parts(&draw, old, new).map_err(error)?;
        let parts: Array = made
            .iter()
            .map(|(kind, part)| object([("kind", (*kind).into()), ("shape", shape(part).into())]))
            .collect();
        let name = &old.or(new).expect("a pair is of one at least").name;
        all.push(&object([
            ("piece", name.as_str().into()),
            ("parts", parts.into()),
            ("why", why.map_or(JsValue::NULL, Into::into)),
        ]));
    }
    Ok(all)
}
