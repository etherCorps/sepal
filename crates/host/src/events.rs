//! Events from Rust to JavaScript: `emit(name, value)` on an [`Events`]
//! handle, from any thread, and `on(name, fn)` from `sepal/native` in the
//! page and in the stem.
//!
//! Each runtime has a [`Sink`]: the names it listens for, a queue, and how
//! to wake it. The [`Hub`] knows every runtime's sink, weakly: a sink lives
//! as long as its runtime. An event nobody listens for is never queued. A
//! runtime is woken when its queue stops being empty, never on a timer
//! (invariant 7), and takes at most [`PER_TURN`] events a turn.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use serde::Serialize;

/// How much of one name's event JSON may wait in one runtime's queue.
/// Past it, its events are dropped and counted, and the count is
/// delivered where they would have been.
pub const LIMIT: usize = 1 << 20;

/// The most events a runtime takes in one turn: a long queue is delivered
/// over several, so that a burst does not hold up a frame.
pub const PER_TURN: usize = 64;

/// What [`Events::emit`] did with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Emitted {
    /// Queued for at least one runtime that listens for its name.
    Sent,
    /// No runtime listens for its name (yet, or any more): dropped.
    Unheard,
    /// Its name's queue is full in every runtime that listens for it:
    /// dropped, and counted for JavaScript.
    Full,
    /// The runtime the handle is aimed at has gone: dropped.
    Gone,
}

/// Sends events to JavaScript. Cheap to clone and `Send + Sync`: a command
/// moves one into the thread it starts, a plugin's setup keeps one.
#[derive(Clone)]
pub struct Events {
    hub: Arc<Hub>,
    /// The runtime that made the call; `None` for every runtime.
    to: Option<Weak<Sink>>,
    /// A plugin's handle sends `<plugin>.<name>`.
    prefix: Option<&'static str>,
}

impl Events {
    pub(crate) fn new(hub: Arc<Hub>, to: Option<Weak<Sink>>, prefix: Option<&'static str>) -> Self {
        Self { hub, to, prefix }
    }

    /// Send `value` as the event `name` (a plugin's handle puts its own name
    /// first: `change` is `watch.change`). From any thread; never blocks.
    pub fn emit(&self, name: &str, value: &impl Serialize) -> Emitted {
        match serde_json::to_string(value) {
            Ok(json) => self.emit_json(name, json),
            Err(error) => {
                eprintln!("[host] the event {name} is not JSON, and was dropped: {error}");
                Emitted::Unheard
            }
        }
    }

    fn emit_json(&self, name: &str, json: String) -> Emitted {
        let name = match self.prefix {
            Some(plugin) => format!("{plugin}.{name}"),
            None => name.to_owned(),
        };
        let sinks = match &self.to {
            Some(to) => match to.upgrade() {
                Some(sink) => vec![sink],
                None => return Emitted::Gone,
            },
            None => self.hub.sinks(),
        };
        let mut outcome = Emitted::Unheard;
        for sink in sinks {
            match sink.push(&name, &json) {
                Emitted::Sent => outcome = Emitted::Sent,
                Emitted::Full if outcome == Emitted::Unheard => outcome = Emitted::Full,
                _ => {}
            }
        }
        outcome
    }

    /// The runtime this handle is aimed at has gone (a dev reload replaced
    /// it, or it stopped). Never true for a handle to every runtime.
    pub fn is_closed(&self) -> bool {
        self.to.as_ref().is_some_and(|to| to.strong_count() == 0)
    }
}

/// Every runtime's sink, weakly. Shared by everything an `App` loads, so it
/// outlives a dev reload, as the plugins do.
#[derive(Default)]
pub struct Hub {
    sinks: Mutex<Vec<Weak<Sink>>>,
}

impl Hub {
    /// A sink for a new runtime, woken with `wake`. It is the runtime's to
    /// keep: dropped, it is gone for the hub and for the handles aimed at it.
    pub(crate) fn sink(&self, wake: impl Fn() + Send + Sync + 'static) -> Arc<Sink> {
        let sink = Arc::new(Sink {
            queue: Mutex::default(),
            wake: Box::new(wake),
            ended: Mutex::default(),
        });
        let mut sinks = self.sinks.lock().unwrap();
        sinks.retain(|sink| sink.strong_count() > 0);
        sinks.push(Arc::downgrade(&sink));
        sink
    }

    /// `name` to every runtime that listens, but `except` (the one whose
    /// change it is, as the web's `storage` event).
    pub(crate) fn broadcast(&self, name: &str, json: &str, except: Option<&Weak<Sink>>) {
        for sink in self.sinks() {
            if except.is_some_and(|except| std::ptr::eq(except.as_ptr(), Arc::as_ptr(&sink))) {
                continue;
            }
            sink.push(name, json);
        }
    }

    fn sinks(&self) -> Vec<Arc<Sink>> {
        self.sinks
            .lock()
            .unwrap()
            .iter()
            .filter_map(Weak::upgrade)
            .collect()
    }
}

/// One runtime's side: what it listens for, and what waits for it.
pub struct Sink {
    queue: Mutex<Queue>,
    wake: Box<dyn Fn() + Send + Sync>,
    /// What to do when the runtime has gone (`when_gone`).
    ended: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

/// The runtime has gone: what waited for that runs, on a thread of its
/// own. The last reference may be one an `emit` held for a moment, on a
/// thread that holds locks the work needs.
impl Drop for Sink {
    fn drop(&mut self) {
        let ended = std::mem::take(self.ended.get_mut().unwrap());
        if !ended.is_empty() {
            let _ = std::thread::Builder::new()
                .name("sepal-runtime-gone".into())
                .spawn(move || ended.into_iter().for_each(|run| run()));
        }
    }
}

#[derive(Default)]
struct Queue {
    entries: VecDeque<(String, Entry)>,
    names: HashMap<String, Share>,
}

/// One name's part of a queue.
#[derive(Default)]
struct Share {
    listening: bool,
    bytes: usize,
    /// The count of events dropped since the last one that got in, if any
    /// were: it is also in the queue, where they would have been.
    cut: Option<Arc<AtomicU64>>,
}

enum Entry {
    Event(String),
    Dropped(Arc<AtomicU64>),
}

impl Sink {
    /// Do `run` once this runtime has gone (a dev reload, its window
    /// closing, the stem stopping): what the host holds for it ends then.
    pub(crate) fn when_gone(&self, run: impl FnOnce() + Send + 'static) {
        self.ended.lock().unwrap().push(Box::new(run));
    }

    /// Start or stop listening for `name`.
    pub(crate) fn listen(&self, name: &str, listening: bool) {
        let mut queue = self.queue.lock().unwrap();
        queue.names.entry(name.to_owned()).or_default().listening = listening;
    }

    fn push(&self, name: &str, json: &str) -> Emitted {
        let mut guard = self.queue.lock().unwrap();
        let queue = &mut *guard;
        let was_empty = queue.entries.is_empty();
        let Some(share) = queue.names.get_mut(name).filter(|share| share.listening) else {
            return Emitted::Unheard;
        };
        if share.bytes >= LIMIT {
            if let Some(cut) = &share.cut {
                cut.fetch_add(1, Ordering::Relaxed);
            } else {
                let cut = Arc::new(AtomicU64::new(1));
                share.cut = Some(cut.clone());
                eprintln!(
                    "[host] events {name} are coming faster than the app takes them; the rest of this burst is dropped and counted"
                );
                queue
                    .entries
                    .push_back((name.to_owned(), Entry::Dropped(cut)));
            }
            return Emitted::Full;
        }
        share.bytes += json.len();
        share.cut = None;
        queue
            .entries
            .push_back((name.to_owned(), Entry::Event(json.to_owned())));
        drop(guard);
        if was_empty {
            (self.wake)();
        }
        Emitted::Sent
    }

    /// Up to [`PER_TURN`] events, in order, as the payloads `__sb.event`
    /// takes: `[name, value]`, or `[name, null, dropped]` for a cut. Wakes
    /// the runtime again when more are left.
    pub(crate) fn take(&self) -> Vec<String> {
        let mut guard = self.queue.lock().unwrap();
        let queue = &mut *guard;
        let count = queue.entries.len().min(PER_TURN);
        let mut taken = Vec::with_capacity(count);
        for (name, entry) in queue.entries.drain(..count) {
            let quoted = serde_json::to_string(&name).unwrap_or_default();
            let share = queue.names.get_mut(&name);
            taken.push(match entry {
                Entry::Event(json) => {
                    if let Some(share) = share {
                        share.bytes -= json.len();
                    }
                    format!("[{quoted},{json}]")
                }
                Entry::Dropped(cut) => {
                    // Delivered: later drops start a count of their own.
                    if let Some(share) = share
                        && share
                            .cut
                            .as_ref()
                            .is_some_and(|open| Arc::ptr_eq(open, &cut))
                    {
                        share.cut = None;
                    }
                    format!("[{quoted},null,{}]", cut.load(Ordering::Relaxed))
                }
            });
        }
        let more = !queue.entries.is_empty();
        drop(guard);
        if more {
            (self.wake)();
        }
        taken
    }
}
