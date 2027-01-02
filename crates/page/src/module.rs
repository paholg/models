//! The module that draws, on threads of its own, so that a design's objects
//! are drawn side by side and the page never waits for one.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::{Rc, Weak};

use futures::channel::oneshot;
use js_sys::{Array, Function, Object, Reflect, Uint8Array, WebAssembly};
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{ErrorEvent, MessageEvent, Worker, WorkerOptions, WorkerType};
use wire::{Call, Said};

use crate::js;

/// Wasm memory never shrinks, so a worker that has grown past this many bytes
/// is replaced.
const LARGEST: usize = 600_000_000;
/// The most workers to have.
const MOST: usize = 8;

/// What a worker runs: it loads the module, which answers calls from then on.
const WORKER: &str = "
onmessage = ({ data: [glue, module, fonts] }) => {
  onmessage = null;
  const load = async () => {
    const it = await import(glue);
    it.initSync({ module });
    fonts.forEach((font) => it.add_font(font));
    it.work();
  };
  load().catch((error) => setTimeout(() => { throw error; }));
};";

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Trouble {
    /// Something else is wanted now. This is trouble for no one.
    #[error("cancelled")]
    Cancelled,
    #[error("it took over {0} s")]
    TooLong(u32),
    #[error("{0}")]
    Failed(String),
}

impl From<String> for Trouble {
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

pub struct Reply {
    text: String,
    pub buffers: Vec<Uint8Array>,
}

impl Reply {
    pub fn read<T: DeserializeOwned>(&self) -> Result<T, Trouble> {
        serde_json::from_str(&self.text).map_err(|e| Trouble::Failed(e.to_string()))
    }
}

fn buffers(all: &JsValue) -> Vec<Uint8Array> {
    let all: &Array = all.unchecked_ref();
    all.iter().map(JsCast::unchecked_into).collect()
}

struct Job {
    call: String,
    buffers: Array,
    /// How many seconds it may take, once it starts.
    limit: Option<u32>,
    reply: oneshot::Sender<Result<Reply, Trouble>>,
}

struct Thread {
    worker: Worker,
    ready: bool,
    job: Option<Job>,
    /// How many jobs it has had, to tell one from the next.
    jobs: u32,
    /// These are what the browser calls, so they last as long as it does.
    _heard: Closure<dyn FnMut(MessageEvent)>,
    _failed: Closure<dyn FnMut(ErrorEvent)>,
}

impl Drop for Thread {
    fn drop(&mut self) {
        self.worker.terminate();
    }
}

#[derive(Default)]
struct Pool {
    queue: VecDeque<Job>,
    threads: BTreeMap<u32, Thread>,
    /// How many threads there have been.
    made: u32,
}

/// One build of the module.
pub struct Module {
    /// The address of the JavaScript that calls it.
    glue: String,
    module: WebAssembly::Module,
    fonts: Array,
    /// The address of [`WORKER`].
    script: String,
    /// The module on the page's own thread.
    here: Function,
    pool: RefCell<Pool>,
    this: Weak<Self>,
}

/// Every font the projects set text in, as files.
pub async fn fonts() -> Result<Array, String> {
    let index = js::text(&js::fetched("fonts/index.json", None).await?).await?;
    let names: Vec<String> = serde_json::from_str(&index).map_err(|e| e.to_string())?;
    let files = names.iter().map(|name| async move {
        let url = format!("fonts/{}", js::encoded(name));
        js::bytes(&js::fetched(&url, None).await?).await
    });
    let files = futures::future::try_join_all(files).await?;
    Ok(files.into_iter().collect())
}

impl Module {
    /// Loads a build: the server has several, and a static host has one.
    pub async fn load(build: Option<&str>, fonts: &Array) -> Result<Rc<Self>, String> {
        let folder = match build {
            Some(build) => format!("wasm/{build}"),
            None => "wasm".into(),
        };
        // Workers have no address of their own to look from.
        let base = js::window().location().href().map_err(|e| js::said(&e))?;
        let url = |name: &str| {
            web_sys::Url::new_with_base(&format!("{folder}/{name}"), &base)
                .map(|url| url.href())
                .map_err(|e| js::said(&e))
        };
        let glue = url("draw.js")?;
        let compiling =
            WebAssembly::compile_streaming(&js::window().fetch_with_str(&url("draw_bg.wasm")?));
        let module = JsFuture::from(compiling).await.map_err(|e| js::said(&e))?;
        let module: WebAssembly::Module = module.unchecked_into();
        let calls = js::import(&glue).await?;
        let function = |name: &str| -> Result<Function, String> {
            let found = Reflect::get(&calls, &name.into()).map_err(|e| js::said(&e))?;
            found
                .dyn_into()
                .map_err(|_| format!("this build of the module has no {name}"))
        };
        let options = Object::new();
        Reflect::set(&options, &"module_or_path".into(), &module).map_err(|e| js::said(&e))?;
        let starting = function("default")?
            .call1(&JsValue::NULL, &options)
            .map_err(|e| js::said(&e))?;
        JsFuture::from(starting.unchecked_into::<js_sys::Promise>())
            .await
            .map_err(|e| js::said(&e))?;
        let add_font = function("add_font")?;
        for font in fonts.iter() {
            add_font
                .call1(&JsValue::NULL, &font)
                .map_err(|e| js::said(&e))?;
        }
        let here = function("call")?;
        let script = js::url_of(&WORKER.into(), "text/javascript")?;
        Ok(Rc::new_cyclic(|this| Self {
            glue,
            module,
            fonts: fonts.clone(),
            script,
            here,
            pool: RefCell::default(),
            this: this.clone(),
        }))
    }

    /// Answers a call right here, for what takes no time: listing projects,
    /// and what they make of their parameters.
    pub fn ask<T: DeserializeOwned>(&self, call: &Call) -> Result<T, Trouble> {
        let call = serde_json::to_string(call).map_err(|e| e.to_string())?;
        let reply = self
            .here
            .call2(&JsValue::NULL, &call.into(), &Array::new())
            .map_err(|e| js::said(&e))?;
        let reply: Array = reply.unchecked_into();
        Reply {
            text: reply.get(0).as_string().unwrap_or_default(),
            buffers: buffers(&reply.get(1)),
        }
        .read()
    }

    /// Has a thread answer a call. It is asked for at once, not when the
    /// answer is first waited for.
    pub fn run(
        &self,
        call: &Call,
        buffers: &[Uint8Array],
        limit: Option<u32>,
    ) -> impl Future<Output = Result<Reply, Trouble>> + use<> {
        let (reply, answer) = oneshot::channel();
        let call = serde_json::to_string(call).expect("a call has only plain fields");
        self.pool.borrow_mut().queue.push_back(Job {
            call,
            buffers: buffers.iter().collect(),
            limit,
            reply,
        });
        self.next();
        async move { answer.await.unwrap_or(Err(Trouble::Cancelled)) }
    }

    /// Gives what is asked for to threads that have nothing to do, and starts
    /// more of them if it takes more.
    fn next(&self) {
        let mut pool = self.pool.borrow_mut();
        let pool = &mut *pool;
        // No one waits for these any more.
        pool.queue.retain(|job| !job.reply.is_canceled());
        for (&id, thread) in &mut pool.threads {
            if !thread.ready || thread.job.is_some() {
                continue;
            }
            let Some(job) = pool.queue.pop_front() else {
                return;
            };
            let message = Array::of2(&job.call.as_str().into(), &job.buffers);
            thread.jobs += 1;
            if let Some(limit) = job.limit {
                self.stop_after(id, thread.jobs, limit);
            }
            // The buffers are copied, because another call may take them too.
            if let Err(error) = thread.worker.post_message(&message) {
                let _ = job.reply.send(Err(Trouble::Failed(js::said(&error))));
                continue;
            }
            thread.job = Some(job);
        }
        let cores = js::window().navigator().hardware_concurrency() as usize;
        let most = cores.saturating_sub(1).clamp(1, MOST);
        let starting = pool.threads.values().filter(|t| !t.ready).count();
        let more = pool.queue.len().saturating_sub(starting);
        for _ in 0..more.min(most.saturating_sub(pool.threads.len())) {
            pool.made += 1;
            match self.thread(pool.made) {
                Ok(thread) => {
                    pool.threads.insert(pool.made, thread);
                }
                Err(why) => {
                    if let Some(job) = pool.queue.pop_front() {
                        let _ = job.reply.send(Err(Trouble::Failed(why)));
                    }
                }
            }
        }
    }

    /// Stops a thread if it is still at the same job by then.
    fn stop_after(&self, id: u32, number: u32, limit: u32) {
        let this = self.this.clone();
        spawn_local(async move {
            js::sleep(limit.into()).await;
            let Some(this) = this.upgrade() else { return };
            let mut pool = this.pool.borrow_mut();
            let late = |t: &Thread| t.jobs == number && t.job.is_some();
            if pool.threads.get(&id).is_some_and(late)
                && let Some(job) = pool.threads.remove(&id).and_then(|mut t| t.job.take())
            {
                let _ = job.reply.send(Err(Trouble::TooLong(limit)));
            }
            drop(pool);
            this.next();
        });
    }

    fn thread(&self, id: u32) -> Result<Thread, String> {
        let options = WorkerOptions::new();
        options.set_type(WorkerType::Module);
        let worker = Worker::new_with_options(&self.script, &options).map_err(|e| js::said(&e))?;
        let this = self.this.clone();
        let heard = Closure::<dyn FnMut(_)>::new(move |event: MessageEvent| {
            if let Some(this) = this.upgrade() {
                this.heard(id, &event.data().unchecked_into());
            }
        });
        let this = self.this.clone();
        let failed = Closure::<dyn FnMut(_)>::new(move |event: ErrorEvent| {
            if let Some(this) = this.upgrade() {
                this.failed(id, &event.message());
            }
        });
        worker.set_onmessage(Some(heard.as_ref().unchecked_ref()));
        worker.set_onerror(Some(failed.as_ref().unchecked_ref()));
        let first = Array::of3(&self.glue.as_str().into(), &self.module, &self.fonts);
        worker.post_message(&first).map_err(|e| js::said(&e))?;
        Ok(Thread {
            worker,
            ready: false,
            job: None,
            jobs: 0,
            _heard: heard,
            _failed: failed,
        })
    }

    fn heard(&self, id: u32, message: &Array) {
        let text = message.get(0).as_string().unwrap_or_default();
        let said = serde_json::from_str(&text);
        let mut pool = self.pool.borrow_mut();
        let Some(thread) = pool.threads.get_mut(&id) else {
            return;
        };
        match said {
            Ok(Said::Ready) => thread.ready = true,
            Ok(Said::Done { reply, memory }) => {
                if let Some(job) = thread.job.take() {
                    let _ = job
                        .reply
                        .send(reply.map_err(Trouble::Failed).map(|text| Reply {
                            text,
                            buffers: buffers(&message.get(1)),
                        }));
                }
                if memory > LARGEST {
                    self.retire(&mut pool, id);
                }
            }
            Ok(Said::Panicked(why)) => {
                if let Some(job) = thread.job.take() {
                    let _ = job.reply.send(Err(Trouble::Failed(why)));
                }
                self.retire(&mut pool, id);
            }
            Err(error) => {
                if let Some(job) = thread.job.take() {
                    let _ = job.reply.send(Err(Trouble::Failed(error.to_string())));
                }
            }
        }
        drop(pool);
        self.next();
    }

    /// Stops a thread, once the browser has returned from calling it: the
    /// closure that is running is the thread's own.
    fn retire(&self, pool: &mut Pool, id: u32) {
        if let Some(thread) = pool.threads.remove(&id) {
            spawn_local(async move { drop(thread) });
        }
    }

    /// A thread stopped, or never started.
    fn failed(&self, id: u32, why: &str) {
        let mut pool = self.pool.borrow_mut();
        let Some(thread) = pool.threads.get_mut(&id) else {
            return;
        };
        let started = thread.ready;
        let job = thread.job.take();
        self.retire(&mut pool, id);
        // What was waiting for a thread that can't start would wait forever.
        let job = match started {
            true => job,
            false => pool.queue.pop_front(),
        };
        if let Some(job) = job {
            let _ = job.reply.send(Err(Trouble::Failed(why.into())));
        }
        drop(pool);
        self.next();
    }

    /// Forgets everything asked for. A call can't be interrupted, so the
    /// threads that are at one are stopped.
    pub fn cancel(&self) {
        let mut pool = self.pool.borrow_mut();
        // Whoever waits for one of these is told that it's cancelled, by its
        // sender being gone.
        pool.queue.clear();
        pool.threads.retain(|_, thread| thread.job.is_none());
    }

    /// Stops every thread. They start again if there is more to do.
    pub fn rest(&self) {
        let mut pool = self.pool.borrow_mut();
        pool.queue.clear();
        pool.threads.clear();
    }
}
