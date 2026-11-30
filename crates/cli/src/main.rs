//! The command line's front-end to `generator`: it knows the printer here,
//! and where files go.
//!
//!     cargo run -- generate card-box --set stack=50
//!
//! Each command prints for a person, or with `--output json` for a program:
//! `nix/f.sh` is one.
//!
//! For completions, in bash: `source <(COMPLETE=bash models)`. They're asked
//! of this program as they're wanted, so they know the projects.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use anyhow::Context;
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum, ValueHint};
use clap_complete::engine::{ArgValueCandidates, CompletionCandidate};
use clap_complete::env::CompleteEnv;
use generator::{
    Error, Generated, Kind, Outputs, PROJECTS, Printer, Progress, Project, Request, Tuning,
    generate,
};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::{Map, Value, json};

/// Generate the models here.
#[derive(Parser)]
#[command(name = "models", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// How to print what's found: what's written to stderr is as it is.
    #[arg(long, global = true, value_enum, default_value = "text")]
    output: Output,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Output {
    /// For a person.
    Text,
    /// For a program: one JSON value.
    Json,
}

#[derive(Subcommand)]
enum Command {
    /// List the projects.
    List,
    /// Print a project's parameters, as a JSON Schema.
    Params {
        /// Its name: `list` has them.
        #[arg(value_parser = project, add = ArgValueCandidates::new(projects))]
        project: &'static dyn Project,
    },
    /// List what a project makes of its parameters, its objects and views,
    /// and what it wants set by hand: without drawing any.
    Design(Designed),
    /// Draw a project, and write what's wanted of it.
    Generate(Generate),
}

/// A project, and what to make it of.
#[derive(Args)]
struct Designed {
    /// Its name: `list` has them.
    #[arg(value_parser = project, add = ArgValueCandidates::new(projects))]
    project: &'static dyn Project,

    /// The project's parameters, as JSON: what's left out is its default.
    #[arg(short, long, value_name = "JSON", value_parser = json)]
    params: Option<Value>,

    /// A file of them.
    #[arg(
        short = 'f',
        long,
        value_name = "FILE",
        value_hint = ValueHint::FilePath,
        conflicts_with = "params"
    )]
    params_file: Option<PathBuf>,

    /// One parameter, over those: `stack=50`, or `magnets.cover=0.5`.
    #[arg(short, long = "set", value_name = "NAME=VALUE", value_parser = setting)]
    set: Vec<(String, Value)>,

    #[command(flatten)]
    printer: PrinterArgs,
}

#[derive(Args)]
struct Generate {
    #[command(flatten)]
    designed: Designed,

    /// The objects and views to draw: all of them, if none. A view takes
    /// the objects it uses with it.
    names: Vec<String>,

    /// What to write.
    #[arg(short, long, value_enum, value_delimiter = ',', default_value = "step")]
    want: Vec<Want>,

    /// Where to write it, in a folder of the project's name.
    #[arg(short, long, default_value = "gen", value_hint = ValueHint::DirPath)]
    out: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Want {
    /// A STEP file of each object and view.
    Step,
    /// A slicer project of each object, and one of the plates.
    Orca,
    /// Each object's sharp edges and slivers.
    Audit,
    /// How each view's pieces fit each other: gaps and overlaps.
    Fits,
    /// How each piece prints: what's on the bed, and what overhangs.
    Printing,
}

/// The printer here, a Snapmaker U1, unless told otherwise.
#[derive(Args)]
#[command(next_help_heading = "Printer")]
struct PrinterArgs {
    /// How many filaments it prints at once.
    #[arg(long, default_value_t = 4)]
    toolheads: u8,

    /// What it can print: x, y and z.
    #[arg(
        long,
        value_names = ["X", "Y", "Z"],
        num_args = 3,
        default_values_t = [270.0, 270.0, 270.0]
    )]
    bed: Vec<f64>,

    /// Its nozzles' diameter.
    #[arg(long, default_value_t = 0.4)]
    nozzle: f64,

    /// How many extruder variants its slicer keeps a setting for.
    #[arg(long, default_value_t = 8)]
    variants: u8,
}

fn project(name: &str) -> Result<&'static dyn Project, String> {
    PROJECTS
        .iter()
        .copied()
        .find(|p| p.name() == name)
        .ok_or_else(|| {
            let names: Vec<&str> = PROJECTS.iter().map(|p| p.name()).collect();
            format!("no such project: there's {}", names.join(", "))
        })
}

fn projects() -> Vec<CompletionCandidate> {
    PROJECTS
        .iter()
        .map(|p| CompletionCandidate::new(p.name()).help(Some(p.description().into())))
        .collect()
}

fn json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

/// `name=value`: the value as JSON, or as it is if it isn't any.
fn setting(text: &str) -> Result<(String, Value), String> {
    let (name, value) = text.split_once('=').ok_or("expected NAME=VALUE")?;
    let value = serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.into()));
    Ok((name.to_string(), value))
}

/// Sets `a.b.c` in parameters, making the objects on the way.
fn set(params: &mut Value, name: &str, value: Value) -> anyhow::Result<()> {
    let mut at = params;
    let mut parts = name.split('.').peekable();
    while let Some(part) = parts.next() {
        if at.is_null() {
            *at = Value::Object(Map::new());
        }
        let object = at
            .as_object_mut()
            .with_context(|| format!("--set {name}: {part} is in what isn't an object"))?;
        if parts.peek().is_none() {
            object.insert(part.to_string(), value);
            return Ok(());
        }
        at = object.entry(part).or_insert(Value::Null);
    }
    Ok(())
}

/// What was asked for is wrong: says so as of any bad argument to the
/// command named.
fn refuse(command: &str, error: impl std::fmt::Display) -> ! {
    let mut cli = Cli::command();
    cli.build();
    cli.find_subcommand_mut(command)
        .expect("a command of ours")
        .error(clap::error::ErrorKind::ValueValidation, error)
        .exit()
}

fn tuning(tuning: &[Tuning]) -> Value {
    let all = tuning
        .iter()
        .map(|t| json!({"name": t.name, "value": t.value, "why": t.why}));
    all.collect()
}

fn print_tuning(tuning: &[Tuning]) {
    if !tuning.is_empty() {
        eprintln!("\nTo set by hand:");
        for tuning in tuning {
            eprintln!("  {} = {}\n      {}", tuning.name, tuning.value, tuning.why);
        }
    }
}

fn print_json(value: &Value) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

impl Designed {
    fn params(&self) -> anyhow::Result<Value> {
        let mut params = match (&self.params, &self.params_file) {
            (Some(params), _) => params.clone(),
            (None, Some(path)) => {
                let text = std::fs::read_to_string(path)
                    .with_context(|| format!("reading {}", path.display()))?;
                serde_json::from_str(&text).with_context(|| format!("in {}", path.display()))?
            }
            (None, None) => Value::Null,
        };
        for (name, value) in &self.set {
            set(&mut params, name, value.clone())?;
        }
        Ok(params)
    }

    fn printer(&self) -> Printer {
        Printer {
            toolheads: self.printer.toolheads,
            bed: DVec3::from_slice(&self.printer.bed),
            nozzle: self.printer.nozzle,
            variants: self.printer.variants,
        }
    }

    fn run(&self, output: Output) -> anyhow::Result<()> {
        let design = match self.project.design(&self.params()?, &self.printer()) {
            Ok(design) => design,
            Err(invalid) => refuse("design", invalid),
        };
        // The design's, and each object's: as generating all of it gives.
        let mut by_hand = design.tuning.clone();
        by_hand.extend(design.objects.iter().flat_map(|o| o.tuning.iter().cloned()));
        if output == Output::Json {
            let objects = design
                .objects
                .iter()
                .map(|o| json!({"name": o.name, "description": o.description, "count": o.count}));
            let views = design
                .views
                .iter()
                .map(|v| json!({"name": v.name, "description": v.description, "uses": v.uses}));
            return print_json(&json!({
                "objects": objects.collect::<Value>(),
                "views": views.collect::<Value>(),
                "plates": design.plates,
                "tuning": tuning(&by_hand),
            }));
        }
        let objects = design
            .objects
            .iter()
            .map(|o| ("object", &o.name, &o.description));
        let views = design
            .views
            .iter()
            .map(|v| ("view", &v.name, &v.description));
        let all: Vec<_> = views.chain(objects).collect();
        let width = all.iter().map(|(_, name, _)| name.len()).max().unwrap_or(0);
        for (kind, name, description) in all {
            println!("{kind:6}  {name:width$}  {description}");
        }
        print_tuning(&by_hand);
        Ok(())
    }
}

impl Generate {
    fn run(&self, output: Output) -> anyhow::Result<()> {
        let project = self.designed.project;
        let request = Request {
            project,
            params: self.designed.params()?,
            printer: self.designed.printer(),
            only: (!self.names.is_empty()).then(|| self.names.clone()),
            want: Outputs {
                step: self.want.contains(&Want::Step),
                orca: self.want.contains(&Want::Orca),
                audit: self.want.contains(&Want::Audit),
                fits: self.want.contains(&Want::Fits),
                printing: self.want.contains(&Want::Printing),
            },
        };
        let start = Instant::now();
        let progress = |progress| {
            if let Progress::Drawn { name } = progress {
                eprintln!("{:7.2} s  {name}", start.elapsed().as_secs_f64());
            }
        };
        let generated = match generate(&request, Brepkit::new, &progress) {
            Ok(generated) => generated,
            Err(error @ (Error::Invalid(_) | Error::Unknown(_))) => refuse("generate", error),
            Err(error) => return Err(error.into()),
        };
        let folder = self.out.join(project.name());
        std::fs::create_dir_all(&folder).with_context(|| format!("making {}", folder.display()))?;
        let mut written = Vec::new();
        for file in &generated.files {
            let path = folder.join(&file.name);
            std::fs::write(&path, &file.bytes)
                .with_context(|| format!("writing {}", path.display()))?;
            written.push(path);
        }
        if output == Output::Json {
            return print_json(&self.json(&written, &generated));
        }
        for path in &written {
            println!("{}", path.display());
        }
        if self.want.contains(&Want::Audit) {
            for spot in &generated.spots {
                println!("{} {spot}", spot.object);
            }
            let passed = match generated.skipped {
                0 => String::new(),
                n => format!(", {n} findings passed over"),
            };
            println!("{} spots{passed}", generated.spots.len());
        }
        for fit in &generated.fits {
            let [a, b] = &fit.pieces;
            let DVec3 { x, y, z } = fit.at;
            let how = if fit.overlap {
                "overlap".to_string()
            } else {
                format!("{:.3} mm apart", fit.gap)
            };
            println!(
                "{}: {a} / {b}: {how}, at ({x:.1}, {y:.1}, {z:.1})",
                fit.view
            );
        }
        for printed in &generated.printed {
            println!(
                "{} / {}: {:.0} mm² on the bed, {:.1} mm² overhanging",
                printed.object, printed.piece, printed.bed, printed.overhang
            );
        }
        for warning in &generated.warnings {
            eprintln!("warning: {warning}");
        }
        print_tuning(&generated.tuning);
        Ok(())
    }

    /// All of it, the reports that weren't asked for left out.
    fn json(&self, written: &[PathBuf], generated: &Generated) -> Value {
        let at = |at: DVec3| at.to_array();
        let mut all = json!({
            "files": written,
            "warnings": generated.warnings,
            "tuning": tuning(&generated.tuning),
        });
        if self.want.contains(&Want::Audit) {
            let spots = generated.spots.iter().map(|spot| {
                let findings = spot.findings.iter().map(|found| {
                    let kind = match found.kind {
                        Kind::Sharp => "sharp",
                        Kind::Sliver => "sliver",
                        Kind::Apart => "apart",
                    };
                    json!({
                        "kind": kind,
                        "at": at(found.at),
                        "said": found.said,
                        "low": found.low,
                        "high": found.high,
                    })
                });
                json!({
                    "object": spot.object,
                    "at": at(spot.at),
                    "said": spot.to_string(),
                    "findings": findings.collect::<Value>(),
                })
            });
            all["spots"] = spots.collect();
            all["skipped"] = generated.skipped.into();
        }
        if self.want.contains(&Want::Fits) {
            let fits = generated.fits.iter().map(|fit| {
                json!({
                    "view": fit.view,
                    "pieces": fit.pieces,
                    "gap": fit.gap,
                    "overlap": fit.overlap,
                    "at": at(fit.at),
                })
            });
            all["fits"] = fits.collect();
        }
        if self.want.contains(&Want::Printing) {
            let printed = generated.printed.iter().map(|printed| {
                json!({
                    "object": printed.object,
                    "piece": printed.piece,
                    "bed": printed.bed,
                    "overhang": printed.overhang,
                })
            });
            all["printed"] = printed.collect();
        }
        all
    }
}

fn main() -> ExitCode {
    CompleteEnv::with_factory(Cli::command).complete();
    let cli = Cli::parse();
    let output = cli.output;
    let done = match cli.command {
        Command::List if output == Output::Json => {
            let all = PROJECTS
                .iter()
                .map(|p| json!({"name": p.name(), "description": p.description()}));
            print_json(&all.collect())
        }
        Command::List => {
            let width = PROJECTS.iter().map(|p| p.name().len()).max().unwrap_or(0);
            for project in PROJECTS {
                println!("{:width$}  {}", project.name(), project.description());
            }
            Ok(())
        }
        // A schema is JSON, whoever it's for.
        Command::Params { project } => serde_json::to_string_pretty(&project.params())
            .map(|schema| println!("{schema}"))
            .map_err(Into::into),
        Command::Design(designed) => designed.run(output),
        Command::Generate(generate) => generate.run(output),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
