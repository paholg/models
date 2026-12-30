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

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::Instant;

use anyhow::{Context, bail, ensure};
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum, ValueHint};
use clap_complete::engine::{ArgValueCandidates, CompletionCandidate};
use clap_complete::env::CompleteEnv;
use generator::{
    Compared, Draw, DynProject, Error, Generated, Kept, Kind, Look, Outputs, PROJECTS, Printer,
    Progress, Request, Tuning, diff, generate, kept,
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
        project: &'static dyn DynProject,
    },
    /// List what a project makes of its parameters, its objects and views,
    /// and what it wants set by hand: without drawing any.
    Design(Designed),
    /// Draw a project, and write what's wanted of it.
    Generate(Generate),
    /// Write what the working tree's changes since a commit do to each
    /// piece, to tmp/diff/diff.step: green for what they add, red for what
    /// they remove, gray for what stays. Builds that commit's command
    /// line, in tmp/diff/old, to draw what was.
    Diff(Diff),
}

/// A project, and what to make it of.
#[derive(Args)]
struct Designed {
    /// Its name: `list` has them.
    #[arg(value_parser = project, add = ArgValueCandidates::new(projects))]
    project: &'static dyn DynProject,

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

    /// Where the pictures are of, close up: `X,Y,Z`, or `audit` for each
    /// spot an object's audit finds. Of the whole, from all round, if
    /// nowhere.
    #[arg(short, long, value_name = "X,Y,Z|audit", value_parser = look)]
    look: Vec<Look>,

    /// Where to write it, in a folder of the project's name.
    #[arg(short, long, default_value = "gen", value_hint = ValueHint::DirPath)]
    out: PathBuf,
}

#[derive(Args)]
struct Diff {
    /// The projects to compare: all of them, if none.
    #[arg(value_parser = project, add = ArgValueCandidates::new(projects))]
    projects: Vec<&'static dyn DynProject>,

    /// The commit to compare with.
    #[arg(short, long, default_value = "HEAD", value_name = "COMMIT")]
    against: String,

    /// Only draw the pieces as of the commit, to tmp/diff/kept, for another
    /// program to compare: crates/serve does.
    #[arg(long, hide = true)]
    old_only: bool,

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
    /// Pictures of each object and view named, or of all: see `--look`.
    Shots,
    /// Each object's pieces as they sit, for `diff` to read.
    #[value(hide = true)]
    Pieces,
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

fn project(name: &str) -> Result<&'static dyn DynProject, String> {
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

fn look(text: &str) -> Result<Look, String> {
    if text == "audit" {
        return Ok(Look::Audit);
    }
    let at: Vec<f64> = text
        .split(',')
        .map(|v| v.trim().parse().map_err(|_| "expected X,Y,Z or audit"))
        .collect::<Result<_, _>>()?;
    match at[..] {
        [x, y, z] => Ok(Look::At(DVec3::new(x, y, z))),
        _ => Err("expected X,Y,Z or audit".into()),
    }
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

impl PrinterArgs {
    fn printer(&self) -> Printer {
        Printer {
            toolheads: self.toolheads,
            bed: DVec3::from_slice(&self.bed),
            nozzle: self.nozzle,
            variants: self.variants,
        }
    }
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
        self.printer.printer()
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
                shots: self.want.contains(&Want::Shots),
                pieces: self.want.contains(&Want::Pieces),
                ..Outputs::default()
            },
            looks: self.look.clone(),
            drawn: BTreeMap::new(),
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
        if self.want.contains(&Want::Shots) {
            self.clear_shots(&folder)?;
        }
        let mut written = Vec::new();
        for file in &generated.files {
            let path = folder.join(&file.name);
            std::fs::write(&path, &file.bytes)
                .with_context(|| format!("writing {}", path.display()))?;
            written.push(path);
        }
        // An audit that finds anything fails, once all is written and said.
        let spotted = || {
            ensure!(
                generated.spots.is_empty(),
                "the audit found {} spots",
                generated.spots.len()
            );
            Ok(())
        };
        if output == Output::Json {
            print_json(&self.json(&written, &generated))?;
            return spotted();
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
        spotted()
    }

    /// Removes the last pictures of what's pictured now: there may be
    /// fewer this time.
    fn clear_shots(&self, folder: &Path) -> anyhow::Result<()> {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            let of = |named: &String| name.starts_with(&format!("{named}-"));
            if name.ends_with(".png") && (self.names.is_empty() || self.names.iter().any(of)) {
                std::fs::remove_file(&path)
                    .with_context(|| format!("removing {}", path.display()))?;
            }
        }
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

/// Runs a program, and fails if it does.
fn run(command: &mut std::process::Command) -> anyhow::Result<()> {
    let status = command
        .status()
        .with_context(|| format!("running {command:?}"))?;
    ensure!(status.success(), "{command:?} failed");
    Ok(())
}

/// Removes what cargo built of this repo's own crates from the target
/// directory of the old command line, and leaves the dependencies. Cargo
/// rebuilds a crate only when a source file is newer than the crate's last
/// build, and the files of an old commit are older than a build of a newer
/// one, so cargo would otherwise take the newer build for the old commit's.
fn clean_own(manifest: &Path, target: &Path) -> anyhow::Result<()> {
    let metadata = std::process::Command::new("cargo")
        .args([
            "metadata",
            "--offline",
            "--no-deps",
            "--format-version",
            "1",
        ])
        .arg("--manifest-path")
        .arg(manifest)
        .output()
        .context("running cargo metadata")?;
    ensure!(metadata.status.success(), "cargo metadata failed");
    let metadata: Value = serde_json::from_slice(&metadata.stdout)?;
    let mut clean = std::process::Command::new("cargo");
    clean
        .args([
            "clean",
            "--quiet",
            "--offline",
            "--release",
            "--manifest-path",
        ])
        .arg(manifest)
        .arg("--target-dir")
        .arg(target);
    for package in metadata["packages"].as_array().into_iter().flatten() {
        if let Some(name) = package["name"].as_str() {
            clean.args(["--package", name]);
        }
    }
    run(&mut clean)
}

/// Starts the target directory of the old command line as a copy of the
/// working tree's release build, so that the first build of an old commit
/// compiles only this repo's own crates and not every dependency. Seeding is
/// only a speedup, so a failure leaves no target directory and the old
/// command line is built from nothing.
fn seed(root: &Path, target: &Path, manifest: &Path) {
    let from = root.join("target/release");
    if !from.is_dir() {
        return;
    }
    let seeded = (|| -> anyhow::Result<()> {
        std::fs::create_dir_all(target)?;
        // `-a` keeps the files' modification times: without them cargo
        // rebuilds everything.
        run(std::process::Command::new("cp")
            .args(["-a", "--reflink=auto"])
            .arg(&from)
            .arg(target.join("release")))?;
        // Cargo refuses to clean a directory that has no `CACHEDIR.TAG`.
        std::fs::copy(
            root.join("target/CACHEDIR.TAG"),
            target.join("CACHEDIR.TAG"),
        )?;
        // The copy holds this repo's crates as the working tree has them,
        // which are not the old command line's.
        clean_own(manifest, target)
    })();
    if let Err(error) = seeded {
        eprintln!("Could not copy {} to build on: {error:#}", from.display());
        let _ = std::fs::remove_dir_all(target);
    }
}

impl Diff {
    /// The repo's files as of the commit, in `old`, and its command line,
    /// built: which is returned.
    fn built(&self, root: &Path, old: &Path) -> anyhow::Result<PathBuf> {
        if old.exists() {
            std::fs::remove_dir_all(old)?;
        }
        std::fs::create_dir_all(old)?;
        // By way of an archive, each file as old as its commit: so that
        // cargo builds again only for another commit.
        let mut archive = std::process::Command::new("git")
            .args(["archive", "--format=tar", &self.against])
            .current_dir(root)
            .stdout(Stdio::piped())
            .spawn()
            .context("running git")?;
        let files = archive.stdout.take().expect("it's piped");
        run(std::process::Command::new("tar")
            .arg("-x")
            .arg("-C")
            .arg(old)
            .stdin(files))?;
        ensure!(
            archive.wait()?.success(),
            "git has no commit {}",
            self.against
        );
        let target = root.join("target/diff");
        let manifest = old.join("Cargo.toml");
        // The commit that the target directory was last built for is kept
        // in a file beside the build, because cargo can't tell that the
        // sources changed when they changed to an older commit.
        let commit = std::process::Command::new("git")
            .args([
                "rev-parse",
                "--verify",
                &format!("{}^{{commit}}", self.against),
            ])
            .current_dir(root)
            .output()
            .context("running git")?
            .stdout;
        let built_for = target.join("commit");
        if !target.exists() {
            seed(root, &target, &manifest);
        } else if std::fs::read(&built_for).ok().as_ref() != Some(&commit) {
            clean_own(&manifest, &target)?;
        }
        std::fs::create_dir_all(&target)?;
        std::fs::write(&built_for, &commit)?;
        eprintln!("Building the command line as of {}...", self.against);
        run(std::process::Command::new("cargo")
            .args(["build", "--release", "--package", "cli", "--manifest-path"])
            .arg(old.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target))?;
        Ok(target.join("release/models"))
    }

    /// A project's objects' pieces as the commit's command line draws
    /// them, by object: none, of a project it hasn't got.
    fn old(
        &self,
        models: &Path,
        project: &str,
        out: &Path,
    ) -> anyhow::Result<BTreeMap<String, Vec<Kept>>> {
        let done = std::process::Command::new(models)
            .args(["generate", project, "--want", "pieces", "--out"])
            .arg(out)
            .output()
            .with_context(|| format!("running {}", models.display()))?;
        let said = String::from_utf8_lossy(&done.stderr);
        if !done.status.success() {
            if said.contains("no such project") {
                return Ok(BTreeMap::new());
            }
            if said.contains("invalid value 'pieces'") {
                bail!(
                    "{}'s command line keeps no pieces: it's from before it could",
                    self.against
                );
            }
            bail!("{project} as of {}: {}", self.against, said.trim());
        }
        let mut objects = BTreeMap::new();
        for entry in std::fs::read_dir(out.join(project))? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "pieces") {
                let name = path
                    .file_stem()
                    .expect("it has an extension")
                    .to_string_lossy();
                objects.insert(name.into_owned(), kept(&std::fs::read(&path)?)?);
            }
        }
        Ok(objects)
    }

    /// And as this one does.
    fn now(&self, project: &'static dyn DynProject) -> anyhow::Result<BTreeMap<String, Vec<Kept>>> {
        let request = Request {
            project,
            params: Value::Null,
            printer: self.printer.printer(),
            only: None,
            want: Outputs {
                pieces: true,
                ..Outputs::default()
            },
            looks: Vec::new(),
            drawn: BTreeMap::new(),
        };
        let generated = generate(&request, Brepkit::new, &|_| {})?;
        let mut objects = BTreeMap::new();
        for file in &generated.files {
            if let Some(name) = file.name.strip_suffix(".pieces") {
                objects.insert(name.to_string(), kept(&file.bytes)?);
            }
        }
        Ok(objects)
    }

    fn run(&self, output: Output) -> anyhow::Result<()> {
        let root = std::process::Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .context("running git")?;
        ensure!(root.status.success(), "not in a git repo");
        let root = PathBuf::from(String::from_utf8(root.stdout)?.trim());
        let out = root.join("tmp/diff");
        let step = out.join("diff.step");
        if step.exists() {
            std::fs::remove_file(&step)?;
        }
        let models = self.built(&root, &out.join("old"))?;
        let kept = out.join("kept");
        if kept.exists() {
            std::fs::remove_dir_all(&kept)?;
        }
        let projects = match self.projects.is_empty() {
            true => PROJECTS.to_vec(),
            false => self.projects.clone(),
        };
        if self.old_only {
            for project in projects {
                self.old(&models, project.name(), &kept)?;
            }
            return Ok(());
        }
        let mut compared = Vec::new();
        let mut failed = Vec::new();
        for project in projects {
            let name = project.name();
            eprintln!("Drawing {name}...");
            let drawn = self
                .old(&models, name, &kept)
                .and_then(|old| Ok((old, self.now(project)?)));
            let (mut old, mut new) = match drawn {
                Ok(drawn) => drawn,
                Err(error) => {
                    failed.push(format!("{name}: {error:#}"));
                    continue;
                }
            };
            let mut objects: Vec<&String> = old.keys().chain(new.keys()).collect();
            objects.sort();
            objects.dedup();
            for object in objects.into_iter().cloned().collect::<Vec<_>>() {
                compared.push(Compared {
                    label: format!("{name} {object}"),
                    old: old.remove(&object).unwrap_or_default(),
                    new: new.remove(&object).unwrap_or_default(),
                });
            }
        }
        eprintln!("Comparing...");
        // Roughly: a piece and itself changed are more than brepkit cuts
        // from each other exactly.
        let diffs = diff(&compared, &|| Draw::new(Brepkit::rough()))?;
        if let Some(bytes) = &diffs.step {
            std::fs::write(&step, bytes).with_context(|| format!("writing {}", step.display()))?;
        }
        let written = diffs.step.is_some().then_some(&step);
        if output == Output::Json {
            let changed = diffs.changed.iter().map(
                |change| json!({"object": change.label, "piece": change.piece, "kinds": change.kinds}),
            );
            print_json(&json!({
                "step": written,
                "changed": changed.collect::<Value>(),
                "whole": diffs.whole,
                "failed": failed,
            }))?;
        } else {
            for change in &diffs.changed {
                println!(
                    "{} / {}: {}",
                    change.label,
                    change.piece,
                    change.kinds.join(", ")
                );
            }
            match written {
                Some(step) => println!("{}", step.display()),
                None => println!("No piece differs from {}.", self.against),
            }
            for whole in &diffs.whole {
                eprintln!("shown whole: {whole}");
            }
            for failed in &failed {
                eprintln!("failed: {failed}");
            }
        }
        ensure!(failed.is_empty(), "{} failed to draw", failed.len());
        Ok(())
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
        Command::Diff(diff) => diff.run(output),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
