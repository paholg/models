//! An OrcaSlicer project, written from scratch: a zip of XML, in memory.
//!
//! What Orca needs of each member is from its reader, `_BBS_3MF_Importer` in
//! `src/libslic3r/Format/bbs_3mf.cpp`, and from opening and slicing what
//! spike/orca-3mf wrote, which has what each thing here was found by.
//!
//! The project is a "published" one: it applies the settings it lists over
//! whatever presets Orca has selected, and carries no presets of its own.
//!
//! What Orca can't do without:
//!
//! * `_rels/.rels`, naming the root model, and the root model.
//! * `OrcaSlicer` in the root model's metadata, or an `Application` that
//!   starts `OrcaSlicer-` or `BambuStudio-`: without one its command line
//!   lays the objects out again, all on one plate. One newer than the Orca
//!   reading it is refused.
//! * `Metadata/model_settings.config`, for anything but bare geometry: names,
//!   filaments, settings and plates are all there. Its `<part>`s match meshes
//!   by id, and its `<plate>`s objects by id.
//! * An id of its own for every mesh in the project.
//! * Meshes about their own middles, once two parts share one.
//!
//! It reads no thumbnails and no UUIDs, and nothing of `slice_info.config`
//! that a project not yet sliced has.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};
use std::sync::Arc;

use glam::{DAffine3, DVec3};
use zip::write::SimpleFileOptions;

use crate::{Mesh, OrcaSettings, SurfacePattern, WallGenerator, WallSequence};

const CORE: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";
const PRODUCTION: &str = "http://schemas.microsoft.com/3dmanufacturing/production/2015/06";
const MODEL_TYPE: &str = "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// Who it's as if written by: a Bambu Studio that Orca takes plates from, and
/// an Orca no newer than any that will read it, which refuses one that is.
const APPLICATION: &str = "BambuStudio-02.08.01.55";
const ORCA_VERSION: &str = "2.5.0";

/// How far over a pause's height to name its layer: half the thinnest layer.
/// Orca gives a pause to the layer whose top is nearest, and runs it before
/// that layer.
const PAUSE_OVER: f64 = 0.04;

/// How Orca spaces its plates: a fifth of the bed apart.
const PLATE_STRIDE: f64 = 1.2;

/// Where Orca keeps a setting, which is the narrowest thing that can have a
/// value of its own. From `PrintConfig.hpp`: a key of `PrintRegionConfig` is
/// a part's, one of `PrintObjectConfig` an object's, and any other the
/// project's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Part,
    Object,
    Project,
}

/// A setting and its value, as Orca writes it in a preset: `0.2`,
/// `monotonic`, `1`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Setting {
    pub name: &'static str,
    pub level: Level,
    /// In `print_options_with_variant` of `PrintConfig.cpp`: a list with a
    /// value for each extruder variant, published as `name#N` for each.
    pub per_variant: bool,
    pub value: String,
}

impl OrcaSettings {
    /// Those that are set, as Orca has them. Not the pauses, which are a
    /// plate's.
    pub(crate) fn listed(&self) -> Vec<Setting> {
        let pattern = |pattern: SurfacePattern| match pattern {
            SurfacePattern::Concentric => "concentric",
            SurfacePattern::Monotonic => "monotonic",
            SurfacePattern::MonotonicLine => "monotonicline",
            SurfacePattern::OctagramSpiral => "octagramspiral",
            SurfacePattern::ArchimedeanChords => "archimedeanchords",
            SurfacePattern::HilbertCurve => "hilbertcurve",
        };
        let walls = |walls: WallGenerator| match walls {
            WallGenerator::Classic => "classic",
            WallGenerator::Arachne => "arachne",
        };
        let mut all = Vec::new();
        let mut set = |name, level, value: Option<String>| {
            if let Some(value) = value {
                all.push(Setting {
                    name,
                    level,
                    per_variant: false,
                    value,
                });
            }
        };
        let number = |v: f64| v.to_string();
        let on = |v: bool| if v { "1" } else { "0" }.to_string();
        set("layer_height", Level::Object, self.layer_height.map(number));
        set(
            "initial_layer_print_height",
            Level::Project,
            self.initial_layer_print_height.map(number),
        );
        set(
            "bottom_surface_pattern",
            Level::Part,
            self.bottom_surface_pattern.map(|p| pattern(p).into()),
        );
        set(
            "top_surface_pattern",
            Level::Part,
            self.top_surface_pattern.map(|p| pattern(p).into()),
        );
        set(
            "wall_generator",
            Level::Object,
            self.wall_generator.map(|w| walls(w).into()),
        );
        set(
            "wall_sequence",
            Level::Part,
            self.wall_sequence.map(|order| {
                match order {
                    WallSequence::InnerOuter => "inner wall/outer wall",
                    WallSequence::OuterInner => "outer wall/inner wall",
                    WallSequence::InnerOuterInner => "inner-outer-inner wall",
                }
                .into()
            }),
        );
        set(
            "solid_infill_direction",
            Level::Part,
            self.solid_infill_direction.map(number),
        );
        set(
            "bottom_layer_direction",
            Level::Part,
            self.bottom_layer_direction.map(number),
        );
        set(
            "top_layer_direction",
            Level::Part,
            self.top_layer_direction.map(number),
        );
        set(
            "align_infill_direction_to_model",
            Level::Part,
            self.align_infill_direction_to_model.map(on),
        );
        set(
            "reduce_infill_retraction",
            Level::Project,
            self.reduce_infill_retraction.map(on),
        );
        set(
            "outer_wall_line_width",
            Level::Part,
            self.outer_wall_line_width.map(number),
        );
        set(
            "elefant_foot_compensation",
            Level::Object,
            self.elefant_foot_compensation.map(number),
        );
        set("thick_bridges", Level::Object, self.thick_bridges.map(on));
        set(
            "thick_internal_bridges",
            Level::Object,
            self.thick_internal_bridges.map(on),
        );
        all
    }
}

/// One piece of an object: a volume, in Orca's code.
#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub name: String,
    /// In its object. One mesh may be many parts': it's written once.
    pub mesh: Arc<Mesh>,
    /// The filament it prints in, from 1.
    pub filament: u32,
    /// Settings of `Level::Part` only.
    pub settings: Vec<Setting>,
}

/// What Orca lists as one object: parts that print as one.
#[derive(Clone, Debug)]
pub(crate) struct Object {
    pub name: String,
    pub parts: Vec<Part>,
    /// Where it goes on its plate, from the plate's front left corner.
    pub at: DAffine3,
    /// Settings of `Level::Object`, or of `Level::Part` for every part.
    pub settings: Vec<Setting>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Plate {
    pub name: String,
    pub objects: Vec<Object>,
    /// Heights to pause at.
    pub pauses: Vec<f64>,
}

#[derive(Clone, Debug)]
pub(crate) struct Project {
    /// The printer's bed, which sets how far apart Orca lays its plates out.
    pub bed: [f64; 2],
    /// How many extruder variants a setting kept for each is published for.
    pub variants: u8,
    /// Settings of any level, applied over the selected presets.
    pub settings: Vec<Setting>,
    pub plates: Vec<Plate>,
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

/// What Orca unescapes once more than XML does, the model's `<metadata>` and
/// a plate's name: `&` goes in as `&amp;amp;`. Its second pass knows only
/// `&amp;`, `&lt;` and `&gt;`, so a quote escaped twice would stay `&quot;`.
fn esc_twice(text: &str) -> String {
    esc_text(&esc_text(text))
}

/// As 3MF has a transform: where the x axis goes, then y, then z, then the
/// origin.
fn transform(at: &DAffine3) -> String {
    let m = at.matrix3;
    [m.x_axis, m.y_axis, m.z_axis, at.translation]
        .iter()
        .flat_map(|v| v.to_array())
        // Plus nothing, for a turn's -0 to be 0.
        .map(|v| (v + 0.0).to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The middle of the box round a mesh.
fn middle(mesh: &Mesh) -> DVec3 {
    let low = mesh.points.iter().copied().reduce(DVec3::min);
    let high = mesh.points.iter().copied().reduce(DVec3::max);
    low.zip(high).map_or(DVec3::ZERO, |(l, h)| (l + h) / 2.0)
}

/// An object and its ids. Every id of a project is its own: each object's
/// meshes take theirs, then the object.
struct Numbered<'a> {
    plate: usize,
    object: &'a Object,
    id: u32,
    /// Each part's mesh's id, and whether this part is the one to write it.
    meshes: Vec<(u32, bool)>,
}

fn number(project: &Project) -> Vec<Numbered<'_>> {
    let mut next = 1;
    let mut all = Vec::new();
    let mut seen: Vec<(&Arc<Mesh>, u32)> = Vec::new();
    for (plate, on_it) in project.plates.iter().enumerate() {
        for object in &on_it.objects {
            let mut meshes = Vec::new();
            for part in &object.parts {
                match seen.iter().find(|(mesh, _)| Arc::ptr_eq(mesh, &part.mesh)) {
                    Some(&(_, id)) => meshes.push((id, false)),
                    None => {
                        seen.push((&part.mesh, next));
                        meshes.push((next, true));
                        next += 1;
                    }
                }
            }
            all.push(Numbered {
                plate,
                object,
                id: next,
                meshes,
            });
            next += 1;
        }
    }
    all
}

/// Where each plate's front left corner is: Orca lays plates out in rows, as
/// near square as they go, the first at the origin and the rows going down.
fn plate_origin(bed: [f64; 2], plates: usize, index: usize) -> DVec3 {
    let cols = (plates as f64).sqrt().ceil().max(1.0) as usize;
    DVec3::new(
        (index % cols) as f64 * bed[0] * PLATE_STRIDE,
        -((index / cols) as f64) * bed[1] * PLATE_STRIDE,
        0.0,
    )
}

/// A setting where Orca keeps none of its kind.
fn check(project: &Project) -> Result<(), String> {
    let misplaced = |setting: &Setting, on: &str, name: &str| {
        format!("Orca keeps no {} for {on} ({name})", setting.name)
    };
    for object in project.plates.iter().flat_map(|plate| &plate.objects) {
        if let Some(s) = object.settings.iter().find(|s| s.level > Level::Object) {
            return Err(misplaced(s, "an object", &object.name));
        }
        for part in &object.parts {
            if let Some(s) = part.settings.iter().find(|s| s.level > Level::Part) {
                return Err(misplaced(s, "a part", &part.name));
            }
        }
    }
    Ok(())
}

/// A mesh, about its own middle: Orca puts a part of a mesh it has read
/// already where the first would go, unless the mesh is.
fn mesh_xml(out: &mut String, id: u32, mesh: &Mesh) {
    writeln!(out, "  <object id=\"{id}\" type=\"model\">").unwrap();
    out.push_str("   <mesh>\n    <vertices>\n");
    let middle = middle(mesh);
    for point in &mesh.points {
        let [x, y, z] = (*point - middle).as_vec3().to_array();
        writeln!(out, "     <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>").unwrap();
    }
    out.push_str("    </vertices>\n    <triangles>\n");
    for [a, b, c] in &mesh.triangles {
        writeln!(out, "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>").unwrap();
    }
    out.push_str("    </triangles>\n   </mesh>\n  </object>\n");
}

/// The settings a published project applies, as its two lists: the keys, and
/// the values as a preset has them. One kept per extruder variant is a key
/// for each, and a value repeated for each.
fn published(settings: &[Setting], variants: u8) -> (String, String) {
    let mut keys = Vec::new();
    let mut config = Vec::new();
    for s in settings {
        if s.per_variant {
            keys.extend((0..variants).map(|i| format!("\"{}#{i}\"", s.name)));
            let values = vec![s.value.as_str(); variants.into()].join(",");
            config.push(format!("{} = {values}", s.name));
        } else {
            keys.push(format!("\"{}\"", s.name));
            config.push(format!("{} = {}", s.name, s.value));
        }
    }
    // Orca's GUI takes only the geometry of a published project with no
    // settings at all, and then no plates or their names either: so one it
    // doesn't list, and won't apply.
    if settings.is_empty() {
        config.push("layer_height = 0.2".into());
    }
    (format!("[{}]", keys.join(", ")), config.join("\n"))
}

fn root_model(project: &Project, all: &[Numbered]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    writeln!(
        out,
        "<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"{CORE}\" xmlns:p=\"{PRODUCTION}\" requiredextensions=\"p\">"
    )
    .unwrap();
    let (keys, config) = published(&project.settings, project.variants);
    for (name, value) in [
        ("Application", APPLICATION),
        ("OrcaSlicer", ORCA_VERSION),
        ("BambuStudio:3mfVersion", "1"),
        ("orca_published", "1"),
        ("orca_published_keys", &keys),
        ("orca_published_config", &config),
    ] {
        let value = esc_twice(value);
        writeln!(out, " <metadata name=\"{name}\">{value}</metadata>").unwrap();
    }
    out.push_str(" <resources>\n");
    for n in all {
        for (&(id, first), part) in n.meshes.iter().zip(&n.object.parts) {
            if first {
                mesh_xml(&mut out, id, &part.mesh);
            }
        }
        writeln!(out, "  <object id=\"{}\" type=\"model\">", n.id).unwrap();
        out.push_str("   <components>\n");
        for (&(id, _), part) in n.meshes.iter().zip(&n.object.parts) {
            // Back from about its middle.
            let at = DAffine3::from_translation(middle(&part.mesh));
            let at = transform(&at);
            writeln!(out, "    <component objectid=\"{id}\" transform=\"{at}\"/>").unwrap();
        }
        out.push_str("   </components>\n  </object>\n");
    }
    out.push_str(" </resources>\n <build>\n");
    for n in all {
        let origin = plate_origin(project.bed, project.plates.len(), n.plate);
        let at = transform(&(DAffine3::from_translation(origin) * n.object.at));
        let id = n.id;
        writeln!(
            out,
            "  <item objectid=\"{id}\" transform=\"{at}\" printable=\"1\"/>"
        )
        .unwrap();
    }
    out.push_str(" </build>\n</model>\n");
    out
}

fn config_meta(out: &mut String, indent: &str, key: &str, value: &str) {
    let (key, value) = (esc(key), esc(value));
    writeln!(out, "{indent}<metadata key=\"{key}\" value=\"{value}\"/>").unwrap();
}

/// Orca's own notes on the model: each object's name, filament and settings,
/// its parts', and what's on each plate.
fn model_settings(project: &Project, all: &[Numbered]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n");
    for n in all {
        writeln!(out, " <object id=\"{}\" auto_drop=\"1\">", n.id).unwrap();
        config_meta(&mut out, "  ", "name", &n.object.name);
        // Orca drops the filament of an object's only part, for the object's
        // own.
        let first = n.object.parts.first().map_or(1, |p| p.filament);
        config_meta(&mut out, "  ", "extruder", &first.to_string());
        for s in &n.object.settings {
            config_meta(&mut out, "  ", s.name, &s.value);
        }
        for (&(id, _), part) in n.meshes.iter().zip(&n.object.parts) {
            writeln!(out, "  <part id=\"{id}\" subtype=\"normal_part\">").unwrap();
            config_meta(&mut out, "   ", "name", &part.name);
            config_meta(&mut out, "   ", "extruder", &part.filament.to_string());
            for s in &part.settings {
                config_meta(&mut out, "   ", s.name, &s.value);
            }
            out.push_str("  </part>\n");
        }
        out.push_str(" </object>\n");
    }
    let mut identify = 1000;
    for (k, plate) in project.plates.iter().enumerate() {
        out.push_str(" <plate>\n");
        config_meta(&mut out, "  ", "plater_id", &(k + 1).to_string());
        // Once here, and once more as any attribute is.
        config_meta(&mut out, "  ", "plater_name", &esc_text(&plate.name));
        config_meta(&mut out, "  ", "locked", "false");
        for n in all.iter().filter(|n| n.plate == k) {
            out.push_str("  <model_instance>\n");
            config_meta(&mut out, "   ", "object_id", &n.id.to_string());
            config_meta(&mut out, "   ", "instance_id", "0");
            config_meta(&mut out, "   ", "identify_id", &identify.to_string());
            out.push_str("  </model_instance>\n");
            identify += 1;
        }
        out.push_str(" </plate>\n");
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
            let top = z + PAUSE_OVER;
            writeln!(
                out,
                "  <layer top_z=\"{top:.4}\" type=\"1\" extruder=\"1\" color=\"\" extra=\"\" gcode=\"\"/>"
            )
            .unwrap();
        }
        out.push_str("  <mode value=\"MultiExtruder\"/>\n </plate>\n");
    }
    out.push_str("</custom_gcodes_per_layer>\n");
    Some(out)
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
 <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
 <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>
"#;

/// The project as the bytes of a `.3mf`.
pub(crate) fn write(project: &Project) -> Result<Vec<u8>, String> {
    check(project)?;
    let all = number(project);
    let relationships = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"{RELATIONSHIPS}\">\n <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel-1\" Type=\"{MODEL_TYPE}\"/>\n</Relationships>\n"
    );
    let mut files = vec![
        // Orca doesn't read it, but it isn't a 3MF without.
        ("[Content_Types].xml", CONTENT_TYPES.to_string()),
        ("_rels/.rels", relationships),
        ("3D/3dmodel.model", root_model(project, &all)),
        (
            "Metadata/model_settings.config",
            model_settings(project, &all),
        ),
    ];
    if let Some(xml) = pauses(project) {
        files.push(("Metadata/custom_gcode_per_layer.xml", xml));
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // No time of writing: there's no clock to read in a browser, and the
    // same project comes out as the same bytes.
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let zipped = |e: &dyn std::fmt::Display| format!("zipping it: {e}");
    for (name, text) in files {
        zip.start_file(name, options).map_err(|e| zipped(&e))?;
        zip.write_all(text.as_bytes()).map_err(|e| zipped(&e))?;
    }
    let done = zip.finish().map_err(|e| zipped(&e))?;
    Ok(done.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings in one of Orca's config classes.
    fn class_keys(header: &str, class: &str) -> Vec<String> {
        let start = header
            .find(&format!("PRINT_CONFIG_CLASS_DEFINE(\n    {class},"))
            .unwrap_or_else(|| panic!("no {class}"));
        let block = &header[start..];
        let block = &block[..block.find("\n)").unwrap()];
        block
            .lines()
            .filter_map(|line| {
                let rest = line.trim().strip_prefix("((ConfigOption")?;
                let name = rest.split(',').nth(1)?.trim();
                Some(name.trim_end_matches(')').trim().to_string())
            })
            .collect()
    }

    /// Every setting there is, set.
    fn every() -> Vec<Setting> {
        let all = OrcaSettings::builder()
            .layer_height(0.08)
            .initial_layer_print_height(0.2)
            .bottom_surface_pattern(SurfacePattern::Monotonic)
            .top_surface_pattern(SurfacePattern::MonotonicLine)
            .wall_generator(WallGenerator::Arachne)
            .wall_sequence(WallSequence::OuterInner)
            .solid_infill_direction(122.0054)
            .bottom_layer_direction(90.0)
            .top_layer_direction(45.0)
            .align_infill_direction_to_model(true)
            .reduce_infill_retraction(false)
            .outer_wall_line_width(0.45)
            .elefant_foot_compensation(0.15)
            .thick_bridges(false)
            .thick_internal_bridges(false)
            .build()
            .listed();
        // One for each field but the pauses: a new one is to be listed, and
        // set here.
        let OrcaSettings {
            layer_height: _,
            initial_layer_print_height: _,
            bottom_surface_pattern: _,
            top_surface_pattern: _,
            wall_generator: _,
            wall_sequence: _,
            solid_infill_direction: _,
            bottom_layer_direction: _,
            top_layer_direction: _,
            align_infill_direction_to_model: _,
            reduce_infill_retraction: _,
            outer_wall_line_width: _,
            elefant_foot_compensation: _,
            thick_bridges: _,
            thick_internal_bridges: _,
            pauses: _,
        } = OrcaSettings::default();
        assert_eq!(all.len(), 15);
        all
    }

    #[test]
    fn settings_are_as_a_preset_has_them() {
        let values: Vec<(&str, String)> = every().into_iter().map(|s| (s.name, s.value)).collect();
        let expect = [
            ("layer_height", "0.08"),
            ("initial_layer_print_height", "0.2"),
            ("bottom_surface_pattern", "monotonic"),
            ("top_surface_pattern", "monotonicline"),
            ("wall_generator", "arachne"),
            ("wall_sequence", "outer wall/inner wall"),
            ("solid_infill_direction", "122.0054"),
            ("bottom_layer_direction", "90"),
            ("top_layer_direction", "45"),
            ("align_infill_direction_to_model", "1"),
            ("reduce_infill_retraction", "0"),
            ("outer_wall_line_width", "0.45"),
            ("elefant_foot_compensation", "0.15"),
            ("thick_bridges", "0"),
            ("thick_internal_bridges", "0"),
        ];
        let expect: Vec<(&str, String)> = expect.map(|(k, v)| (k, v.to_string())).to_vec();
        assert_eq!(values, expect);
    }

    /// Each setting's level and variants are what Orca's source says.
    #[test]
    fn settings_are_kept_where_orca_keeps_them() {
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
        for setting in every() {
            let name = setting.name.to_string();
            let level = if region.contains(&name) {
                Level::Part
            } else if object.contains(&name) {
                Level::Object
            } else {
                Level::Project
            };
            assert_eq!(setting.level, level, "{name}");
            let per_variant = variants.contains(&format!("\"{name}\""));
            assert_eq!(setting.per_variant, per_variant, "{name}");
        }
    }

    #[test]
    fn text_is_escaped_as_orca_reads_it() {
        assert_eq!(esc_twice("a & <b>"), "a &amp;amp; &amp;lt;b&amp;gt;");
        assert_eq!(esc("\"a\"\n&"), "&quot;a&quot;&#10;&amp;");
        let turned = DAffine3::from_mat3_translation(
            glam::DMat3::from_cols(DVec3::Y, -DVec3::X, DVec3::Z),
            DVec3::new(1.5, 2.0, 0.0),
        );
        assert_eq!(transform(&turned), "0 1 0 -1 0 0 0 0 1 1.5 2 0");
    }

    #[test]
    fn a_shared_mesh_is_written_once_and_every_id_is_its_own() {
        let mesh = Arc::new(Mesh {
            points: vec![DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::Z],
            triangles: vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]],
        });
        let object = |name: &str| Object {
            name: name.into(),
            parts: vec![Part {
                name: format!("{name} part"),
                mesh: mesh.clone(),
                filament: 2,
                settings: Vec::new(),
            }],
            at: DAffine3::IDENTITY,
            settings: Vec::new(),
        };
        let plate = |name: &str| Plate {
            name: name.into(),
            objects: vec![object(name)],
            pauses: vec![1.0],
        };
        let project = Project {
            bed: [270.0, 270.0],
            variants: 8,
            settings: Vec::new(),
            plates: vec![plate("a"), plate("b & c")],
        };
        let all = number(&project);
        let ids: Vec<(u32, &[(u32, bool)])> = all.iter().map(|n| (n.id, &n.meshes[..])).collect();
        assert_eq!(ids, [(2, &[(1, true)][..]), (3, &[(1, false)][..])]);
        let model = root_model(&project, &all);
        assert_eq!(model.matches("<mesh>").count(), 1);
        // The second plate is a bed and a fifth along.
        assert!(model.contains("objectid=\"3\" transform=\"1 0 0 0 1 0 0 0 1 324 0 0\""));
        let settings = model_settings(&project, &all);
        assert!(settings.contains("key=\"plater_name\" value=\"b &amp;amp; c\""));
        assert!(pauses(&project).unwrap().contains("top_z=\"1.0400\""));
        assert!(write(&project).unwrap().starts_with(b"PK"));
    }
}
