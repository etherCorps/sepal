//! File watching for Sepal apps: `watch(path, { recursive }, callback)` in
//! JavaScript (the `sepal-watch` npm package), on notify's own backends,
//! FSEvents on macOS and inotify on Linux. Gated by `permissions.watch`,
//! scoped like `fs`.
//!
//! Nothing here runs on a timer (Sepal's invariant 7). Changed paths collect
//! in a set per watch (`Pending`). The first change into a set that is not
//! signalled sends one event, `watch.changed`; JavaScript takes the whole
//! batch with `watch.take`, which empties the set and decides what each
//! path became, against what the watch knew was there (`Known::settle`).
//! However many changes come while the app is busy, they cost one wake-up
//! and one entry per path.
//!
//! ```rust,ignore
//! sepal::App::new().plugin(sepal_watch::init()).run()
//! ```

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use sepal::{Call, Emitted, Plugin};
use serde::Deserialize;
use serde_json::{Value, json};

/// The most paths a batch keeps. Past it, the batch is `{ rescan: true }`:
/// re-read the folder, as after inotify's or FSEvents' own overflow.
pub const LIMIT: usize = 10_000;

/// One watch's changes since JavaScript last took them: the paths touched.
/// What happened to each is decided when it is taken, from what the watch
/// knew was there and what is there then (`Known::settle`). The OS's own
/// event kinds are not used for it: FSEvents reports a path's flags
/// together, with history (a file created minutes ago comes with
/// `created` on every later write), in an order that says nothing about
/// what happened first.
#[derive(Default)]
struct Pending {
    touched: BTreeSet<PathBuf>,
    rescan: bool,
    error: Option<String>,
    /// `watch.changed` was sent (and queued) for what is here.
    signalled: bool,
}

/// Whether `path`, under `root`, is in a folder (or is a file) whose name
/// the watch ignores (`node_modules`, `target`, `.git`).
fn ignored(root: &Path, path: &Path, ignore: &[String]) -> bool {
    !ignore.is_empty()
        && path.strip_prefix(root).is_ok_and(|inside| {
            inside
                .components()
                .any(|part| ignore.iter().any(|name| part.as_os_str() == name.as_str()))
        })
}

impl Pending {
    fn add(&mut self, event: Event, root: &Path, ignore: &[String]) {
        if event.need_rescan() {
            self.touched.clear();
            self.rescan = true;
            return;
        }
        if self.rescan || matches!(event.kind, EventKind::Access(_)) {
            return;
        }
        for path in event.paths {
            // What is inside, not the folder's own metadata; and not what
            // the watch ignores.
            if path == root || ignored(root, &path, ignore) {
                continue;
            }
            self.touched.insert(path);
            if self.touched.len() > LIMIT {
                self.touched.clear();
                self.rescan = true;
                return;
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.touched.is_empty() && !self.rescan && self.error.is_none()
    }
}

/// What a watch knows is under its folder: listed when it starts, and kept
/// up as changes are taken. About 300 bytes a path: this repository's
/// checkout, 330,000 entries with `node_modules` and the cargo targets,
/// took 2 s and 98 MB, hence `ignore`.
struct Known {
    root: PathBuf,
    recursive: bool,
    ignore: Vec<String>,
    paths: BTreeSet<PathBuf>,
}

impl Known {
    fn list(root: &Path, recursive: bool, ignore: Vec<String>) -> Self {
        let mut known = Known {
            root: root.to_owned(),
            recursive,
            ignore,
            paths: BTreeSet::new(),
        };
        known.relist();
        known
    }

    /// List the folder again, as at the start and after a rescan.
    fn relist(&mut self) {
        self.paths.clear();
        let mut folders = vec![self.root.clone()];
        while let Some(folder) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                if self
                    .ignore
                    .iter()
                    .any(|name| entry.file_name() == name.as_str())
                {
                    continue;
                }
                let path = entry.path();
                // Not into symlinked folders: they lead out of what was allowed.
                if self.recursive && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(path.clone());
                }
                self.paths.insert(path);
            }
        }
    }

    /// What happened to `path`, for JavaScript: what it would find now,
    /// against what it was last told. A save (renamed over, or deleted and
    /// written again) is a `modify`; a temporary file that came and went is
    /// nothing.
    fn settle(&mut self, path: PathBuf) -> Option<&'static str> {
        let exists = path.symlink_metadata().is_ok();
        let known = self.paths.contains(&path);
        match (known, exists) {
            (true, true) => Some("modify"),
            (false, true) => {
                self.paths.insert(path);
                Some("create")
            }
            (true, false) => {
                // A folder that went takes what was in it.
                let inside: Vec<PathBuf> = self
                    .paths
                    .range(path.clone()..)
                    .take_while(|known| known.starts_with(&path))
                    .cloned()
                    .collect();
                for gone in inside {
                    self.paths.remove(&gone);
                }
                Some("remove")
            }
            (false, false) => None,
        }
    }
}

struct Watch {
    /// Dropped, it stops watching.
    _watcher: RecommendedWatcher,
    pending: Arc<Mutex<Pending>>,
    known: Arc<Mutex<Known>>,
}

type Watches = Arc<Mutex<HashMap<u64, Watch>>>;

#[derive(Deserialize)]
struct Start {
    path: String,
    dir: Option<String>,
    #[serde(default)]
    recursive: bool,
    /// Names of folders and files neither listed nor reported, anywhere
    /// under `path`: `node_modules`, `target`, `.git`.
    #[serde(default)]
    ignore: Vec<String>,
}

/// Called between starting the OS's watch and listing the folder, for the
/// test that a change made there is not lost. Not for anything else.
#[doc(hidden)]
pub static BETWEEN_WATCH_AND_LIST: Mutex<Option<fn(&Path)>> = Mutex::new(None);

#[derive(Deserialize)]
struct Id {
    id: u64,
}

/// The plugin: `watch.start`, `watch.take` and `watch.stop`, under
/// `permissions.watch`.
pub fn init() -> Plugin {
    let watches = Watches::default();
    let next = Arc::new(AtomicU64::new(1));
    let (taking, stopping, ending) = (watches.clone(), watches.clone(), watches.clone());
    Plugin::new("watch")
        .command("start", move |call: &Call, start: Start| {
            begin(call, start, &watches, next.fetch_add(1, Ordering::Relaxed))
        })
        .command("take", move |_: &Call, Id { id }| {
            let (pending, known) = taking
                .lock()
                .unwrap()
                .get(&id)
                .map(|watch| (watch.pending.clone(), watch.known.clone()))
                .ok_or(format!("there is no watch {id}"))?;
            Ok(take(&pending, &known))
        })
        .command("stop", move |_: &Call, Id { id }| {
            stopping.lock().unwrap().remove(&id);
            Ok(())
        })
        .teardown(move || ending.lock().unwrap().clear())
}

/// What `watch.take` answers: the touched paths settled against what the
/// watch knew, leaving it empty and unsignalled.
fn take(pending: &Mutex<Pending>, known: &Mutex<Known>) -> Value {
    let (touched, rescan, error) = {
        let mut pending = pending.lock().unwrap();
        pending.signalled = false;
        (
            std::mem::take(&mut pending.touched),
            std::mem::take(&mut pending.rescan),
            pending.error.take(),
        )
    };
    let mut known = known.lock().unwrap();
    if rescan {
        known.relist();
    }
    let changes: Vec<Value> = touched
        .into_iter()
        .filter_map(|path| {
            let kind = known.settle(path.clone())?;
            Some(json!({ "path": path, "kind": kind }))
        })
        .collect();
    json!({ "changes": changes, "rescan": rescan, "error": error })
}

fn begin(call: &Call, start: Start, watches: &Watches, id: u64) -> Result<Value, String> {
    let path = call.allowed_path(&start.path, start.dir.as_deref())?;
    if !path.exists() {
        return Err(format!("{} does not exist", path.display()));
    }
    let pending = Arc::new(Mutex::new(Pending::default()));
    let events = call.events();
    let (noted, owner) = (pending.clone(), watches.clone());
    let watched = path.clone();
    let ignore = start.ignore.clone();
    let handler = move |result: notify::Result<Event>| {
        // The lock is held across `emit`, which never blocks and never calls
        // back: a take cannot clear the signal between the send and the flag.
        let mut pending = noted.lock().unwrap();
        match result {
            Ok(event) => pending.add(event, &watched, &ignore),
            Err(error) if pending.error.is_none() => {
                pending.error = Some(message(&error, &watched));
            }
            Err(_) => {}
        }
        if pending.signalled || pending.is_empty() {
            return;
        }
        match events.emit("changed", &json!({ "id": id })) {
            Emitted::Sent => pending.signalled = true,
            // Its runtime has gone. Not dropped here: this is the
            // watcher's own thread, which dropping it would join.
            Emitted::Gone => {
                let owner = owner.clone();
                std::thread::spawn(move || {
                    owner.lock().unwrap().remove(&id);
                });
            }
            // Nobody listening, or the queue full: left unsignalled, so the
            // next change tries again.
            _ => {}
        }
    };
    let mut watcher =
        notify::recommended_watcher(handler).map_err(|error| message(&error, &path))?;
    let mode = if start.recursive {
        RecursiveMode::Recursive
    } else {
        RecursiveMode::NonRecursive
    };
    // On failure the watcher is dropped, and with it whatever it had added.
    watcher
        .watch(&path, mode)
        .map_err(|error| message(&error, &path))?;
    // Listed after the OS watches: a change made in between is a touched
    // path, settled against a listing that may have it already. At worst a
    // new file is reported as `modify`; listed first, it would be lost.
    if let Some(between) = *BETWEEN_WATCH_AND_LIST.lock().unwrap() {
        between(&path);
    }
    let known = Arc::new(Mutex::new(Known::list(
        &path,
        start.recursive,
        start.ignore,
    )));
    watches.lock().unwrap().insert(
        id,
        Watch {
            _watcher: watcher,
            pending,
            known,
        },
    );
    Ok(json!({ "id": id, "path": path }))
}

/// What to tell JavaScript: notify's error, and for inotify's limit, how to
/// raise it.
fn message(error: &notify::Error, path: &Path) -> String {
    if matches!(error.kind, notify::ErrorKind::MaxFilesWatch) {
        let limit = std::fs::read_to_string("/proc/sys/fs/inotify/max_user_watches")
            .map(|limit| format!(" ({})", limit.trim()))
            .unwrap_or_default();
        return format!(
            "watching {} needs more inotify watches than Linux allows{limit}: one per folder. Raise the limit with \
             `sudo sysctl fs.inotify.max_user_watches=524288`, and keep it with that line \
             (without `sudo sysctl`) in a file in /etc/sysctl.d/",
            path.display()
        );
    }
    format!("watching {}: {error}", path.display())
}
