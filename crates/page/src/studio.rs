//! Where a design is set up, drawn, looked over and exported.
//!
//! What is shown follows from the address, the build of the module and the
//! printer: a change of any of them plans the design again, and draws again
//! what is shown of it.

use std::rc::Rc;

use catalog::Design;
use dioxus::core::Task;
use dioxus::prelude::*;
use glam::DVec3;
use serde_json::{Value, json};
use viewer::{ISO, Tool, Viewer};
use wasm_bindgen::prelude::*;
use web_sys::KeyboardEvent;
use wire::{Invalid, Job};

use crate::canvas::Canvas;
use crate::engine::Engine;
use crate::form::{self, Form};
use crate::js;
use crate::module::{Module, Trouble};
use crate::panels::{
    Changes, Checks, Exports, Measured, PieceList, SectionPanel, Tools, TuningList,
};
use crate::route::Query;
use crate::session::{Change, Pieces, Session};

/// Something to tell, and whether it is bad news.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Said {
    pub what: String,
    pub bad: bool,
}

impl Said {
    pub fn good(what: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            bad: false,
        }
    }

    pub fn bad(what: impl Into<String>) -> Self {
        Self {
            what: what.into(),
            bad: true,
        }
    }

    /// What went wrong. What was cancelled went wrong for no one.
    pub fn of(trouble: &Trouble) -> Option<Self> {
        (*trouble != Trouble::Cancelled).then(|| Self::bad(trouble.to_string()))
    }
}

/// What the parameters lead to.
#[derive(Clone)]
enum Planned {
    /// The module isn't here yet.
    Loading,
    Ready(Rc<Session>),
    Refused(Invalid),
    Failed(String),
}

impl PartialEq for Planned {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Loading, Self::Loading) => true,
            // The same design by another build is another.
            (Self::Ready(a), Self::Ready(b)) => Rc::ptr_eq(a, b),
            (Self::Refused(a), Self::Refused(b)) => a == b,
            (Self::Failed(a), Self::Failed(b)) => a == b,
            _ => false,
        }
    }
}

/// The object or view that is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub name: String,
    pub about: String,
    pub is_view: bool,
}

/// What a design is compared with.
#[derive(Debug, Clone, PartialEq)]
pub enum Against {
    Commit(String),
    /// The build of the module before this one.
    Last,
    Pin,
}

/// All that the parts of a studio share.
#[derive(Clone, Copy)]
pub struct Desk {
    pub engine: Engine,
    pub design: &'static Design,
    pub viewer: Signal<Viewer>,
    planned: Memo<Planned>,
    pub shown: Memo<Option<Shown>>,
    /// Whether an object is shown as it is printed, not as it is put together.
    printed: Signal<bool>,
    pub status: Signal<Said>,
    /// Whether what is seen is not what is asked for, or not yet.
    stale: Signal<bool>,
    /// What a comparison found, while one is shown.
    pub changes: Signal<Option<Vec<Change>>>,
    pub pinned: Signal<Option<Pieces>>,
    /// What is seen of the design, so that a person's changes to it stay when
    /// it's drawn again.
    seen: CopyValue<Option<(Shown, bool)>>,
    /// What is being drawn for the view.
    work: CopyValue<Option<Task>>,
}

impl Desk {
    /// The design, if there is one to work with.
    pub fn session(&self) -> Option<Rc<Session>> {
        match &*self.planned.read() {
            Planned::Ready(session) => Some(session.clone()),
            _ => None,
        }
    }

    /// Does this for the view, in place of whatever was being done for it.
    fn work(mut self, what: impl Future<Output = Result<(), Trouble>> + 'static) {
        if let Some(before) = self.work.take() {
            before.cancel();
        }
        self.stale.set(true);
        let mut status = self.status;
        let task = spawn(async move {
            if let Err(trouble) = what.await
                && let Some(said) = Said::of(&trouble)
            {
                status.set(said);
            }
        });
        self.work.set(Some(task));
    }

    /// Draws what is shown.
    pub fn refresh(mut self) {
        let shown = self.shown.read().clone();
        let printed = *self.printed.read();
        let (Some(session), Some(shown)) = (self.session(), shown) else {
            return;
        };
        self.status
            .set(Said::good(format!("Drawing {}…", shown.name)));
        self.work(async move {
            let start = js::now();
            let shapes = session.shapes(&shown.name, printed).await?;
            let triangles: usize = shapes.iter().map(|shape| shape.faces.len()).sum();
            let said = format!(
                "{}: {} pieces, {} triangles, {:.1} s",
                shown.name,
                shapes.len(),
                grouped(triangles),
                js::now() - start
            );
            let seen = Some((shown, printed));
            let first = self.viewer.peek().pieces().is_empty();
            {
                let mut viewer = self.viewer.write();
                viewer.show(shapes, *self.seen.read() == seen);
                if let Some((of, look)) = &*self.engine.look.read()
                    && first
                    && *of == self.design.generator
                {
                    viewer.look_as(*look);
                }
            }
            self.seen.set(seen);
            self.changes.set(None);
            self.stale.set(false);
            self.status.set(Said::good(said));
            Ok(())
        });
    }

    /// Shows what differs from another version of the design.
    pub fn compare(mut self, against: Against) {
        let Some(session) = self.session() else {
            return;
        };
        let label = match &against {
            Against::Commit(commit) => commit.clone(),
            Against::Last => "the last build".into(),
            Against::Pin => "the pin".into(),
        };
        self.status
            .set(Said::good(format!("Comparing with {label}…")));
        let (last, pinned) = (self.engine.last.peek().clone(), self.pinned.peek().clone());
        self.work(async move {
            let by = async |module: Rc<Module>| session.drawn_by(module, &label).await;
            let before = match against {
                Against::Commit(commit) => by(self.engine.as_of(&commit).await?).await?,
                Against::Last => match last {
                    Some(last) => by(last).await?,
                    None => return Err(Trouble::Failed("there was no build before this".into())),
                },
                Against::Pin => pinned.unwrap_or_default(),
            };
            let (shapes, changes) = session.compare(before).await?;
            self.stale.set(false);
            if changes.is_empty() {
                self.status
                    .set(Said::good(format!("Nothing differs from {label}.")));
                return Ok(());
            }
            self.viewer.write().show(shapes, false);
            self.seen.set(None);
            self.changes.set(Some(changes));
            self.status.set(Said::good(format!(
                "Green is what {label} hasn’t got, red what it had, and gray what stays."
            )));
            Ok(())
        });
    }

    /// Keeps the design as it is now, to compare with.
    pub fn pin(mut self) {
        let Some(session) = self.session() else {
            return;
        };
        self.status.set(Said::good("Drawing everything to pin…"));
        spawn(async move {
            let said = match session.pieces().await {
                Ok(pieces) => {
                    self.pinned.set(Some(pieces));
                    Said::good("Pinned. Change something, and compare with it.")
                }
                Err(trouble) => match Said::of(&trouble) {
                    Some(said) => said,
                    None => return,
                },
            };
            self.status.set(said);
        });
    }

    /// Looks closely at a point of the view.
    pub fn look(mut self, at: DVec3) {
        self.viewer.write().look(at, ISO, 8.0);
    }

    /// Does what a key is for. Returns whether it is for anything.
    fn key(mut self, key: &str) -> bool {
        let mut viewer = self.viewer.write();
        match key {
            "s" | "Escape" => viewer.use_tool(Tool::Select),
            "g" => viewer.use_tool(Tool::Move),
            "r" => viewer.use_tool(Tool::Turn),
            "m" => viewer.use_tool(Tool::Measure),
            "f" => viewer.fit(None, true),
            "h" => viewer.hide_selected(),
            "x" => {
                let section = viewer.section();
                viewer.set_section(viewer::Section {
                    on: !section.on,
                    ..section
                });
            }
            _ => return false,
        }
        true
    }
}

/// A count, with commas.
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// The keys of the whole page, for as long as the studio is there.
fn use_keys(desk: Desk) {
    let pressed = use_callback(move |event: KeyboardEvent| {
        let target = event
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        let typing = "input:not([type=checkbox], [type=range]), select, textarea";
        if target.is_some_and(|target| target.matches(typing).unwrap_or(false))
            || event.ctrl_key()
            || event.meta_key()
            || event.alt_key()
        {
            return;
        }
        if desk.key(&event.key()) {
            event.prevent_default();
        }
    });
    let document = || js::window().document().expect("the window has a document");
    let listening = use_hook(|| {
        let heard = Closure::<dyn FnMut(_)>::new(move |event| pressed.call(event));
        let _ =
            document().add_event_listener_with_callback("keydown", heard.as_ref().unchecked_ref());
        Rc::new(heard)
    });
    use_drop(move || {
        let _ = document()
            .remove_event_listener_with_callback("keydown", (*listening).as_ref().unchecked_ref());
    });
}

/// The parameters of an address. A mangled link still leads to its design.
fn values(query: &Query) -> Value {
    let read = serde_json::from_str(&query.params).ok();
    read.filter(Value::is_object).unwrap_or_else(|| json!({}))
}

/// What there is to know of the printer. None of it is a Snapmaker U1.
fn printer() -> Value {
    json!({
        "properties": {
            "toolheads": {"type": "integer", "minimum": 1, "default": 4, "description": "How many filaments it prints at once."},
            "bed": {"type": "array", "items": {"type": "number", "minimum": 1}, "minItems": 3, "maxItems": 3, "default": [270, 270, 270], "description": "What it can print, in mm: x, y and z."},
            "nozzle": {"type": "number", "minimum": 0.1, "default": 0.4, "description": "Its nozzles’ diameter, in mm."},
        },
    })
}

#[component]
pub fn Studio(design: &'static Design, query: ReadSignal<Query>, go: Callback<Query>) -> Element {
    let engine = use_context::<Engine>();
    let params = use_memo(move || values(&query.read()));
    let mut before = use_hook(|| CopyValue::new(None::<Rc<Session>>));
    let planned = use_memo(move || {
        let build = engine.build.read().clone();
        let Some(build) = build else {
            return Planned::Loading;
        };
        // What was drawn with other parameters, or by another build, is no
        // use any more.
        if let Some(before) = before.take() {
            before.module.cancel();
        }
        let job = Job {
            project: design.generator.into(),
            params: params.read().clone(),
            printer: engine.draws_for(),
        };
        match Session::plan(build.module.clone(), job) {
            Ok(Ok(session)) => {
                let session = Rc::new(session);
                before.set(Some(session.clone()));
                Planned::Ready(session)
            }
            Ok(Err(invalid)) => Planned::Refused(invalid),
            Err(trouble) => Planned::Failed(trouble.to_string()),
        }
    });
    let shown = use_memo(move || {
        let Planned::Ready(session) = &*planned.read() else {
            return None;
        };
        let views = session.plan.views.iter().map(|view| Shown {
            name: view.name.clone(),
            about: view.description.clone(),
            is_view: true,
        });
        let objects = session.plan.objects.iter().map(|object| Shown {
            name: object.name.clone(),
            about: object.description.clone(),
            is_view: false,
        });
        let mut all = views.chain(objects);
        let asked = all.clone().find(|one| one.name == query.read().show);
        asked.or_else(|| all.next())
    });
    let desk = Desk {
        engine,
        design,
        viewer: use_signal(Viewer::default),
        planned,
        shown,
        printed: use_signal(|| false),
        status: use_signal(|| Said::good("Loading…")),
        stale: use_signal(|| true),
        changes: use_signal(|| None),
        pinned: use_signal(|| None),
        seen: use_hook(|| CopyValue::new(None)),
        work: use_hook(|| CopyValue::new(None)),
    };
    use_context_provider(|| desk);
    use_keys(desk);
    use_effect(move || {
        let (mut status, mut stale) = (desk.status, desk.stale);
        let said = match &*planned.read() {
            Planned::Loading => Said::good("Loading…"),
            Planned::Refused(_) => Said::good("These parameters can’t be made."),
            Planned::Failed(why) => Said::bad(why.clone()),
            Planned::Ready(_) => {
                desk.refresh();
                return;
            }
        };
        stale.set(true);
        status.set(said);
    });
    // The way it is looked at is kept, for when the page is loaded again.
    use_effect(move || {
        let viewer = desk.viewer.read();
        if !viewer.pieces().is_empty() {
            let mut look = engine.look;
            look.set(Some((design.generator.into(), viewer.looking())));
        }
    });
    use_drop(move || {
        if let Planned::Ready(session) = &*planned.peek() {
            session.module.cancel();
        }
    });

    let project = use_memo(move || {
        let build = engine.build.read();
        build
            .as_ref()
            .and_then(|build| build.project(design.generator).cloned())
    });
    let schema = use_memo(move || {
        project
            .read()
            .as_ref()
            .map_or_else(|| json!({}), |p| p.schema.clone())
    });
    let invalid = use_memo(move || match &*planned.read() {
        Planned::Refused(invalid) => Some(invalid.clone()),
        _ => None,
    });
    // What is wrong with no field in particular.
    let refused = use_memo(move || {
        let invalid = invalid.read();
        let invalid = invalid.as_ref()?;
        let told = form::has(&schema.read(), &invalid.field);
        let whole = [&invalid.field, &invalid.why].map(String::as_str);
        let whole: Vec<&str> = whole.into_iter().filter(|part| !part.is_empty()).collect();
        (!told).then(|| whole.join(": "))
    });
    let set = use_callback(move |params: Value| {
        let none = params.as_object().is_none_or(serde_json::Map::is_empty);
        go.call(Query {
            params: if none {
                String::new()
            } else {
                params.to_string()
            },
            ..query.peek().clone()
        });
    });
    let changed = params.read().as_object().is_some_and(|all| !all.is_empty());
    let about = project.read().as_ref().map(|p| p.description.clone());
    let status = desk.status.read();
    rsx! {
        div { id: "studio",
            aside { id: "left",
                section {
                    h1 { "{design.name}" }
                    p { id: "about", class: "quiet", {about} }
                }
                TuningList {}
                ShowPanel { query, go }
                section {
                    details {
                        summary { "Printer" }
                        div { id: "printer",
                            Form {
                                name: "printer",
                                schema: use_signal(printer),
                                values: engine.printer,
                                invalid: use_signal(|| None),
                                onchange: move |values| engine.set_printer(values),
                            }
                        }
                    }
                }
                section {
                    h2 {
                        "Parameters"
                        if changed {
                            button { id: "defaults", class: "small", onclick: move |_| set.call(json!({})), "Reset all" }
                        }
                    }
                    if let Some(refused) = refused() {
                        p { id: "refused", class: "problem", role: "alert", "{refused}" }
                    }
                    div { id: "params",
                        if project.read().is_some() {
                            Form { name: "param", schema, values: params, invalid, onchange: set }
                        }
                    }
                }
            }
            main {
                Tools {}
                div { id: "view", class: if (desk.stale)() { "stale" },
                    Canvas {
                        viewer: desk.viewer,
                        onfail: move |why| {
                            let mut status = desk.status;
                            status.set(Said::bad(why));
                        },
                    }
                    div { id: "status", role: "status", class: if status.bad { "bad" }, "{status.what}" }
                }
            }
            aside { id: "right",
                Exports {}
                SectionPanel {}
                Measured {}
                Changes {}
                Checks {}
                PieceList {}
            }
        }
    }
}

/// Picks the object or view to show.
#[component]
fn ShowPanel(query: ReadSignal<Query>, go: Callback<Query>) -> Element {
    let desk = use_context::<Desk>();
    let mut printed = desk.printed;
    let shown = desk.shown.read();
    let (views, objects): (Vec<String>, Vec<String>) = match desk.session() {
        Some(session) => (
            session
                .plan
                .views
                .iter()
                .map(|view| view.name.clone())
                .collect(),
            session
                .plan
                .objects
                .iter()
                .map(|object| object.name.clone())
                .collect(),
        ),
        None => return rsx! {},
    };
    let name = shown
        .as_ref()
        .map(|shown| shown.name.clone())
        .unwrap_or_default();
    let several = views.len() + objects.len() > 1;
    rsx! {
        section {
            h2 { "Show" }
            if several {
                select {
                    id: "show",
                    aria_label: "What to show",
                    value: "{name}",
                    onchange: move |event| {
                        go.call(Query {
                            show: event.value(),
                            ..query.peek().clone()
                        });
                    },
                    for (label , all) in [("Views", views), ("Objects", objects)] {
                        if !all.is_empty() {
                            optgroup { key: "{label}", label,
                                for one in all {
                                    option { key: "{one}", value: "{one}", selected: one == name, "{one}" }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(shown) = &*shown {
                p { id: "show-about", class: "quiet", "{shown.about}" }
                if !shown.is_view {
                    label { class: "check",
                        input {
                            id: "printed",
                            r#type: "checkbox",
                            checked: printed(),
                            onchange: move |event| printed.set(event.checked()),
                        }
                        "as it’s printed"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_have_commas() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1234567), "1,234,567");
    }
}
