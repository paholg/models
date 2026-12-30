//! The pages that lead to the designs.

use catalog::{CATEGORIES, Category, Project};
use dioxus::prelude::*;

use crate::engine::Engine;
use crate::route::{Query, Route, found, to_category, to_design, to_project};
use crate::studio::Studio;

/// What a design is, once the module that knows is loaded.
fn about(engine: Engine, generator: &str) -> String {
    let build = engine.build.read();
    let project = build.as_ref().and_then(|build| build.project(generator));
    project.map_or_else(String::new, |project| project.description.clone())
}

#[component]
fn Card(to: Route, name: String, about: String) -> Element {
    rsx! {
        li {
            Link { to, class: "card",
                h2 { "{name}" }
                p { class: "quiet", "{about}" }
            }
        }
    }
}

#[component]
pub fn Home() -> Element {
    let holds = |category: &Category| {
        let names: Vec<&str> = category.projects.iter().map(|p| p.name).collect();
        names.join(" · ")
    };
    rsx! {
        main { class: "list",
            h1 { "Models" }
            p { class: "quiet",
                "Things to print. Pick one, set it up, look it over, and take it to your slicer."
            }
            ul {
                for category in CATEGORIES {
                    Card {
                        key: "{category.slug}",
                        to: to_category(category),
                        name: category.name,
                        about: holds(category),
                    }
                }
            }
            footer { class: "quiet",
                a { href: "https://github.com/paholg/models", "Source and licenses" }
            }
        }
    }
}

#[component]
pub fn CategoryPage(category: String) -> Element {
    let engine = use_context::<Engine>();
    let Some(known) = Category::find(&category) else {
        return rsx! {
            Lost { rest: vec![category] }
        };
    };
    let holds = |project: &Project| match project.only() {
        Some(design) => about(engine, design.generator),
        None => {
            let names: Vec<&str> = project.designs.iter().map(|d| d.name).collect();
            names.join(" · ")
        }
    };
    rsx! {
        main { class: "list",
            h1 { "{known.name}" }
            ul {
                for project in known.projects {
                    Card {
                        key: "{project.slug}",
                        to: to_project(known, project),
                        name: project.name,
                        about: holds(project),
                    }
                }
            }
        }
    }
}

/// A project's designs, or its only one.
#[component]
pub fn ProjectPage(category: String, project: String, query: ReadSignal<Query>) -> Element {
    let engine = use_context::<Engine>();
    let known = found(&category, &project);
    let go = use_callback({
        let (category, project) = (category.clone(), project.clone());
        move |query| {
            navigator().replace(Route::ProjectPage {
                category: category.clone(),
                project: project.clone(),
                query,
            });
        }
    });
    let Some((category, project)) = known else {
        return rsx! {
            Lost { rest: vec![category, project] }
        };
    };
    if let Some(only) = project.only() {
        return rsx! {
            // As a list of one, so that another design gets a studio of its
            // own.
            for design in [only] {
                Studio { key: "{design.generator}", design, query, go }
            }
        };
    }
    rsx! {
        main { class: "list",
            h1 { "{project.name}" }
            ul {
                for design in project.designs {
                    Card {
                        key: "{design.slug}",
                        to: to_design(category, project, design),
                        name: design.name,
                        about: about(engine, design.generator),
                    }
                }
            }
        }
    }
}

#[component]
pub fn Lost(rest: Vec<String>) -> Element {
    let path = rest.join("/");
    rsx! {
        main { class: "list",
            h1 { "There is nothing here" }
            p { "No design is at {path}." }
            p {
                Link { to: Route::Home {}, "All models" }
            }
        }
    }
}
