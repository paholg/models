//! The command line's front-end to `generator`: it knows the printer here,
//! and where files go.
//!
//!     cargo run -- generate card-box --set stack=50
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
use generator::{Error, Outputs, PROJECTS, Printer, Progress, Project, Request, generate};
use glam::DVec3;
use kernel_brepkit::Brepkit;
use serde_json::{Map, Value};

/// Generate the models here.
#[derive(Parser)]
#[command(name = "models", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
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
    /// Draw a project, and write what's wanted of it.
    Generate(Generate),
}

#[derive(Args)]
struct Generate {
    /// Its name: `list` has them.
    #[arg(value_parser = project, add = ArgValueCandidates::new(projects))]
    project: &'static dyn Project,

    /// The objects and views to draw: all of them, if none. A view takes
    /// the objects it uses with it.
    names: Vec<String>,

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

    /// What to write.
    #[arg(short, long, value_enum, value_delimiter = ',', default_value = "step")]
    want: Vec<Want>,

    /// Where to write it, in a folder of the project's name.
    #[arg(short, long, default_value = "gen", value_hint = ValueHint::DirPath)]
    out: PathBuf,

    #[command(flatten)]
    printer: PrinterArgs,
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

impl Generate {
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

    fn run(&self) -> anyhow::Result<()> {
        let request = Request {
            project: self.project,
            params: self.params()?,
            printer: Printer {
                toolheads: self.printer.toolheads,
                bed: DVec3::from_slice(&self.printer.bed),
                nozzle: self.printer.nozzle,
                variants: self.printer.variants,
            },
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
        let generated = match generate(&request, Brepkit::new(), &progress) {
            Ok(generated) => generated,
            // What was asked for is wrong: say so as any bad argument is.
            Err(error @ (Error::Invalid(_) | Error::Unknown(_))) => {
                let mut command = Cli::command();
                command.build();
                let generate = command.find_subcommand_mut("generate");
                generate
                    .expect("this is that command")
                    .error(clap::error::ErrorKind::ValueValidation, error)
                    .exit()
            }
            Err(error) => return Err(error.into()),
        };
        let folder = self.out.join(self.project.name());
        std::fs::create_dir_all(&folder).with_context(|| format!("making {}", folder.display()))?;
        for file in &generated.files {
            let path = folder.join(&file.name);
            std::fs::write(&path, &file.bytes)
                .with_context(|| format!("writing {}", path.display()))?;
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
        if !generated.tuning.is_empty() {
            eprintln!("\nTo set by hand:");
            for tuning in &generated.tuning {
                eprintln!("  {} = {}\n      {}", tuning.name, tuning.value, tuning.why);
            }
        }
        Ok(())
    }
}

fn main() -> ExitCode {
    CompleteEnv::with_factory(Cli::command).complete();
    let done = match Cli::parse().command {
        Command::List => {
            let width = PROJECTS.iter().map(|p| p.name().len()).max().unwrap_or(0);
            for project in PROJECTS {
                println!("{:width$}  {}", project.name(), project.description());
            }
            Ok(())
        }
        Command::Params { project } => serde_json::to_string_pretty(&project.params())
            .map(|schema| println!("{schema}"))
            .map_err(Into::into),
        Command::Generate(generate) => generate.run(),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
