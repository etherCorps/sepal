//! The stem: the app's server code, on a JavaScript runtime of its own, on a
//! thread of its own. It starts at launch when `app.json` says `server:
//! true`, and runs `_server/index.js`, which hands `serve()` (`sepal/stem`)
//! a handler that takes a `Request` and returns a `Response`.
//!
//! The thread blocks on its channel ([`Message`]): requests from the page,
//! answers to its own host calls, storage changes, cancelled responses, and
//! `Stop`. While a timer of its own is pending it waits until that timer is
//! due, and otherwise for as long as nothing arrives: no polling. Its clock
//! is the host's, as the page's is (`performance.now()`, timers).
//!
//! It can do what the page can, through the same `Api` and the same
//! manifest, and nothing else: host calls are all it gets, and it loads
//! modules only from `_server/`, plus `node:async_hooks`. Calls that need the
//! window (window controls, dialogs, the clipboard, the updater) run on the
//! main thread, in the document's turn ([`MainCall`]); their answers come
//! back on this channel.
//!
//! A response streams: the head, then each chunk as the handler's body
//! gives it, which the page reads as it comes (`http.read`). A chunk made
//! only of server-sent-event comments (`: keep-alive`) is dropped here, so
//! that a stream kept open does not wake the page.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::task::Waker;
use std::thread::JoinHandle;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};

use crate::api::Api;
use crate::js::{HostCall, JsEngine};
use crate::net::AppFolder;

/// The server code's entry module.
pub const ENTRY: &str = "http://app.localhost/_server/index.js";

/// The one Node builtin there is, for server code: `AsyncLocalStorage`.
/// The host has it, rather than `sepal/stem`: a bundle's imports run before
/// its own code, so nothing the bundle sets up could be there in time.
pub const ASYNC_HOOKS: &str = "node:async_hooks";
pub(crate) const ASYNC_HOOKS_MODULE: &str = concat!(
    include_str!("../../../packages/sepal/src/async-context.js"),
    "\nexport default { AsyncLocalStorage };\n"
);

/// What reaches the stem's thread.
pub enum Message {
    /// A request from the page (or the stem's own `fetch`) to the app's origin.
    Request(Request),
    /// The answer to one of the stem's host calls.
    Answer(u32, Result<String, String>),
    /// Changes the page made to a store the stem can read, as JSON
    /// `[[key, value or null], …]`. Sent in the order of the page's calls,
    /// so a request the page makes after a change sees it.
    Storage(String),
    /// The page stopped reading this response.
    Cancel(u64),
    /// The app is quitting, or its last window closed.
    Stop,
}

pub struct Request {
    /// Chosen by the sender, so it can cancel the response later.
    pub id: u64,
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// Where the response goes: a head, then its body.
    pub reply: Sender<Reply>,
}

/// A response from the stem, in parts, as it is made.
pub enum Reply {
    Head {
        status: u16,
        status_text: String,
        headers: Vec<(String, String)>,
    },
    Data(Vec<u8>),
    End,
    Fail(String),
}

/// A call from the stem that runs on the main thread, and where its answer goes.
pub struct MainCall {
    pub call: HostCall,
    pub reply: Sender<Message>,
}

/// How the stem reaches the main thread: the document's queue for
/// [`MainCall`]s, and the waker of its event loop (blitz-shell's proxy), once
/// there is one.
#[derive(Clone)]
pub struct MainThread {
    pub calls: Sender<MainCall>,
    pub waker: Arc<Mutex<Option<Waker>>>,
}

/// What a test can see of the stem from outside.
#[derive(Default)]
pub struct Status {
    wakes: AtomicUsize,
    running: AtomicBool,
}

impl Status {
    /// How often the thread has woken up since it started.
    pub fn wakes(&self) -> usize {
        self.wakes.load(Ordering::SeqCst)
    }

    pub fn running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

/// The running stem. Dropping the last handle stops it.
pub struct Stem {
    sender: Sender<Message>,
    thread: Mutex<Option<JoinHandle<()>>>,
    status: Arc<Status>,
}

impl Stem {
    /// Start the server code of the app in `folder` on a thread.
    pub fn start(
        folder: &AppFolder,
        api: Arc<Api>,
        main: MainThread,
        dev: bool,
    ) -> Result<Arc<Self>, String> {
        let (sender, inbox) = mpsc::channel();
        let status = Arc::new(Status::default());
        status.running.store(true, Ordering::SeqCst);
        let server = folder.server_code();
        let me = sender.clone();
        let seen = status.clone();
        // As much stack as the UI thread: the engine takes 4 MB of it for scripts.
        let thread = std::thread::Builder::new()
            .name("sepal-stem".into())
            .stack_size(8 << 20)
            .spawn(move || {
                run(server, &api, &main, &me, &inbox, &seen, dev);
                seen.running.store(false, Ordering::SeqCst);
            })
            .map_err(|e| format!("cannot start the server code: {e}"))?;
        Ok(Arc::new(Self {
            sender,
            thread: Mutex::new(Some(thread)),
            status,
        }))
    }

    pub fn sender(&self) -> Sender<Message> {
        self.sender.clone()
    }

    pub fn status(&self) -> Arc<Status> {
        self.status.clone()
    }

    /// Stop the thread, once it has finished what it is doing.
    pub fn stop(&self) {
        let _ = self.sender.send(Message::Stop);
        if let Some(thread) = self.thread.lock().unwrap().take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Stem {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Calls that need the window, or what only the document has (the updater).
fn on_main_thread(name: &str) -> bool {
    matches!(
        name.split_once('.').map_or(name, |(group, _)| group),
        "window" | "dialog" | "clipboard" | "updater"
    )
}

/// A response on its way to the page.
struct Pending {
    reply: Sender<Reply>,
    /// `text/event-stream`: keep-alive comments are dropped.
    events: bool,
    /// The body so far ends where an event ends (or nothing was sent yet).
    at_boundary: bool,
}

fn run(
    folder: AppFolder,
    api: &Arc<Api>,
    main: &MainThread,
    me: &Sender<Message>,
    inbox: &Receiver<Message>,
    status: &Status,
    dev: bool,
) {
    let js = match JsEngine::new() {
        Ok(js) => js,
        Err(error) => {
            eprintln!("[stem] the server code cannot run: {error}");
            return fail_all(inbox, &format!("the app's server code cannot run: {error}"));
        }
    };
    let folder = Arc::new(folder);
    let modules = folder.clone();
    js.set_modules(
        Box::new(move |url| match url {
            ASYNC_HOOKS => Ok(ASYNC_HOOKS_MODULE.to_owned()),
            _ => modules.module(url),
        }),
        Some(crate::bytecode::finder(folder, dev)),
    );
    if let Err(error) = js.run_module(ENTRY, None) {
        eprintln!("[stem] the server code did not start: {error}");
    }
    // sk-server-spike: a module that throws while it runs only rejects its
    // promise, which nothing reports before `__sb` exists. Ask again.
    if js.eval_string("typeof globalThis.__sb?.request").as_deref() != Ok("function") {
        let _ = js.eval(&format!(
            "globalThis.__why = 'pending'; import('{ENTRY}').then(() => (__why = 'loaded'), (e) => (__why = String(e) + '\\n' + (e && e.stack)))"
        ));
        js.run_jobs();
        eprintln!(
            "[stem] the server code did not start: {}",
            js.eval_string("String(globalThis.__why)").unwrap_or_default()
        );
    }

    let mut pending: HashMap<u64, Pending> = HashMap::new();
    handle_calls(&js, api, main, me, &mut pending);
    loop {
        // Read last, after the calls: what they answered may have set timers.
        let wait = js
            .next_timer()
            .map(|at| Duration::from_millis((at - js.now()).max(0.0).ceil() as u64));
        let message = match wait {
            Some(wait) => match inbox.recv_timeout(wait) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            },
            None => match inbox.recv() {
                Ok(message) => Some(message),
                Err(_) => break,
            },
        };
        status.wakes.fetch_add(1, Ordering::SeqCst);
        // sk-server-spike: each wake-up and what caused it.
        if crate::document::trace_enabled() {
            let why = match &message {
                None => "a timer".to_owned(),
                Some(Message::Request(request)) => format!("a request, {} {}", request.method, request.url),
                Some(Message::Answer(id, _)) => format!("the answer to call {id}"),
                Some(Message::Storage(_)) => "a storage change".to_owned(),
                Some(Message::Cancel(id)) => format!("a cancel of response {id}"),
                Some(Message::Stop) => "stop".to_owned(),
            };
            let wall = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_micros());
            eprintln!("[trace] stem {wall} woke for {why}");
        }
        match message {
            // A timer is due.
            None => {}
            Some(Message::Stop) => break,
            Some(Message::Request(request)) => deliver(&js, request, &mut pending),
            Some(Message::Answer(id, result)) => js.resolve_call(id, result),
            Some(Message::Storage(changes)) => {
                js.deliver("storage", &changes);
            }
            Some(Message::Cancel(id)) => {
                // Dropping the reply ends a read the page is waiting in.
                if pending.remove(&id).is_some() {
                    js.deliver("cancel", &id.to_string());
                }
            }
        }
        js.run_timers();
        handle_calls(&js, api, main, me, &mut pending);
    }
}

/// Answer every request that arrives with `why`, until the stem is stopped.
fn fail_all(inbox: &Receiver<Message>, why: &str) {
    for message in inbox {
        match message {
            Message::Request(request) => {
                let _ = request.reply.send(Reply::Fail(why.to_owned()));
            }
            Message::Stop => return,
            _ => {}
        }
    }
}

/// Hand a request to the server code.
fn deliver(js: &JsEngine, request: Request, pending: &mut HashMap<u64, Pending>) {
    let body = request.body.as_ref().map(|body| BASE64.encode(body));
    let payload = json!({
        "id": request.id,
        "method": request.method,
        "url": request.url,
        "headers": request.headers,
        "body": body,
    })
    .to_string();
    pending.insert(
        request.id,
        Pending {
            reply: request.reply,
            events: false,
            at_boundary: true,
        },
    );
    if !js.deliver("request", &payload)
        && let Some(waiting) = pending.remove(&request.id)
    {
        let _ = waiting.reply.send(Reply::Fail(
            "the app's server code is not running (see the errors it logged)".into(),
        ));
    }
}

/// Start what the server code asked for, until it asks for nothing more:
/// an answer given at once can lead to the next call.
fn handle_calls(
    js: &JsEngine,
    api: &Arc<Api>,
    main: &MainThread,
    me: &Sender<Message>,
    pending: &mut HashMap<u64, Pending>,
) {
    loop {
        let calls = js.take_calls();
        if calls.is_empty() {
            return;
        }
        for call in calls {
            if let Some(action) = call.name.strip_prefix("stem.") {
                let result = respond(action, &call.args, pending);
                js.resolve_call(call.id, result);
            } else if on_main_thread(&call.name) {
                let id = call.id;
                let reply = me.clone();
                if main.calls.send(MainCall { call, reply }).is_ok() {
                    if let Some(waker) = &*main.waker.lock().unwrap() {
                        waker.wake_by_ref();
                    }
                } else {
                    js.resolve_call(
                        id,
                        Err("the app has no window open: its last window was closed".into()),
                    );
                }
            } else {
                match api.call(&call.name, &call.args) {
                    Ok(work) => {
                        let (id, me) = (call.id, me.clone());
                        crate::api::spawn(&call.name, work, move |result| {
                            let _ = me.send(Message::Answer(id, result));
                        });
                    }
                    Err(refusal) => js.resolve_call(call.id, Err(refusal)),
                }
            }
        }
    }
}

/// A part of a response from the server code: `stem.head`, `stem.chunk`,
/// `stem.end`, `stem.fail`.
fn respond(
    action: &str,
    args: &str,
    pending: &mut HashMap<u64, Pending>,
) -> Result<String, String> {
    let args: Value = serde_json::from_str(args).map_err(|e| format!("stem.{action}: {e}"))?;
    let id = args["id"].as_u64().ok_or("a response needs an id")?;
    let gone = || "the page stopped waiting for this response".to_owned();
    match action {
        "head" => {
            let waiting = pending.get_mut(&id).ok_or_else(gone)?;
            let headers: Vec<(String, String)> = args["headers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|pair| {
                    Some((pair[0].as_str()?.to_owned(), pair[1].as_str()?.to_owned()))
                })
                .collect();
            waiting.events = headers.iter().any(|(name, value)| {
                name.eq_ignore_ascii_case("content-type")
                    && value.trim_start().starts_with("text/event-stream")
            });
            let head = Reply::Head {
                status: args["status"]
                    .as_u64()
                    .and_then(|s| u16::try_from(s).ok())
                    .unwrap_or(200),
                status_text: args["status_text"].as_str().unwrap_or("").to_owned(),
                headers,
            };
            if waiting.reply.send(head).is_err() {
                pending.remove(&id);
                return Err(gone());
            }
        }
        "chunk" => {
            let waiting = pending.get_mut(&id).ok_or_else(gone)?;
            let chunk = BASE64
                .decode(args["chunk"].as_str().unwrap_or(""))
                .map_err(|_| "stem.chunk: the chunk is not base64")?;
            if waiting.events {
                // `: keep-alive` and its like, between events: the page would
                // wake for nothing. Inside an event, a comment line is followed by
                // the blank line that ends the event, which must get through.
                if waiting.at_boundary && only_comments(&chunk) {
                    return Ok("null".into());
                }
                waiting.at_boundary = chunk.ends_with(b"\n\n") || chunk.ends_with(b"\r\n\r\n");
            }
            if waiting.reply.send(Reply::Data(chunk)).is_err() {
                pending.remove(&id);
                return Err(gone());
            }
        }
        "end" => {
            if let Some(waiting) = pending.remove(&id) {
                let _ = waiting.reply.send(Reply::End);
            }
        }
        "fail" => {
            if let Some(waiting) = pending.remove(&id) {
                let message = args["message"].as_str().unwrap_or("the server code failed");
                let _ = waiting.reply.send(Reply::Fail(message.to_owned()));
            }
        }
        _ => return Err(format!("this host has no call named stem.{action}")),
    }
    Ok("null".into())
}

/// Server-sent-event comment lines and the blank line that ends them, and
/// nothing else.
fn only_comments(chunk: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(chunk) else {
        return false;
    };
    let Some(lines) = text
        .strip_suffix("\r\n\r\n")
        .or_else(|| text.strip_suffix("\n\n"))
    else {
        return false;
    };
    lines
        .split('\n')
        .all(|line| line.trim_end_matches('\r').starts_with(':'))
}

#[cfg(test)]
mod tests {
    use super::only_comments;

    #[test]
    fn only_keep_alive_comments_count_as_comments() {
        assert!(only_comments(b": keep-alive\n\n"));
        assert!(only_comments(b": one\n: two\r\n\r\n"));
        assert!(!only_comments(b"data: 1\n\n"));
        assert!(!only_comments(b": keep-alive\ndata: 1\n\n"));
        // Not ended by a blank line: part of something else.
        assert!(!only_comments(b": keep-alive\n"));
        assert!(!only_comments(b"\n\n"));
    }
}
