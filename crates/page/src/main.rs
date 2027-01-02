//! The models' page: a list of designs, and for each a studio to set it up,
//! draw it, look it over and export it in.
//!
//! The page doesn't draw designs itself. It loads `crates/draw`, a wasm module
//! of its own, to do that, so that a change to a design's code shows without
//! the page losing anything.

mod canvas;
mod engine;
mod form;
mod js;
mod list;
mod lists;
mod module;
mod panels;
mod route;
mod session;
mod studio;

use std::rc::Rc;

use dioxus::prelude::*;
use dioxus::web::{Config, HashHistory};

fn main() {
    // What is shown is all after the # in the address, because a static host
    // only serves addresses that it has a file for.
    let config = Config::new().history(Rc::new(HashHistory::new(false)));
    dioxus::LaunchBuilder::web().with_cfg(config).launch(App);
}

#[component]
fn App() -> Element {
    let engine = use_context_provider(engine::Engine::new);
    use_future(move || engine.follow());
    rsx! {
        Router::<route::Route> {}
    }
}
