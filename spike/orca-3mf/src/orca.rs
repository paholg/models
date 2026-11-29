//! An OrcaSlicer project, written from scratch: a zip of XML, in memory.
//!
//! No Orca, no subprocess and no filesystem, so it runs in a browser too. What
//! Orca needs of each member is from its reader, `_BBS_3MF_Importer` in
//! `src/libslic3r/Format/bbs_3mf.cpp`, and from slicing what this writes.
//!
//! The project is a "published" one: it applies the settings it lists over
//! whatever presets Orca has selected, and carries no presets of its own.
//!
//! What Orca's CLI can't do without, of everything `Layout` can leave out:
//!
//! * `_rels/.rels`, naming the root model, and the root model.
//! * `OrcaSlicer` in the root model's metadata, or an `Application` that
//!   starts `OrcaSlicer-` or `BambuStudio-`: without one the CLI lays the
//!   objects out again, all on one plate. The version is the `OrcaSlicer` one
//!   if it's there, and one newer than the Orca reading it is refused.
//! * `Metadata/model_settings.config`, for anything but bare geometry: names,
//!   filaments, settings and plates are all there. Its `<part>`s match meshes
//!   by id, and its `<plate>`s objects by id.
//! * An id of its own for every mesh in the project, whatever file it's in.
//! * Meshes about their own middles, once two parts share one.
//!
//! It reads no thumbnails, no `[Content_Types].xml`, no UUIDs, and nothing of
//! `slice_info.config` or `filament_sequence.json` that a project not yet
//! sliced has; and it takes meshes in the root model as it does those in
//! files of their own.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;

const CORE: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";
const PRODUCTION: &str = "http://schemas.microsoft.com/3dmanufacturing/production/2015/06";
const MODEL_TYPE: &str = "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// How many extruder variants a setting kept for each is published for: the
/// U1's four heads, standard and high flow. See `VARIANTS` in
/// `python/build/orca.py`.
pub const VARIANTS: usize = 8;

/// How far over a pause's height to name its layer: half the thinnest layer.
/// Orca gives a pause to the layer whose top is nearest, and runs it before
/// that layer.
pub const PAUSE_OVER: f64 = 0.04;

/// Where Orca keeps a setting, which is the narrowest thing that can have a
/// value of its own. From `PrintConfig.hpp`: a key of `PrintRegionConfig` is a
/// part's, one of `PrintObjectConfig` an object's, and any other the project's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Part,
    Object,
    Project,
}

/// A setting's name, and what Orca's source says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: &'static str,
    pub level: Level,
    /// In `print_options_with_variant` of `PrintConfig.cpp`: a list with a
    /// value for each extruder variant, published as `name#N` for each.
    pub per_variant: bool,
}

/// The settings the spike uses or was asked about. `tests::keys_match_orca`
/// checks each against `$ORCA_SOURCE`.
#[allow(dead_code)]
pub mod key {
    use super::{Key, Level};

    const fn key(name: &'static str, level: Level) -> Key {
        Key {
            name,
            level,
            per_variant: false,
        }
    }

    pub const LAYER_HEIGHT: Key = key("layer_height", Level::Object);
    pub const INITIAL_LAYER_PRINT_HEIGHT: Key = key("initial_layer_print_height", Level::Project);
    pub const BOTTOM_SURFACE_PATTERN: Key = key("bottom_surface_pattern", Level::Part);
    pub const TOP_SURFACE_PATTERN: Key = key("top_surface_pattern", Level::Part);
    pub const SOLID_INFILL_DIRECTION: Key = key("solid_infill_direction", Level::Part);
    pub const ALIGN_INFILL_DIRECTION_TO_MODEL: Key =
        key("align_infill_direction_to_model", Level::Part);
    pub const WALL_GENERATOR: Key = key("wall_generator", Level::Object);
    pub const BRIM_TYPE: Key = key("brim_type", Level::Object);
    pub const BRIM_WIDTH: Key = key("brim_width", Level::Object);
    pub const SPARSE_INFILL_DENSITY: Key = key("sparse_infill_density", Level::Part);
    pub const WALL_LOOPS: Key = key("wall_loops", Level::Part);
    pub const SKIRT_LOOPS: Key = key("skirt_loops", Level::Project);
    pub const ENABLE_PRIME_TOWER: Key = key("enable_prime_tower", Level::Project);
    pub const INITIAL_LAYER_INFILL_SPEED: Key = Key {
        name: "initial_layer_infill_speed",
        level: Level::Project,
        per_variant: true,
    };

    pub const ALL: &[Key] = &[
        LAYER_HEIGHT,
        INITIAL_LAYER_PRINT_HEIGHT,
        BOTTOM_SURFACE_PATTERN,
        TOP_SURFACE_PATTERN,
        SOLID_INFILL_DIRECTION,
        ALIGN_INFILL_DIRECTION_TO_MODEL,
        WALL_GENERATOR,
        BRIM_TYPE,
        BRIM_WIDTH,
        SPARSE_INFILL_DENSITY,
        WALL_LOOPS,
        SKIRT_LOOPS,
        ENABLE_PRIME_TOWER,
        INITIAL_LAYER_INFILL_SPEED,
    ];
}

/// A setting and its value, as Orca writes it in a preset: `0.2`, `monotonic`,
/// `1`, `15%`.
#[derive(Clone, Debug)]
pub struct Setting {
    pub key: Key,
    pub value: String,
}

pub fn set(key: Key, value: impl Into<String>) -> Setting {
    Setting {
        key,
        value: value.into(),
    }
}

/// A closed surface. Orca flips one whose volume comes out negative, so the
/// winding only has to be consistent; counter-clockwise from outside is right.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// A box from the origin to `size`.
    pub fn cuboid(size: [f32; 3]) -> Mesh {
        let [x, y, z] = size;
        Mesh {
            vertices: vec![
                [0.0, 0.0, 0.0],
                [x, 0.0, 0.0],
                [x, y, 0.0],
                [0.0, y, 0.0],
                [0.0, 0.0, z],
                [x, 0.0, z],
                [x, y, z],
                [0.0, y, z],
            ],
            triangles: vec![
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [1, 2, 6],
                [1, 6, 5],
                [2, 3, 7],
                [2, 7, 6],
                [3, 0, 4],
                [3, 4, 7],
            ],
        }
    }

    /// The middle of the box round it.
    fn center(&self) -> [f32; 3] {
        let mut center = [0.0; 3];
        for (axis, c) in center.iter_mut().enumerate() {
            let along = self.vertices.iter().map(|v| v[axis]);
            let (low, high) = along.fold((f32::MAX, f32::MIN), |(low, high), v| {
                (low.min(v), high.max(v))
            });
            *c = (low + high) / 2.0;
        }
        center
    }

    /// The same surface inside out, to see what Orca makes of it.
    pub fn inside_out(mut self) -> Mesh {
        for t in &mut self.triangles {
            t.swap(1, 2);
        }
        self
    }
}

/// A move and a turn, in millimeters: the three rows of the matrix that takes
/// a column `(x, y, z, 1)` to where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform(pub [[f64; 4]; 3]);

impl Transform {
    pub const IDENTITY: Transform = Transform::translate(0.0, 0.0, 0.0);

    pub const fn translate(x: f64, y: f64, z: f64) -> Transform {
        Transform([[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]])
    }

    /// A quarter turn counter-clockwise from above, then a move.
    pub const fn quarter_turn(x: f64, y: f64, z: f64) -> Transform {
        Transform([[0.0, -1.0, 0.0, x], [1.0, 0.0, 0.0, y], [0.0, 0.0, 1.0, z]])
    }

    /// This, after a move.
    fn after_move(mut self, by: [f32; 3]) -> Transform {
        for row in &mut self.0 {
            row[3] += (0..3).map(|c| row[c] * f64::from(by[c])).sum::<f64>();
        }
        self
    }

    /// As 3MF has it: where the x axis goes, then y, then z, then the origin.
    /// That's the matrix a column at a time.
    fn to_3mf(self) -> String {
        let m = self.0;
        let mut out = String::new();
        for c in 0..4 {
            for row in m {
                if !out.is_empty() {
                    out.push(' ');
                }
                write!(out, "{}", row[c]).unwrap();
            }
        }
        out
    }

    /// As Orca's own `matrix` has it: all four rows, a row at a time.
    fn to_rows(self) -> String {
        let mut out = String::new();
        for row in self.0 {
            for v in row {
                write!(out, "{v} ").unwrap();
            }
        }
        out + "0 0 0 1"
    }
}

/// One piece of an object: a volume, in Orca's code.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub mesh: Mesh,
    /// Where the mesh goes in its object.
    pub transform: Transform,
    /// The filament it prints in, from 1.
    pub filament: u32,
    /// Settings of `Level::Part` only.
    pub settings: Vec<Setting>,
}

/// What Orca lists as one object: parts that print as one.
#[derive(Clone, Debug)]
pub struct Object {
    pub name: String,
    pub parts: Vec<Part>,
    /// Where it goes on its plate, from the plate's front left corner.
    pub transform: Transform,
    /// Settings of `Level::Object`, or of `Level::Part` for every part.
    pub settings: Vec<Setting>,
}

#[derive(Clone, Debug, Default)]
pub struct Plate {
    pub name: String,
    pub objects: Vec<Object>,
    /// Heights to pause at.
    pub pauses: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Project {
    /// The printer's bed, which sets how far apart Orca lays its plates out.
    pub bed: [f64; 2],
    /// Settings of any level, applied over the selected presets.
    pub settings: Vec<Setting>,
    pub plates: Vec<Plate>,
}

/// Where the meshes go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meshes {
    /// In `3D/3dmodel.model`, beside the objects made of them.
    Inline,
    /// Each object's in a `3D/Objects/object_N.model`, as Orca writes them.
    Split,
}

/// What to write beyond what Orca can't do without. The defaults are what
/// the real writer should do; the rest is for finding out what breaks.
#[derive(Clone, Debug)]
pub struct Layout {
    pub meshes: Meshes,
    /// `Application`, to say who wrote it: `BambuStudio-…` or `OrcaSlicer-…`
    /// make Orca's CLI take the plates and placements as they are.
    pub application: Option<String>,
    /// `OrcaSlicer`, the version of Orca it's as if written by.
    pub orca_version: Option<String>,
    /// `BambuStudio:3mfVersion`.
    pub version_3mf: bool,
    /// The `orca_published` metadata.
    pub published: bool,
    /// The setting a published project with none carries, unlisted.
    pub dummy_setting: bool,
    pub uuids: bool,
    pub content_types: bool,
    pub slice_info: bool,
    pub filament_sequence: bool,
    /// Each part's `matrix`, and the `source_*` beside it.
    pub part_matrix: bool,
    pub mesh_stat: bool,
    /// `auto_drop` on each object.
    pub auto_drop: bool,
    /// The `<plate>`s of the model settings.
    pub plates: bool,
    /// `Metadata/model_settings.config` at all.
    pub model_settings: bool,
    /// How many times to escape a plate's name: Orca unescapes it twice.
    pub plate_name_escapes: usize,
    /// Write each mesh about its own middle, as Orca does, and move its part
    /// to suit. Orca puts a part of a mesh it has read already where the
    /// first would go if it weren't turned, unless the mesh is about its
    /// middle.
    pub center_meshes: bool,
    /// Write a mesh once, however many parts are of it.
    pub share_meshes: bool,
    /// Number the meshes of each `Meshes::Split` file from 1, to see Orca
    /// take them for each other.
    pub restart_ids: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            meshes: Meshes::Inline,
            application: Some("BambuStudio-02.08.01.55".into()),
            orca_version: Some("2.6.0-dev".into()),
            version_3mf: true,
            published: true,
            dummy_setting: true,
            uuids: false,
            content_types: true,
            slice_info: false,
            filament_sequence: false,
            part_matrix: false,
            mesh_stat: false,
            auto_drop: true,
            plates: true,
            model_settings: true,
            plate_name_escapes: 2,
            center_meshes: true,
            share_meshes: true,
            restart_ids: false,
        }
    }
}

#[derive(Debug)]
pub enum Error {
    /// A setting where Orca keeps none of its kind.
    Misplaced {
        key: &'static str,
        on: String,
    },
    Zip(zip::result::ZipError),
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Misplaced { key, on } => write!(f, "Orca keeps no {key} for {on}"),
            Error::Zip(e) => write!(f, "{e}"),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<zip::result::ZipError> for Error {
    fn from(e: zip::result::ZipError) -> Self {
        Error::Zip(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Text, as XML: and all that Orca's own `xml_unescape` undoes.
fn esc_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// An attribute's value, as XML.
fn esc(text: &str) -> String {
    esc_text(text).replace('"', "&quot;").replace('\n', "&#10;")
}

/// The text of one of the model's `<metadata>`, which Orca unescapes once
/// more than XML does: `&` goes in as `&amp;amp;`. Its second pass knows only
/// `&amp;`, `&lt;` and `&gt;`, so a quote escaped twice would stay `&quot;`.
fn esc_twice(text: &str) -> String {
    esc_text(&esc_text(text))
}

/// A stand-in for a UUID, which Orca reads only to restore its own backups.
/// It's a different one for each `id` and `kind`, and never ends as Orca's
/// own do: those it takes a backup's object id from.
fn uuid(kind: u8, id: u32) -> String {
    format!("{id:08x}-0000-4000-80{kind:02x}-000000000000")
}

/// A part's mesh in the project: its `<object>`'s id, which is its `<part>`'s
/// too, and where that is.
struct MeshRef {
    id: u32,
    /// The file it's in, if not the root model.
    path: Option<String>,
    /// Whether this part is the one to write it, not a later part of the
    /// same mesh.
    first: bool,
}

/// An object and its ids. Every id of a project is its own, across all its
/// model files: Orca tells two meshes apart by id alone, whatever file each
/// is in. Each object's meshes take theirs, then the object.
struct Numbered<'a> {
    plate: usize, // from 1
    object: &'a Object,
    id: u32,
    parts: Vec<MeshRef>,
}

fn number<'a>(project: &'a Project, layout: &Layout) -> Vec<Numbered<'a>> {
    let split = layout.meshes == Meshes::Split;
    let mut next = 1;
    let mut all = Vec::new();
    let mut seen: Vec<(&Mesh, u32, Option<String>)> = Vec::new();
    for (k, plate) in project.plates.iter().enumerate() {
        for object in &plate.objects {
            // The meshes this object is the first to use.
            let mut firsts: Vec<&Mesh> = Vec::new();
            for part in &object.parts {
                let known = seen.iter().any(|(mesh, ..)| **mesh == part.mesh)
                    || firsts.contains(&&part.mesh);
                if !(layout.share_meshes && known) {
                    firsts.push(&part.mesh);
                }
            }
            let count = firsts.len() as u32;
            let (mut mesh_id, id) = if split && layout.restart_ids {
                (1, 1000 + all.len() as u32)
            } else {
                (next, next + count)
            };
            next += count + 1;
            let path = split.then(|| format!("3D/Objects/object_{id}.model"));
            let mut parts = Vec::new();
            for part in &object.parts {
                let known = seen.iter().find(|(mesh, ..)| **mesh == part.mesh);
                match known {
                    Some((_, id, path)) if layout.share_meshes => parts.push(MeshRef {
                        id: *id,
                        path: path.clone(),
                        first: false,
                    }),
                    _ => {
                        seen.push((&part.mesh, mesh_id, path.clone()));
                        parts.push(MeshRef {
                            id: mesh_id,
                            path: path.clone(),
                            first: true,
                        });
                        mesh_id += 1;
                    }
                }
            }
            all.push(Numbered {
                plate: k + 1,
                object,
                id,
                parts,
            });
        }
    }
    all
}

/// Where each plate's front left corner is: Orca lays plates out in rows, as
/// near square as they go, a fifth of the bed apart, the first at the origin
/// and the rows going down.
pub fn plate_origin(bed: [f64; 2], plates: usize, index: usize) -> (f64, f64) {
    const STRIDE: f64 = 1.2;
    let cols = (plates as f64).sqrt().ceil().max(1.0) as usize;
    (
        (index % cols) as f64 * bed[0] * STRIDE,
        -((index / cols) as f64) * bed[1] * STRIDE,
    )
}

fn check(project: &Project) -> Result<(), Error> {
    for plate in &project.plates {
        for object in &plate.objects {
            for s in &object.settings {
                if s.key.level > Level::Object {
                    return Err(Error::Misplaced {
                        key: s.key.name,
                        on: format!("an object ({})", object.name),
                    });
                }
            }
            for part in &object.parts {
                for s in &part.settings {
                    if s.key.level > Level::Part {
                        return Err(Error::Misplaced {
                            key: s.key.name,
                            on: format!("a part ({})", part.name),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// Where a mesh's own origin goes, in the mesh as given.
fn middle(mesh: &Mesh, layout: &Layout) -> [f32; 3] {
    if layout.center_meshes {
        mesh.center()
    } else {
        [0.0; 3]
    }
}

/// Where a part goes in its object, from its mesh as written.
fn placed(part: &Part, layout: &Layout) -> Transform {
    part.transform.after_move(middle(&part.mesh, layout))
}

fn mesh_xml(out: &mut String, id: u32, mesh: &Mesh, layout: &Layout) {
    write!(out, "  <object id=\"{id}\"").unwrap();
    if layout.uuids {
        write!(out, " p:UUID=\"{}\"", uuid(1, id)).unwrap();
    }
    out.push_str(" type=\"model\">\n   <mesh>\n    <vertices>\n");
    let [cx, cy, cz] = middle(mesh, layout);
    for [x, y, z] in &mesh.vertices {
        let (x, y, z) = (x - cx, y - cy, z - cz);
        writeln!(out, "     <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>").unwrap();
    }
    out.push_str("    </vertices>\n    <triangles>\n");
    for [a, b, c] in &mesh.triangles {
        writeln!(out, "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>").unwrap();
    }
    out.push_str("    </triangles>\n   </mesh>\n  </object>\n");
}

fn model_open(out: &mut String) {
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    writeln!(
        out,
        "<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"{CORE}\" xmlns:p=\"{PRODUCTION}\" requiredextensions=\"p\">"
    )
    .unwrap();
}

/// The settings a published project applies, as its two lists: the keys, and
/// the values as a preset has them. One kept per extruder variant is a key for
/// each, and a value repeated for each.
fn published(settings: &[Setting], layout: &Layout) -> (String, String) {
    let mut keys = Vec::new();
    let mut config = String::new();
    for s in settings {
        if !config.is_empty() {
            config.push('\n');
        }
        if s.key.per_variant {
            keys.extend((0..VARIANTS).map(|i| format!("\"{}#{i}\"", s.key.name)));
            let values = [s.value.as_str(); VARIANTS].join(",");
            write!(config, "{} = {values}", s.key.name).unwrap();
        } else {
            keys.push(format!("\"{}\"", s.key.name));
            write!(config, "{} = {}", s.key.name, s.value).unwrap();
        }
    }
    // Orca's GUI takes only the geometry of a published project with no
    // settings at all, and then no plates or their names either.
    if settings.is_empty() && layout.dummy_setting {
        config.push_str("layer_height = 0.2");
    }
    (format!("[{}]", keys.join(", ")), config)
}

fn root_model(project: &Project, layout: &Layout, all: &[Numbered]) -> String {
    let mut out = String::new();
    model_open(&mut out);
    let mut meta = |name: &str, value: &str| {
        writeln!(
            out,
            " <metadata name=\"{name}\">{}</metadata>",
            esc_twice(value)
        )
        .unwrap();
    };
    if let Some(application) = &layout.application {
        meta("Application", application);
    }
    if let Some(version) = &layout.orca_version {
        meta("OrcaSlicer", version);
    }
    if layout.version_3mf {
        meta("BambuStudio:3mfVersion", "1");
    }
    if layout.published {
        let (keys, config) = published(&project.settings, layout);
        meta("orca_published", "1");
        meta("orca_published_keys", &keys);
        meta("orca_published_config", &config);
    }
    out.push_str(" <resources>\n");
    for n in all {
        for (mesh, part) in n.parts.iter().zip(&n.object.parts) {
            if mesh.first && mesh.path.is_none() {
                mesh_xml(&mut out, mesh.id, &part.mesh, layout);
            }
        }
        write!(out, "  <object id=\"{}\"", n.id).unwrap();
        if layout.uuids {
            write!(out, " p:UUID=\"{}\"", uuid(2, n.id)).unwrap();
        }
        out.push_str(" type=\"model\">\n   <components>\n");
        for (mesh, part) in n.parts.iter().zip(&n.object.parts) {
            out.push_str("    <component");
            if let Some(path) = &mesh.path {
                write!(out, " p:path=\"/{path}\"").unwrap();
            }
            write!(out, " objectid=\"{}\"", mesh.id).unwrap();
            if layout.uuids {
                write!(out, " p:UUID=\"{}\"", uuid(3, mesh.id)).unwrap();
            }
            writeln!(out, " transform=\"{}\"/>", placed(part, layout).to_3mf()).unwrap();
        }
        out.push_str("   </components>\n  </object>\n");
    }
    out.push_str(" </resources>\n <build");
    if layout.uuids {
        write!(out, " p:UUID=\"{}\"", uuid(4, 0)).unwrap();
    }
    out.push_str(">\n");
    for n in all {
        let (x, y) = plate_origin(project.bed, project.plates.len(), n.plate - 1);
        let mut at = n.object.transform;
        at.0[0][3] += x;
        at.0[1][3] += y;
        write!(out, "  <item objectid=\"{}\"", n.id).unwrap();
        if layout.uuids {
            write!(out, " p:UUID=\"{}\"", uuid(5, n.id)).unwrap();
        }
        writeln!(out, " transform=\"{}\" printable=\"1\"/>", at.to_3mf()).unwrap();
    }
    out.push_str(" </build>\n</model>\n");
    out
}

/// The meshes an object is the first to use, as a model file of their own.
fn mesh_model(n: &Numbered, layout: &Layout) -> String {
    let mut out = String::new();
    model_open(&mut out);
    if layout.version_3mf {
        out.push_str(" <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n");
    }
    out.push_str(" <resources>\n");
    for (mesh, part) in n.parts.iter().zip(&n.object.parts) {
        if mesh.first {
            mesh_xml(&mut out, mesh.id, &part.mesh, layout);
        }
    }
    out.push_str(" </resources>\n <build/>\n</model>\n");
    out
}

fn config_meta(out: &mut String, indent: &str, key: &str, value: &str) {
    writeln!(
        out,
        "{indent}<metadata key=\"{}\" value=\"{}\"/>",
        esc(key),
        esc(value)
    )
    .unwrap();
}

/// Orca's own notes on the model: each object's name, filament and settings,
/// its parts', and what's on each plate.
fn model_settings(project: &Project, layout: &Layout, all: &[Numbered]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n");
    for n in all {
        write!(out, " <object id=\"{}\"", n.id).unwrap();
        if layout.auto_drop {
            out.push_str(" auto_drop=\"1\"");
        }
        out.push_str(">\n");
        config_meta(&mut out, "  ", "name", &n.object.name);
        // Orca drops the filament of an object's only part, for the object's own.
        let first = n.object.parts.first().map_or(1, |p| p.filament);
        config_meta(&mut out, "  ", "extruder", &first.to_string());
        for s in &n.object.settings {
            config_meta(&mut out, "  ", s.key.name, &s.value);
        }
        for (mesh, part) in n.parts.iter().zip(&n.object.parts) {
            let id = mesh.id;
            writeln!(out, "  <part id=\"{id}\" subtype=\"normal_part\">").unwrap();
            config_meta(&mut out, "   ", "name", &part.name);
            if layout.part_matrix {
                let at = placed(part, layout);
                config_meta(&mut out, "   ", "matrix", &at.to_rows());
                config_meta(&mut out, "   ", "source_object_id", "0");
                config_meta(&mut out, "   ", "source_volume_id", "0");
                for (axis, row) in ["x", "y", "z"].iter().zip(at.0) {
                    let key = format!("source_offset_{axis}");
                    config_meta(&mut out, "   ", &key, &row[3].to_string());
                }
            }
            config_meta(&mut out, "   ", "extruder", &part.filament.to_string());
            for s in &part.settings {
                config_meta(&mut out, "   ", s.key.name, &s.value);
            }
            if layout.mesh_stat {
                out.push_str("   <mesh_stat edges_fixed=\"0\" degenerate_facets=\"0\" facets_removed=\"0\" facets_reversed=\"0\" backwards_edges=\"0\"/>\n");
            }
            out.push_str("  </part>\n");
        }
        out.push_str(" </object>\n");
    }
    if layout.plates {
        let mut identify = 1000;
        for (k, plate) in project.plates.iter().enumerate() {
            out.push_str(" <plate>\n");
            config_meta(&mut out, "  ", "plater_id", &(k + 1).to_string());
            let mut name = plate.name.clone();
            for _ in 1..layout.plate_name_escapes {
                name = esc_text(&name);
            }
            config_meta(&mut out, "  ", "plater_name", &name);
            config_meta(&mut out, "  ", "locked", "false");
            for n in all.iter().filter(|n| n.plate == k + 1) {
                out.push_str("  <model_instance>\n");
                config_meta(&mut out, "   ", "object_id", &n.id.to_string());
                config_meta(&mut out, "   ", "instance_id", "0");
                config_meta(&mut out, "   ", "identify_id", &identify.to_string());
                out.push_str("  </model_instance>\n");
                identify += 1;
            }
            out.push_str(" </plate>\n");
        }
    }
    out.push_str("</config>\n");
    out
}

/// Orca's custom G-code, which it keeps for each plate: a pause at each of a
/// plate's heights.
fn pauses(project: &Project) -> Option<String> {
    if project.plates.iter().all(|p| p.pauses.is_empty()) {
        return None;
    }
    let mut out =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<custom_gcodes_per_layer>\n");
    for (k, plate) in project.plates.iter().enumerate() {
        if plate.pauses.is_empty() {
            continue;
        }
        writeln!(out, " <plate>\n  <plate_info id=\"{}\"/>", k + 1).unwrap();
        for z in &plate.pauses {
            // Type 1 is a pause. Orca reads every attribute here, and fails
            // on one that's missing.
            writeln!(
                out,
                "  <layer top_z=\"{:.4}\" type=\"1\" extruder=\"1\" color=\"\" extra=\"\" gcode=\"\"/>",
                z + PAUSE_OVER
            )
            .unwrap();
        }
        out.push_str("  <mode value=\"MultiExtruder\"/>\n </plate>\n");
    }
    out.push_str("</custom_gcodes_per_layer>\n");
    Some(out)
}

fn relationships(targets: &[&str]) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"{RELATIONSHIPS}\">\n"
    );
    for (i, target) in targets.iter().enumerate() {
        writeln!(
            out,
            " <Relationship Target=\"/{target}\" Id=\"rel-{}\" Type=\"{MODEL_TYPE}\"/>",
            i + 1
        )
        .unwrap();
    }
    out + "</Relationships>\n"
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>
"#;

const SLICE_INFO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<config>
  <header>
    <header_item key="X-BBL-Client-Type" value="slicer"/>
    <header_item key="X-BBL-Client-Version" value="02.08.01.55"/>
    <header_item key="OrcaSlicer-Version" value="2.6.0-dev"/>
  </header>
</config>
"#;

/// The project as the bytes of a `.3mf`.
pub fn write(project: &Project, layout: &Layout) -> Result<Vec<u8>, Error> {
    check(project)?;
    let all = number(project, layout);
    let mut files: Vec<(String, String)> = Vec::new();
    if layout.content_types {
        files.push(("[Content_Types].xml".into(), CONTENT_TYPES.into()));
    }
    files.push(("_rels/.rels".into(), relationships(&["3D/3dmodel.model"])));
    files.push(("3D/3dmodel.model".into(), root_model(project, layout, &all)));
    // The files of meshes: one for each object that's the first to use any.
    let own = |n: &Numbered| {
        let first = n.parts.iter().find(|mesh| mesh.first)?;
        first.path.clone()
    };
    let paths: Vec<String> = all.iter().filter_map(own).collect();
    if !paths.is_empty() {
        let targets: Vec<&str> = paths.iter().map(String::as_str).collect();
        files.push((
            "3D/_rels/3dmodel.model.rels".into(),
            relationships(&targets),
        ));
        for n in &all {
            if let Some(path) = own(n) {
                files.push((path, mesh_model(n, layout)));
            }
        }
    }
    if layout.model_settings {
        files.push((
            "Metadata/model_settings.config".into(),
            model_settings(project, layout, &all),
        ));
    }
    if let Some(xml) = pauses(project) {
        files.push(("Metadata/custom_gcode_per_layer.xml".into(), xml));
    }
    if layout.slice_info {
        files.push(("Metadata/slice_info.config".into(), SLICE_INFO.into()));
    }
    if layout.filament_sequence {
        let plates: Vec<String> = (1..=project.plates.len())
            .map(|k| {
                format!(
                    "\"plate_{k}\": {{\"nozzle_sequence\": [], \"optimal_assignment\": [], \"sequence\": []}}"
                )
            })
            .collect();
        files.push((
            "Metadata/filament_sequence.json".into(),
            format!("{{{}}}", plates.join(", ")),
        ));
    }

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // No time of writing: there's no clock to read in a browser, and the same
    // project comes out as the same bytes.
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    for (name, text) in files {
        zip.start_file(name, options)?;
        zip.write_all(text.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transforms() {
        let t = Transform::quarter_turn(1.0, 2.0, 3.0);
        assert_eq!(t.to_3mf(), "0 1 0 -1 0 0 0 0 1 1 2 3");
        assert_eq!(t.to_rows(), "0 -1 0 1 1 0 0 2 0 0 1 3 0 0 0 1");
        // A bar along x, turned: its middle goes up y.
        let bar = Mesh::cuboid([16.0, 4.0, 2.0]);
        assert_eq!(bar.center(), [8.0, 2.0, 1.0]);
        assert_eq!(
            t.after_move(bar.center()).to_3mf(),
            "0 1 0 -1 0 0 0 0 1 -1 10 4"
        );
    }

    #[test]
    fn escapes() {
        assert_eq!(esc_twice("a & \"b\"\nc"), "a &amp;amp; \"b\"\nc");
    }

    #[test]
    fn plates_in_rows() {
        let bed = [270.0, 270.0];
        assert_eq!(plate_origin(bed, 1, 0), (0.0, 0.0));
        assert_eq!(plate_origin(bed, 3, 1), (324.0, 0.0));
        assert_eq!(plate_origin(bed, 3, 2), (0.0, -324.0));
    }

    #[test]
    fn misplaced() {
        let mut part = Part {
            name: "p".into(),
            mesh: Mesh::cuboid([1.0, 1.0, 1.0]),
            transform: Transform::IDENTITY,
            filament: 1,
            settings: vec![set(key::BRIM_TYPE, "no_brim")],
        };
        let project = |part: Part| Project {
            bed: [270.0, 270.0],
            settings: vec![],
            plates: vec![Plate {
                name: String::new(),
                objects: vec![Object {
                    name: "o".into(),
                    parts: vec![part],
                    transform: Transform::IDENTITY,
                    settings: vec![],
                }],
                pauses: vec![],
            }],
        };
        assert!(write(&project(part.clone()), &Layout::default()).is_err());
        part.settings = vec![set(key::WALL_LOOPS, "3")];
        assert!(write(&project(part), &Layout::default()).is_ok());
    }

    /// The keys in one of `PrintConfig.hpp`'s classes.
    fn class_keys(header: &str, class: &str) -> Vec<String> {
        let start = header
            .find(&format!("PRINT_CONFIG_CLASS_DEFINE(\n    {class},"))
            .unwrap_or_else(|| panic!("no {class}"));
        let block = &header[start..];
        let block = &block[..block.find("\n)").unwrap()];
        block
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                let rest = line.strip_prefix("((ConfigOption")?;
                let name = rest.split(',').nth(1)?.trim();
                Some(name.trim_end_matches(')').trim().to_string())
            })
            .collect()
    }

    /// Each key's level and variants are what Orca's source says: the rule
    /// the real writer's keys would be generated or checked by.
    #[test]
    fn keys_match_orca() {
        let Ok(source) = std::env::var("ORCA_SOURCE") else {
            eprintln!("no $ORCA_SOURCE: skipped");
            return;
        };
        let read = |path: &str| std::fs::read_to_string(format!("{source}/{path}")).unwrap();
        let header = read("src/libslic3r/PrintConfig.hpp");
        let object = class_keys(&header, "PrintObjectConfig");
        let region = class_keys(&header, "PrintRegionConfig");
        assert!(object.len() > 50 && region.len() > 50);
        let cpp = read("src/libslic3r/PrintConfig.cpp");
        let start = cpp.find("print_options_with_variant = {").unwrap();
        let variants = &cpp[start..start + cpp[start..].find("};").unwrap()];
        for key in key::ALL {
            let name = key.name.to_string();
            let level = if region.contains(&name) {
                Level::Part
            } else if object.contains(&name) {
                Level::Object
            } else {
                Level::Project
            };
            assert_eq!(key.level, level, "{name}");
            assert_eq!(
                key.per_variant,
                variants.contains(&format!("\"{name}\"")),
                "{name}"
            );
        }
    }
}
