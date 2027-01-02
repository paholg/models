//! The models' page, served to this computer's browser while its sources
//! change: `just serve`.
//!
//! The server builds two wasm modules, `crates/page` and the one it draws
//! with, `crates/draw`. It builds them again whenever a source changes, and
//! tells the page, which loads a new `crates/draw` in place, and itself again
//! if it changed. The server also does the few things a page can't: it writes
//! files to `gen/`, opens them in OrcaSlicer, and builds the module that draws
//! as of another commit.
//!
//! It only listens on this computer. Another site open in the same browser
//! could still send requests here, so each request has to name this server as
//! its host, and one that does something has to come from its own page. In a
//! devcontainer, a proxy passes requests on under a hostname of its own, which
//! `--host` names.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use anyhow::{Context, bail, ensure};
use clap::Parser;
use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

/// Serve the models' page, and rebuild it as its sources change.
#[derive(Parser)]
struct Args {
    #[arg(short, long, default_value_t = 8790)]
    port: u16,

    /// The fonts that projects set text in.
    #[arg(long, env = "WEB_FONTS")]
    fonts: PathBuf,

    /// A hostname that a proxy on this computer serves the page under, to
    /// answer to as well as localhost.
    #[arg(long, env = "SERVE_HOST")]
    host: Option<String>,

    /// Where cargo builds to, if not to `target/`.
    #[arg(long, env = "CARGO_TARGET_DIR")]
    target_dir: Option<PathBuf>,
}

type Reply = Response<Box<dyn Read + Send>>;

/// How often sources are looked at for changes.
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// How long a page that waits for news is kept waiting.
const NEWS_WITHIN: Duration = Duration::from_secs(25);
/// The crates that the page is made of: the one that draws, and the page.
const DRAWS: &str = "draw";
/// Where the page's own files are that aren't built.
const STATIC: &str = "crates/page/static";
const PAGE: &str = "page";
/// What a browser is shown until there is a page: it says how the first build
/// is going.
const WAITING: &str = include_str!("waiting.html");
/// The largest file taken from the page.
const LARGEST: u64 = 1 << 30;

/// What the page is told of.
#[derive(Default)]
struct News {
    /// Goes up with each change of any of this.
    version: u64,
    /// Which build of the module that draws is the latest: none before the
    /// first.
    build: u64,
    /// Goes up when the page or its files change: none before its first build.
    page: u64,
    building: bool,
    /// What cargo said, if the sources don't build.
    error: Option<String>,
}

struct State {
    args: Args,
    root: PathBuf,
    target: PathBuf,
    /// Whether there is an OrcaSlicer to open files in: a devcontainer has none.
    has_orca: bool,
    news: Mutex<News>,
    changed: Condvar,
    /// The OrcaSlicer that was opened from here last.
    orca: Mutex<Option<Child>>,
    /// Held while a commit is built, because builds share one directory.
    old: Mutex<()>,
}

/// The builds that are served, as each crate's wasm was when it was made.
#[derive(Default)]
struct Built {
    draws: Option<SystemTime>,
    page: Option<SystemTime>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    fn tell(&self, change: impl FnOnce(&mut News)) {
        let mut news = held(&self.news);
        change(&mut news);
        news.version += 1;
        self.changed.notify_all();
    }

    /// Where the builds go, each in a folder of its number.
    fn builds(&self) -> PathBuf {
        self.root.join("tmp/web")
    }

    /// Builds the sources, and has the page load what came out different.
    fn build(&self, built: &mut Built) {
        self.tell(|news| news.building = true);
        let made = self.make(built);
        if let Err(error) = &made {
            eprintln!("{error:#}");
        }
        self.tell(|news| {
            news.building = false;
            news.error = made.err().map(|error| format!("{error:#}"));
        });
    }

    fn make(&self, built: &mut Built) -> anyhow::Result<()> {
        let target = &self.target;
        compile(&self.root, target, &[DRAWS, PAGE])?;
        // Cargo leaves what doesn't change as it was.
        let since = |name| fs::metadata(module(target, name)).and_then(|m| m.modified());
        let (draws, page) = (since(DRAWS)?, since(PAGE)?);
        if built.draws != Some(draws) {
            let number = held(&self.news).build + 1;
            bind(target, DRAWS, &self.builds().join(number.to_string()))?;
            // A page may still be loading the last few builds, but no older
            // one.
            if let Some(stale) = number.checked_sub(4) {
                let _ = fs::remove_dir_all(self.builds().join(stale.to_string()));
            }
            built.draws = Some(draws);
            self.tell(|news| news.build = number);
        }
        if built.page != Some(page) {
            bind(target, PAGE, &self.builds().join(PAGE))?;
            built.page = Some(page);
            self.tell(|news| news.page += 1);
        }
        Ok(())
    }

    /// The modules' sources as cargo lists them, the SVGs and such that they
    /// include too, and whether each is there and since when.
    fn sources(&self) -> BTreeMap<PathBuf, Option<SystemTime>> {
        let mut all = Vec::new();
        for name in [DRAWS, PAGE] {
            let list = module(&self.target, name).with_extension("d");
            let listed = fs::read_to_string(list).unwrap_or_default();
            all.extend(listed.split_whitespace().skip(1).map(PathBuf::from));
        }
        // Before anything builds there is no list, and the first source may
        // be the one at fault.
        let crates = [
            "catalog",
            "draw",
            "generator",
            "kernel-brepkit",
            "page",
            "viewer",
            "wire",
        ];
        for name in crates {
            let own = self.root.join("crates").join(name);
            files(&own.join("src"), &mut all);
            all.push(own.join("Cargo.toml"));
        }
        all.push(self.root.join("Cargo.toml"));
        all.push(self.root.join("Cargo.lock"));
        stamped(all)
    }

    fn page(&self) -> BTreeMap<PathBuf, Option<SystemTime>> {
        let mut all = Vec::new();
        files(&self.root.join(STATIC), &mut all);
        stamped(all)
    }

    /// Builds, and again whenever a source changes.
    fn watch(&self) {
        let mut built = Built::default();
        let (mut sources, mut page) = (self.sources(), self.page());
        self.build(&mut built);
        loop {
            std::thread::sleep(LOOK_EVERY);
            let now = self.page();
            if now != page {
                page = now;
                if built.page.is_some() {
                    self.tell(|news| news.page += 1);
                }
            }
            let now = self.sources();
            if now != sources {
                // The build may list other sources than the last did, so
                // what counts as unchanged is what was there before it.
                sources = now;
                self.build(&mut built);
                let after = self.sources();
                let same = |(path, at): (&PathBuf, &Option<SystemTime>)| {
                    sources.get(path).is_none_or(|before| before == at)
                };
                if after.iter().all(same) {
                    sources = after;
                }
            }
        }
    }

    /// The news, once there is any since `since`, or after a while.
    fn news(&self, since: u64) -> Value {
        let news = held(&self.news);
        let (news, _) = self
            .changed
            .wait_timeout_while(news, NEWS_WITHIN, |news| news.version == since)
            .unwrap_or_else(PoisonError::into_inner);
        json!({
            "version": news.version,
            "build": news.build,
            "page": news.page,
            "building": news.building,
            "error": news.error,
            "orca": self.has_orca,
        })
    }

    /// The file on disk that a path of the page's is of.
    fn file(&self, path: &str) -> Option<PathBuf> {
        let relative = Path::new(path);
        if !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return None;
        }
        let (first, rest) = path.split_once('/').unwrap_or((path, ""));
        Some(match first {
            "" => self.root.join(STATIC).join("index.html"),
            // The same layout as `just dist` makes.
            "page" => self.builds().join(PAGE).join(rest),
            "fonts" => self.args.fonts.join(rest),
            "wasm" => self.builds().join(rest),
            _ => self.root.join(STATIC).join(relative),
        })
    }

    /// Writes a file the page made to `gen/`, where `just generate` would.
    fn save(&self, project: &str, name: &str, bytes: &[u8]) -> anyhow::Result<PathBuf> {
        for part in [project, name] {
            let plain = |c: char| c.is_ascii_alphanumeric() || "-_. ".contains(c);
            ensure!(
                !part.is_empty() && !part.starts_with('.') && part.chars().all(plain),
                "{part:?} is no name for a file"
            );
        }
        ensure!(name.ends_with(".3mf"), "{name} is not a 3MF file");
        let folder = self.root.join("gen").join(project);
        fs::create_dir_all(&folder)?;
        let path = folder.join(name);
        fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
        Ok(path)
    }

    /// Opens a file in OrcaSlicer, and closes the one opened from here last.
    fn open(&self, path: &Path) -> anyhow::Result<()> {
        let mut orca = held(&self.orca);
        if let Some(mut last) = orca.take()
            && last.try_wait()?.is_none()
        {
            // It leads a process group of its own, which reaches what it
            // started too: Orca runs inside a sandbox wrapper.
            Command::new("kill")
                .args(["-TERM", "--", &format!("-{}", last.id())])
                .status()?;
            last.wait()?;
        }
        let opened = Command::new("orca-slicer")
            .arg(path)
            // Orca writes a result.json into its working directory.
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .context("opening orca-slicer")?;
        *orca = Some(opened);
        Ok(())
    }

    /// Builds the wasm module as of a commit, once, for the page to draw with
    /// and compare. Both sides of a comparison have to be drawn by wasm: its
    /// sines differ from this computer's in their last digits, which is enough
    /// for some solids to come out in other faces.
    fn old(&self, commit: &str) -> anyhow::Result<Value> {
        let git = |args: &[&str]| {
            let mut git = Command::new("git");
            git.args(args).current_dir(&self.root);
            git
        };
        let named = format!("{commit}^{{commit}}");
        let found = git(&["rev-parse", "--verify", "--end-of-options", &named]).output()?;
        ensure!(found.status.success(), "git has no commit {commit}");
        let hash = String::from_utf8(found.stdout)?.trim().to_string();
        let build = format!("as-of/{hash}");
        let to = self.builds().join(&build);
        let _one = held(&self.old);
        if !to.join("draw_bg.wasm").exists() {
            let has =
                git(&["cat-file", "-e", &format!("{hash}:crates/draw/Cargo.toml")]).status()?;
            ensure!(
                has.success(),
                "{commit} is from before crates/draw, so this page can't draw with it: use `just diff`"
            );
            let sources = self.builds().join("sources");
            if sources.exists() {
                fs::remove_dir_all(&sources)?;
            }
            fs::create_dir_all(&sources)?;
            let archive = self.builds().join("sources.tar");
            run(git(&["archive", "--format=tar", "--output"])
                .arg(&archive)
                .arg(&hash))?;
            // The files are as new as now, not as old as their commit, or
            // cargo would take what it built of another commit for theirs.
            run(Command::new("tar")
                .args(["--extract", "--touch", "--file"])
                .arg(&archive)
                .arg("--directory")
                .arg(&sources))?;
            let target = self.target.join("web-as-of");
            compile(&sources, &target, &[DRAWS])?;
            bind(&target, DRAWS, &to)?;
        }
        Ok(json!({ "build": build }))
    }

    fn reply(&self, request: &mut Request) -> anyhow::Result<Reply> {
        let local = ["localhost", "127.0.0.1"].map(|host| format!("{host}:{}", self.args.port));
        let ours: Vec<&String> = local.iter().chain(&self.args.host).collect();
        let header = |name: &'static str| {
            let mut all = request.headers().iter();
            let found = all.find(|header| header.field.equiv(name));
            found.map(|header| header.value.as_str().to_string())
        };
        if !header("Host").is_some_and(|host| ours.contains(&&host)) {
            return Ok(text(403, "This server answers only to localhost."));
        }
        let url = request.url().to_string();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let path = decoded(path.trim_start_matches('/'));
        let query: BTreeMap<String, String> = query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .map(|(name, value)| (decoded(name), decoded(value)))
            .collect();
        let asked = |name: &str| query.get(name).map(String::as_str).unwrap_or_default();
        if *request.method() == Method::Post {
            let origin = header("Origin");
            // A proxy may add the TLS.
            let from = origin.as_deref().and_then(|origin| {
                let http = origin.strip_prefix("http://");
                http.or_else(|| origin.strip_prefix("https://"))
            });
            if !from.is_some_and(|from| ours.iter().any(|host| *host == from)) {
                return Ok(text(403, "Only this server's own page may ask for that."));
            }
            let mut bytes = Vec::new();
            request.as_reader().take(LARGEST).read_to_end(&mut bytes)?;
            return Ok(match path.as_str() {
                "api/open" => {
                    let path = self.save(asked("project"), asked("name"), &bytes)?;
                    self.open(&path)?;
                    let path = path.strip_prefix(&self.root).unwrap_or(&path);
                    data(&json!({ "path": path }))
                }
                "api/old" => data(&self.old(asked("commit"))?),
                _ => text(404, "There is nothing here to do."),
            });
        }
        match path.as_str() {
            "api/news" => return Ok(data(&self.news(asked("since").parse().unwrap_or(0)))),
            "" if held(&self.news).page == 0 => {
                let page = Cursor::new(WAITING);
                let kind = "text/html; charset=utf-8";
                return Ok(reply(200, kind, Box::new(page), WAITING.len()));
            }
            "fonts/index.json" => {
                let mut names = Vec::new();
                for entry in fs::read_dir(&self.args.fonts)? {
                    names.push(entry?.file_name().to_string_lossy().into_owned());
                }
                return Ok(data(&json!(names)));
            }
            _ => {}
        }
        let found = self.file(&path).filter(|file| file.is_file());
        let Some(file) = found else {
            return Ok(text(404, "There is no such file."));
        };
        let kind = match file.extension().and_then(|kind| kind.to_str()) {
            Some("html") => "text/html; charset=utf-8",
            Some("js" | "mjs") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("json") => "application/json",
            Some("wasm") => "application/wasm",
            Some("svg") => "image/svg+xml",
            _ => "application/octet-stream",
        };
        let file = File::open(file)?;
        let length = file.metadata()?.len() as usize;
        Ok(reply(200, kind, Box::new(file), length))
    }
}

/// Where cargo puts a crate's wasm.
fn module(target: &Path, name: &str) -> PathBuf {
    target.join(format!("wasm32-unknown-unknown/web/{name}.wasm"))
}

/// Builds crates of the sources in a folder to wasm.
fn compile(sources: &Path, target: &Path, crates: &[&str]) -> anyhow::Result<()> {
    let mut cargo = Command::new("cargo");
    cargo.args(["build", "--profile", "web", "--color", "never"]);
    cargo.args(["--target", "wasm32-unknown-unknown", "--target-dir"]);
    cargo.arg(target);
    for name in crates {
        cargo.args(["--package", name]);
    }
    run(cargo.current_dir(sources))
}

/// Writes a crate's module and the JavaScript that calls it to a folder.
fn bind(target: &Path, name: &str, to: &Path) -> anyhow::Result<()> {
    let mut bindgen = Command::new("wasm-bindgen");
    bindgen.args(["--target", "web", "--no-typescript", "--out-dir"]);
    run(bindgen.arg(to).arg(module(target, name)))
}

/// Runs a command, whose errors are what it wrote to stderr.
fn run(command: &mut Command) -> anyhow::Result<()> {
    let done = command
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("running {:?}", command.get_program()))?;
    if !done.status.success() {
        bail!("{}", String::from_utf8_lossy(&done.stderr).trim());
    }
    Ok(())
}

/// Every file in a folder, and in the folders in it.
fn files(folder: &Path, all: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, all);
        } else {
            all.push(path);
        }
    }
}

fn stamped(all: Vec<PathBuf>) -> BTreeMap<PathBuf, Option<SystemTime>> {
    let since = |path: &PathBuf| fs::metadata(path).and_then(|m| m.modified()).ok();
    all.into_iter()
        .map(|path| {
            let since = since(&path);
            (path, since)
        })
        .collect()
}

/// A part of a URL, its `%20`s and such as what they stand for.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let hex = text.get(i + 1..i + 3);
        match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) if bytes[i] == b'%' => {
                out.push(byte);
                i += 3;
            }
            _ => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn reply(status: u16, kind: &str, body: Box<dyn Read + Send>, length: usize) -> Reply {
    let header = |name: &str, value: &str| {
        Header::from_bytes(name, value).expect("these are plain names and values")
    };
    let headers = vec![
        header("Content-Type", kind),
        // Whatever is served may be another file the next time.
        header("Cache-Control", "no-store"),
    ];
    Response::new(status.into(), headers, body, Some(length), None)
}

fn text(status: u16, said: &str) -> Reply {
    let body = Cursor::new(said.as_bytes().to_vec());
    reply(
        status,
        "text/plain; charset=utf-8",
        Box::new(body),
        said.len(),
    )
}

fn data(value: &Value) -> Reply {
    let text = value.to_string();
    let length = text.len();
    reply(200, "application/json", Box::new(Cursor::new(text)), length)
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let top = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .context("running git")?;
    ensure!(top.status.success(), "not in a git repo");
    let root = PathBuf::from(String::from_utf8(top.stdout)?.trim());
    let target = root.join(args.target_dir.as_deref().unwrap_or(Path::new("target")));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let has_orca = std::env::split_paths(&path).any(|dir| dir.join("orca-slicer").is_file());
    let port = args.port;
    let server = Server::http(("127.0.0.1", port))
        .map_err(|e| anyhow::anyhow!("{e}"))
        .with_context(|| format!("listening on port {port}"))?;
    let state = Arc::new(State {
        args,
        root,
        target,
        has_orca,
        news: Mutex::default(),
        changed: Condvar::new(),
        orca: Mutex::default(),
        old: Mutex::default(),
    });
    println!("http://localhost:{port}");
    if let Some(host) = &state.args.host {
        println!("http://{host}");
    }
    let watching = state.clone();
    std::thread::spawn(move || watching.watch());
    for mut request in server.incoming_requests() {
        let state = state.clone();
        // A page that waits for news holds its thread, so each request gets
        // a thread of its own.
        std::thread::spawn(move || {
            let reply = state
                .reply(&mut request)
                .unwrap_or_else(|error| text(500, &format!("{error:#}")));
            // The page may have gone, which is no trouble.
            let _ = request.respond(reply);
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_is_decoded() {
        assert_eq!(decoded("a%20b%2Fc"), "a b/c");
        assert_eq!(decoded("100%"), "100%");
        assert_eq!(decoded("%é"), "%é");
    }
}
