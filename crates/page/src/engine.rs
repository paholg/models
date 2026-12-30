//! What every part of the page shares: the module that draws, the server that
//! builds it, and the printer that things are drawn for.

use std::collections::HashMap;
use std::rc::Rc;

use dioxus::prelude::*;
use js_sys::{Array, Uint8Array};
use serde::Deserialize;
use serde_json::Value;
use viewer::Look;
use wire::{Call, Printer};

use crate::js;
use crate::module::{Module, fonts};

/// What `crates/serve` says of itself.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct News {
    version: u64,
    /// The latest build of the module: 0 before the first.
    build: u64,
    /// Goes up with each change of the page's own code.
    page: u64,
    building: bool,
    error: Option<String>,
    solidcraft: bool,
}

/// What a server can do. A static host has none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Server {
    pub solidcraft: bool,
}

/// The module in use, and what it has.
pub struct Build {
    pub module: Rc<Module>,
    pub projects: Vec<wire::Project>,
}

impl Build {
    pub fn project(&self, name: &str) -> Option<&wire::Project> {
        self.projects.iter().find(|project| project.name == name)
    }
}

/// How a design is looked at, kept over a reload of the page.
const LOOK: &str = "look";
/// The printer is this browser's, not the address's.
const PRINTER: &str = "printer";

#[derive(Clone, Copy)]
pub struct Engine {
    pub build: Signal<Option<Rc<Build>>>,
    /// The module before it, to draw with what the code was.
    pub last: Signal<Option<Rc<Module>>>,
    pub server: Signal<Option<Server>>,
    pub building: Signal<bool>,
    /// Why there is no newer build, or no server.
    pub trouble: Signal<Option<String>>,
    /// What differs from a Snapmaker U1.
    pub printer: Signal<Value>,
    /// How the design that is open is looked at, and which it is.
    pub look: CopyValue<Option<(String, Look)>>,
    fonts: CopyValue<Option<Array>>,
    /// The modules as of commits, by their builds.
    olds: CopyValue<HashMap<String, Rc<Module>>>,
}

/// A kept value, if there is one that can still be read.
fn kept<T: serde::de::DeserializeOwned>(
    storage: Option<web_sys::Storage>,
    name: &str,
) -> Option<T> {
    let text = storage?.get_item(name).ok().flatten()?;
    serde_json::from_str(&text).ok()
}

impl Engine {
    pub fn new() -> Self {
        let look = kept(js::session(), LOOK);
        if let Some(session) = js::session() {
            let _ = session.remove_item(LOOK);
        }
        Self {
            build: Signal::new(None),
            last: Signal::new(None),
            server: Signal::new(None),
            building: Signal::new(false),
            trouble: Signal::new(None),
            printer: Signal::new(
                kept(js::local(), PRINTER).unwrap_or_else(|| Value::Object(Default::default())),
            ),
            look: CopyValue::new(look),
            fonts: CopyValue::new(None),
            olds: CopyValue::new(HashMap::new()),
        }
    }

    /// Writes a file to `gen/`, by way of the server, and opens it in
    /// OrcaSlicer if `open` is set. Returns the file's path.
    pub async fn save(
        project: &str,
        file: &str,
        bytes: &Uint8Array,
        open: bool,
    ) -> Result<String, String> {
        #[derive(Deserialize)]
        struct Saved {
            path: String,
        }
        let what = if open { "open" } else { "save" };
        let (project, file) = (js::encoded(project), js::encoded(file));
        let url = format!("api/{what}?project={project}&name={file}");
        let reply = js::fetched(&url, Some(bytes)).await?;
        let saved: Saved =
            serde_json::from_str(&js::text(&reply).await?).map_err(|e| e.to_string())?;
        Ok(saved.path)
    }

    pub fn set_printer(mut self, printer: Value) {
        if let Some(local) = js::local() {
            // A browser that keeps nothing still draws for this printer now.
            let _ = local.set_item(PRINTER, &printer.to_string());
        }
        self.printer.set(printer);
    }

    /// The printer to draw for: a U1 if what was kept can't be read.
    pub fn draws_for(&self) -> Printer {
        serde_json::from_value(self.printer.read().clone()).unwrap_or_default()
    }

    /// Loads a build of the module.
    async fn load(mut self, build: Option<&str>) -> Result<Rc<Module>, String> {
        let known = self.fonts.read().clone();
        let fonts = match known {
            Some(fonts) => fonts,
            None => {
                let fonts = fonts().await?;
                self.fonts.set(Some(fonts.clone()));
                fonts
            }
        };
        Module::load(build, &fonts).await
    }

    /// Loads a build, and draws with it from now on.
    async fn change_to(mut self, build: Option<&str>) -> Result<(), String> {
        let module = self.load(build).await?;
        let projects = module.ask(&Call::Projects).map_err(|e| e.to_string())?;
        let before = self
            .build
            .replace(Some(Rc::new(Build { module, projects })));
        if let Some(before) = before {
            before.module.rest();
            self.last.set(Some(before.module.clone()));
        }
        Ok(())
    }

    /// The module as of a commit, which the server builds.
    pub async fn as_of(mut self, commit: &str) -> Result<Rc<Module>, String> {
        #[derive(Deserialize)]
        struct Old {
            build: String,
        }
        let url = format!("api/old?commit={}", js::encoded(commit));
        let reply = js::fetched(&url, Some(&Uint8Array::new_with_length(0))).await?;
        let old: Old = serde_json::from_str(&js::text(&reply).await?).map_err(|e| e.to_string())?;
        let known = self.olds.read().get(&old.build).cloned();
        if let Some(known) = known {
            return Ok(known);
        }
        let module = self.load(Some(&old.build)).await?;
        self.olds.write().insert(old.build, module.clone());
        Ok(module)
    }

    async fn ask(since: u64) -> Result<News, String> {
        let reply = js::fetched(&format!("api/news?since={since}"), None).await?;
        serde_json::from_str(&js::text(&reply).await?).map_err(|e| e.to_string())
    }

    /// Follows the server's news for as long as the page is open, or loads
    /// the only build there is if there is no server.
    pub async fn follow(mut self) {
        let Ok(mut news) = Self::ask(0).await else {
            let loaded = self.change_to(None).await;
            self.trouble.set(loaded.err());
            return;
        };
        self.server.set(Some(Server {
            solidcraft: news.solidcraft,
        }));
        let page = news.page;
        let mut build = 0;
        loop {
            if news.page != page {
                self.reload();
                return;
            }
            let mut trouble = news.error.clone();
            // Sources that don't build leave the last build that did in use.
            if news.build != build {
                build = news.build;
                if let Err(why) = self.change_to(Some(&build.to_string())).await {
                    trouble = Some(why);
                }
            }
            self.building.set(news.building);
            self.trouble.set(trouble);
            news = loop {
                match Self::ask(news.version).await {
                    Ok(next) => break next,
                    Err(_) => {
                        let gone = "The server is gone. This goes on when it is back.";
                        self.trouble.set(Some(gone.into()));
                        js::sleep(1.0).await;
                    }
                }
            };
        }
    }

    /// Loads the page again, because its own code changed. All but how the
    /// design is looked at is in the address.
    fn reload(self) {
        if let (Some(session), Some(look)) = (js::session(), &*self.look.read())
            && let Ok(look) = serde_json::to_string(look)
        {
            let _ = session.set_item(LOOK, &look);
        }
        let _ = js::window().location().reload();
    }
}
