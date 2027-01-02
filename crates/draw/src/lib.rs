//! The generator and its kernel, compiled to wasm for the page to draw with.
//!
//! The page is a wasm module of its own, `crates/page`. It loads this one
//! into workers, and on its own thread for what takes no time. This module
//! can then be replaced when a project's code changes, without the page
//! losing anything. `crates/wire` has what the two say to each other.
//!
//! A panic stops a wasm module for good, so whoever calls this has to load it
//! again after one.

mod answer;

use js_sys::{Array, ArrayBuffer, Uint8Array, WebAssembly};
use wasm_bindgen::prelude::*;
use web_sys::{DedicatedWorkerGlobalScope, MessageEvent, console};
use wire::{Call, Said};

/// The worker's own scope, if this is a worker.
fn worker() -> Option<DedicatedWorkerGlobalScope> {
    js_sys::global().dyn_into().ok()
}

/// Says something to the page, with the buffers that go with it. Those are
/// handed over rather than copied.
fn say(to: &DedicatedWorkerGlobalScope, said: &Said, buffers: &Array) {
    let text = serde_json::to_string(said).expect("this has only plain fields");
    let message = Array::of2(&text.into(), buffers);
    let handed: Array = buffers
        .iter()
        .map(|buffer| buffer.unchecked_into::<Uint8Array>().buffer())
        .collect();
    let _ = to.post_message_with_transfer(&message, &handed);
}

/// Runs once, as the module loads.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|panic| {
        console::error_1(&panic.to_string().into());
        // The module stops right after this, and what a browser then reports
        // says nothing of why.
        if let Some(worker) = worker() {
            say(&worker, &Said::Panicked(panic.to_string()), &Array::new());
        }
    }));
}

/// Adds a font file: a page has no system fonts, so text needs its own.
#[wasm_bindgen]
pub fn add_font(file: Vec<u8>) {
    generator::add_font(file);
}

fn answer(call: &str, buffers: &Array) -> Result<(String, Array), String> {
    let call: Call = serde_json::from_str(call).map_err(|e| e.to_string())?;
    let given: Vec<Uint8Array> = buffers.iter().map(JsCast::unchecked_into).collect();
    let made = Array::new();
    let reply = answer::answer(call, &given, &made)?;
    Ok((reply, made))
}

/// Answers a [`Call`]: its JSON and its buffers, and so is the answer.
#[wasm_bindgen]
pub fn call(call: &str, buffers: &Array) -> Result<Array, JsError> {
    let (reply, buffers) = answer(call, buffers).map_err(|why| JsError::new(&why))?;
    Ok(Array::of2(&reply.into(), &buffers))
}

/// Answers calls from the page for as long as this worker lasts. It is sent
/// each as `[call, buffers]`, and answers with a [`Said`] and its buffers.
#[wasm_bindgen]
pub fn work() {
    let Some(scope) = worker() else { return };
    let to = scope.clone();
    let heard = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let message: Array = event.data().unchecked_into();
        let call = message.get(0).as_string().unwrap_or_default();
        let (reply, buffers) = match answer(&call, &message.get(1).unchecked_into()) {
            Ok((reply, buffers)) => (Ok(reply), buffers),
            Err(why) => (Err(why), Array::new()),
        };
        let memory: WebAssembly::Memory = wasm_bindgen::memory().unchecked_into();
        let memory: ArrayBuffer = memory.buffer().unchecked_into();
        let memory = memory.byte_length() as usize;
        say(&to, &Said::Done { reply, memory }, &buffers);
    });
    scope.set_onmessage(Some(heard.as_ref().unchecked_ref()));
    // The worker listens until it is stopped.
    heard.forget();
    say(&scope, &Said::Ready, &Array::new());
}
