//! What the page needs of the browser that Dioxus has nothing for.

use bytemuck::Pod;
use js_sys::{Array, Function, Promise, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, RequestInit, Response, Storage, Url};

pub fn window() -> web_sys::Window {
    web_sys::window().expect("the page has a window")
}

/// What an error thrown by JavaScript says.
pub fn said(error: &JsValue) -> String {
    match error.dyn_ref::<js_sys::Error>() {
        Some(error) => error.message().into(),
        None => error.as_string().unwrap_or_else(|| format!("{error:?}")),
    }
}

/// Loads a JavaScript module.
pub async fn import(url: &str) -> Result<JsValue, String> {
    // wasm-bindgen has no way to import a module by an address made here.
    let import = Function::new_with_args("url", "return import(url)");
    let loading = import
        .call1(&JsValue::NULL, &url.into())
        .map_err(|e| said(&e))?;
    JsFuture::from(loading.unchecked_into::<Promise>())
        .await
        .map_err(|e| said(&e))
}

/// The answer to a request, if it's a good one. What the server says of a bad
/// one is the error.
pub async fn fetched(url: &str, body: Option<&Uint8Array>) -> Result<Response, String> {
    let how = RequestInit::new();
    if let Some(body) = body {
        how.set_method("POST");
        how.set_body(body);
    }
    let reply = JsFuture::from(window().fetch_with_str_and_init(url, &how))
        .await
        .map_err(|e| said(&e))?;
    let reply: Response = reply.unchecked_into();
    if reply.ok() {
        return Ok(reply);
    }
    let status = reply.status();
    Err(match text(&reply).await {
        Ok(text) if !text.is_empty() => text,
        _ => format!("{url}: the server said {status}"),
    })
}

pub async fn text(reply: &Response) -> Result<String, String> {
    let text = reply.text().map_err(|e| said(&e))?;
    let text = JsFuture::from(text).await.map_err(|e| said(&e))?;
    Ok(text.as_string().unwrap_or_default())
}

pub async fn bytes(reply: &Response) -> Result<Uint8Array, String> {
    let buffer = reply.array_buffer().map_err(|e| said(&e))?;
    let buffer = JsFuture::from(buffer).await.map_err(|e| said(&e))?;
    Ok(Uint8Array::new(&buffer))
}

pub async fn sleep(seconds: f64) {
    let waiting = Promise::new(&mut |done, _| {
        let ms = (1000.0 * seconds) as i32;
        // It only fails with a function that isn't one.
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    });
    let _ = JsFuture::from(waiting).await;
}

/// The numbers that a buffer holds.
pub fn numbers<T: Pod>(bytes: &Uint8Array) -> Vec<T> {
    let mut all = vec![T::zeroed(); bytes.length() as usize / size_of::<T>()];
    bytes.copy_to(bytemuck::cast_slice_mut(&mut all));
    all
}

/// A URL for something that is only in memory.
pub fn url_of(part: &JsValue, kind: &str) -> Result<String, String> {
    let bag = BlobPropertyBag::new();
    bag.set_type(kind);
    Blob::new_with_u8_array_sequence_and_options(&Array::of1(part), &bag)
        .and_then(|blob| Url::create_object_url_with_blob(&blob))
        .map_err(|e| said(&e))
}

/// Has the browser save a file.
pub fn download(name: &str, bytes: &Uint8Array) -> Result<(), String> {
    let url = url_of(bytes, "application/octet-stream")?;
    let document = window().document().expect("the window has a document");
    let link: HtmlAnchorElement = document
        .create_element("a")
        .map_err(|e| said(&e))?
        .unchecked_into();
    link.set_href(&url);
    link.set_download(name);
    link.click();
    wasm_bindgen_futures::spawn_local(async move {
        // The browser may not have started to read it yet.
        sleep(60.0).await;
        let _ = Url::revoke_object_url(&url);
    });
    Ok(())
}

/// What this browser keeps of the page, until it is closed or for good.
pub fn session() -> Option<Storage> {
    window().session_storage().ok().flatten()
}

pub fn local() -> Option<Storage> {
    window().local_storage().ok().flatten()
}

/// `text` as a part of an address.
pub fn encoded(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

pub fn decoded(text: &str) -> String {
    js_sys::decode_uri_component(text).map_or_else(|_| text.into(), Into::into)
}

/// Seconds since the page loaded.
pub fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now() / 1000.0)
}
