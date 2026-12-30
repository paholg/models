//! The addresses of the page's parts, and what is around each: the way back
//! up to the front page, and any trouble there is.

#![expect(
    unreachable_code,
    reason = "the router's macro writes a return after a route that takes any address"
)]

use std::fmt;

use catalog::{Category, Design, Project};
use dioxus::prelude::*;

use crate::engine::Engine;
use crate::js;
use crate::lists::{CategoryPage, Home, Lost, ProjectPage};
use crate::studio::Studio;

#[derive(Debug, Clone, PartialEq, Routable)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Frame)]
    #[route("/")]
    Home {},
    #[route("/:category")]
    CategoryPage { category: String },
    #[route("/:category/:project?:..query")]
    ProjectPage { category: String, project: String, query: Query },
    #[route("/:category/:project/:design?:..query")]
    DesignPage { category: String, project: String, design: String, query: Query },
    #[route("/:..rest")]
    Lost { rest: Vec<String> },
}

/// How a design is set up, as its address has it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Query {
    /// The object or view to show, or nothing for the first.
    pub show: String,
    /// The parameters that differ from their defaults, as JSON, or nothing if
    /// none do.
    pub params: String,
}

impl From<&str> for Query {
    fn from(text: &str) -> Self {
        let mut query = Self::default();
        for (name, value) in text.split('&').filter_map(|pair| pair.split_once('=')) {
            match name {
                "show" => query.show = js::decoded(value),
                "params" => query.params = js::decoded(value),
                _ => {}
            }
        }
        query
    }
}

impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields = [("show", &self.show), ("params", &self.params)];
        let given = fields.iter().filter(|(_, value)| !value.is_empty());
        for (i, (name, value)) in given.enumerate() {
            let and = if i == 0 { "" } else { "&" };
            write!(f, "{and}{name}={}", js::encoded(value))?;
        }
        Ok(())
    }
}

/// What an address leads to in the catalog.
pub fn found(category: &str, project: &str) -> Option<(&'static Category, &'static Project)> {
    let category = Category::find(category)?;
    Some((category, category.project(project)?))
}

pub fn to_category(category: &Category) -> Route {
    Route::CategoryPage {
        category: category.slug.into(),
    }
}

pub fn to_project(category: &Category, project: &Project) -> Route {
    Route::ProjectPage {
        category: category.slug.into(),
        project: project.slug.into(),
        query: Query::default(),
    }
}

pub fn to_design(category: &Category, project: &Project, design: &Design) -> Route {
    Route::DesignPage {
        category: category.slug.into(),
        project: project.slug.into(),
        design: design.slug.into(),
        query: Query::default(),
    }
}

/// The parts of the page that lead to this one, and it, by their names.
fn trail(route: &Route) -> Vec<(&'static str, Route)> {
    let mut trail = vec![("Models", Route::Home {})];
    let (category, project, design) = match route {
        Route::Home {} | Route::Lost { .. } => return trail,
        Route::CategoryPage { category } => (category, None, None),
        Route::ProjectPage {
            category, project, ..
        } => (category, Some(project), None),
        Route::DesignPage {
            category,
            project,
            design,
            ..
        } => (category, Some(project), Some(design)),
    };
    let Some(category) = Category::find(category) else {
        return trail;
    };
    trail.push((category.name, to_category(category)));
    let Some(project) = project.and_then(|slug| category.project(slug)) else {
        return trail;
    };
    trail.push((project.name, to_project(category, project)));
    if let Some(design) = design.and_then(|slug| project.design(slug)) {
        trail.push((design.name, to_design(category, project, design)));
    }
    trail
}

#[component]
fn Frame() -> Element {
    let engine = use_context::<Engine>();
    let route = use_route::<Route>();
    let mut trail = trail(&route);
    let here = trail.pop().map_or("Models", |(name, _)| name);
    let title = match trail.is_empty() {
        true => here.to_string(),
        false => format!("{here} · Models"),
    };
    rsx! {
        document::Title { "{title}" }
        header { id: "top",
            nav { aria_label: "Breadcrumbs",
                ol {
                    for (name , to) in trail {
                        li { key: "{name}",
                            Link { to, "{name}" }
                        }
                    }
                    li { aria_current: "page", "{here}" }
                }
            }
            if (engine.building)() {
                span { class: "quiet", role: "status", "Building…" }
            }
        }
        if let Some(trouble) = &*engine.trouble.read() {
            pre { id: "trouble", role: "alert", "{trouble}" }
        }
        Outlet::<Route> {}
    }
}

/// One design of a project that has several.
#[component]
fn DesignPage(
    category: String,
    project: String,
    design: String,
    query: ReadSignal<Query>,
) -> Element {
    let known = found(&category, &project);
    let Some(known) = known.and_then(|(_, project)| project.design(&design)) else {
        return rsx! {
            Lost { rest: vec![category, project, design] }
        };
    };
    let go = use_callback(move |query| {
        navigator().replace(Route::DesignPage {
            category: category.clone(),
            project: project.clone(),
            design: design.clone(),
            query,
        });
    });
    rsx! {
        // As a list of one, so that another design gets a studio of its own.
        for design in [known] {
            Studio { key: "{design.generator}", design, query, go }
        }
    }
}
