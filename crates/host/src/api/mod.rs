//! What an app can ask the host to do outside its window: HTTP requests,
//! files, dialogs, opening things in other apps.
//!
//! Everything is off until the app's manifest allows it (`permissions`), and
//! a refused call says which entry would allow it. The checks are here, in
//! the host: JavaScript cannot widen what it was given.
//!
//! Window and clipboard calls are not in this module. They need the window's
//! shell and run on the UI thread; see `SvelteDocument::host_work`.

mod dialog;
pub(crate) mod fs;
mod http;
pub mod notifications;
mod open;
pub(crate) mod os;
#[cfg(unix)]
pub mod process;
mod secrets;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use crate::events::Sink;

use serde_json::Value;

pub use fs::named_dir;
pub use http::url_allowed;
pub use open::open_target;
pub use os::locales;

/// Work for a background thread: returns JSON, or the message to reject with.
pub type Work = Box<dyn FnOnce() -> Result<String, String> + Send>;

/// Do `work` on a thread of its own, and hand its outcome to `answer` there.
/// A panic in it still answers, and a thread that cannot start answers at once.
pub fn spawn(name: &str, work: Work, answer: impl FnOnce(Result<String, String>) + Send + 'static) {
    let answer = Arc::new(Mutex::new(Some(answer)));
    let late = answer.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("sepal-{name}"))
        .spawn(move || {
            // Whatever happens in there, the promise has to settle.
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
                .unwrap_or_else(|_| Err("the host failed while handling this call".into()));
            if let Some(answer) = late.lock().unwrap().take() {
                answer(outcome);
            }
        });
    if let Err(error) = spawned
        && let Some(answer) = answer.lock().unwrap().take()
    {
        answer(Err(format!("cannot start {name}: {error}")));
    }
}

/// A list of what is allowed, or all of it, or none.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Scope {
    #[default]
    None,
    All,
    Some(Vec<String>),
}

impl Scope {
    /// `permissions.<name>` read as a scope: absent or `false`, `true`, or a
    /// list of strings. A plugin's key scoped like `fs` is read the same way.
    pub(crate) fn from_value(value: &Value, name: &str) -> Result<Self, String> {
        match value {
            Value::Null | Value::Bool(false) => Ok(Scope::None),
            Value::Bool(true) => Ok(Scope::All),
            Value::Array(entries) => entries
                .iter()
                .map(|entry| entry.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .map(Scope::Some)
                .ok_or_else(|| format!("app.json: permissions.{name} must be a list of strings")),
            _ => Err(format!(
                "app.json: permissions.{name} must be true, false or a list"
            )),
        }
    }
}

/// The `permissions` block of the app manifest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Permissions {
    /// URLs `fetch` may reach: origins, optionally with a path prefix.
    pub http: Scope,
    /// Directories the file APIs may touch: names (`data`, `downloads`, …) or absolute paths.
    pub fs: Scope,
    pub dialog: bool,
    pub clipboard: bool,
    pub open: bool,
    pub window: bool,
    /// The system's details (`os.info`): `os: true`, or `os: { env }`.
    pub os: bool,
    /// Environment variables `os.env` may read, by name: `os: { env: [...] }`.
    pub os_env: Vec<String>,
    /// The app's settings (`sepal/settings`).
    pub settings: bool,
    /// Programs `sepal/process` may run: names and absolute paths.
    pub process: Scope,
    /// The OS's keychain (`sepal/secrets`).
    pub secrets: bool,
    /// The system's notifications (`sepal/notifications`).
    pub notifications: bool,
    /// The entries of the keys this host's plugins claim, as written: what
    /// they mean is each plugin's (`Call::permission`). Absent or `false` is
    /// not granted.
    pub plugins: BTreeMap<String, Value>,
}

/// The keys the host itself reads.
pub const BUILT_IN: [&str; 11] = [
    "http",
    "fs",
    "dialog",
    "clipboard",
    "open",
    "window",
    "os",
    "settings",
    "process",
    "secrets",
    "notifications",
];

impl Permissions {
    /// Read the block, with no plugin keys. See [`Permissions::parse_claiming`].
    pub fn parse(block: &Value) -> Result<Self, String> {
        Self::parse_claiming(block, &[])
    }

    /// Read the block, keeping the entries of the keys in `claimed` (the
    /// plugins'). A value of the wrong type, or a key nothing reads, is an
    /// error: a typo here must not quietly turn into "allowed" or "not
    /// allowed".
    pub fn parse_claiming(block: &Value, claimed: &[&str]) -> Result<Self, String> {
        let scope = |name: &str| Scope::from_value(&block[name], name);
        let flag = |name: &str| -> Result<bool, String> {
            match &block[name] {
                Value::Null => Ok(false),
                Value::Bool(allowed) => Ok(*allowed),
                _ => Err(format!(
                    "app.json: permissions.{name} must be true or false"
                )),
            }
        };
        if !block.is_null() && !block.is_object() {
            return Err("app.json: permissions must be an object".into());
        }
        let mut plugins = BTreeMap::new();
        for (key, value) in block.as_object().into_iter().flatten() {
            if claimed.contains(&key.as_str()) {
                plugins.insert(key.clone(), value.clone());
            } else if !BUILT_IN.contains(&key.as_str()) {
                let from_plugins = match claimed {
                    [] => "none".to_owned(),
                    keys => keys.join(", "),
                };
                return Err(format!(
                    "app.json: `permissions.{key}` is not a permission this host knows (built in: {}; from plugins: {from_plugins}). If it is a plugin's, the app needs a `native/` build that adds the plugin",
                    BUILT_IN.join(", ")
                ));
            }
        }
        let (os, os_env) = read_os(&block["os"])?;
        let process = scope("process")?;
        if let Scope::Some(entries) = &process
            && let Some(entry) = entries
                .iter()
                .find(|entry| entry.is_empty() || (entry.contains('/') && !entry.starts_with('/')))
        {
            return Err(format!(
                "app.json: permissions.process: {entry:?} must be a program's name or an absolute path"
            ));
        }
        Ok(Self {
            http: scope("http")?,
            fs: scope("fs")?,
            dialog: flag("dialog")?,
            clipboard: flag("clipboard")?,
            open: flag("open")?,
            window: flag("window")?,
            os,
            os_env,
            settings: flag("settings")?,
            process,
            secrets: flag("secrets")?,
            notifications: flag("notifications")?,
            plugins,
        })
    }

    /// Whether the app grants a plugin's key, and with what.
    pub fn plugin(&self, key: &str) -> Option<&Value> {
        self.plugins
            .get(key)
            .filter(|value| !matches!(value, Value::Null | Value::Bool(false)))
    }
}

/// `permissions.os`: `true`, or `{ env: [names] }`, which allows `info` too.
fn read_os(value: &Value) -> Result<(bool, Vec<String>), String> {
    let wrong = || "app.json: permissions.os must be true, false or { env: [names] }".to_owned();
    match value {
        Value::Null | Value::Bool(false) => Ok((false, Vec::new())),
        Value::Bool(true) => Ok((true, Vec::new())),
        Value::Object(entries) if entries.keys().all(|key| key == "env") => {
            match Scope::from_value(&entries.get("env").cloned().unwrap_or_default(), "os.env")? {
                Scope::Some(names) => Ok((true, names)),
                Scope::None => Ok((true, Vec::new())),
                Scope::All => Err(wrong()),
            }
        }
        _ => Err(wrong()),
    }
}

#[cfg(target_os = "linux")]
static BUS: Mutex<Option<zbus::Connection>> = Mutex::new(None);

/// The session bus, opened by the first call that needs it and shared by
/// everything that talks D-Bus: an app that uses none of it has no
/// connection, and no thread of zbus's. zbus's thread waits on the socket,
/// which is not polling.
#[cfg(target_os = "linux")]
pub(crate) async fn session_bus() -> Result<zbus::Connection, String> {
    if let Some(bus) = &*BUS.lock().unwrap() {
        return Ok(bus.clone());
    }
    let bus = zbus::Connection::session()
        .await
        .map_err(|error| format!("there is no D-Bus session bus to reach: {error}"))?;
    Ok(BUS.lock().unwrap().get_or_insert(bus).clone())
}

/// The session bus has gone, or may have: the next call connects again.
#[cfg(target_os = "linux")]
pub(crate) fn forget_session_bus() {
    *BUS.lock().unwrap() = None;
}

/// The message for a call the manifest does not allow.
pub fn denied(what: &str, permission: &str) -> String {
    format!("{what} is not allowed: add it to `permissions.{permission}` in sepal.config")
}

pub struct Api {
    pub permissions: Permissions,
    /// Names the app's data directory.
    app_id: Option<String>,
    /// Run from the project (`--watch`, `--dev`, dev's bundle started by
    /// macOS): its secrets are kept apart from the shipped app's.
    dev: bool,
    /// The app's name, for what the system shows it under.
    name: String,
    /// Paths the user chose in a dialog. Choosing a file is consent to use
    /// it, for as long as the app runs.
    picked: Arc<Mutex<Vec<PathBuf>>>,
    /// Response bodies that JavaScript has not read yet, by request id.
    bodies: Mutex<HashMap<u64, http::Body>>,
    next_body: Mutex<u64>,
    /// What stops a body that is still being made, by request id (`http.cancel`).
    cancels: Mutex<HashMap<u64, Box<dyn FnOnce() + Send>>>,
    /// Bodies cancelled while a read of them waited: dropped when it returns.
    cancelled: Mutex<std::collections::HashSet<u64>>,
    /// The app folder, which answers the app's own origin (`fetch('/data.json')`).
    folder: Option<Arc<crate::net::AppFolder>>,
    /// The stem, when the app has server code: it answers the rest of the origin.
    stem: OnceLock<Sender<crate::stem::Message>>,
    next_request: AtomicU64,
    /// Ends the app (`app.quit()`): set by the window's event loop.
    quit: Mutex<Option<Box<dyn Fn() + Send>>>,
    /// The app's own commands and its plugins' (`native.*`).
    commands: Arc<crate::command::Commands>,
    /// The page's events and the stem's, which a command's `events()` is
    /// aimed at. Weak: each is its runtime's.
    page_events: OnceLock<Weak<Sink>>,
    stem_events: OnceLock<Weak<Sink>>,
}

impl Api {
    pub fn new(permissions: Permissions, app_id: Option<String>) -> Self {
        Self {
            permissions,
            app_id,
            dev: false,
            name: String::new(),
            picked: Arc::default(),
            bodies: Mutex::default(),
            next_body: Mutex::new(1),
            cancels: Mutex::default(),
            cancelled: Mutex::default(),
            folder: None,
            stem: OnceLock::new(),
            next_request: AtomicU64::new(1),
            quit: Mutex::default(),
            commands: Arc::default(),
            page_events: OnceLock::new(),
            stem_events: OnceLock::new(),
        }
    }

    /// The app's name.
    pub fn named(mut self, name: Option<&str>) -> Self {
        self.name = name.unwrap_or("Sepal").to_owned();
        self
    }

    /// The app is run by dev.
    pub fn in_dev(mut self, dev: bool) -> Self {
        self.dev = dev;
        self
    }

    /// Answer `native.*` calls with these commands.
    pub fn with_commands(mut self, commands: Arc<crate::command::Commands>) -> Self {
        self.commands = commands;
        self
    }

    /// Whether a host call is a command that runs on the main thread.
    pub fn runs_on_main_thread(&self, name: &str) -> bool {
        self.commands.on_main_thread(name)
    }

    /// The work behind the command `name` (the part after `native.`), and
    /// whether it runs on the main thread; or why it is refused.
    pub(crate) fn command(
        &self,
        name: &str,
        args: &str,
        from_stem: bool,
    ) -> Result<(bool, Work), String> {
        let args: Value =
            serde_json::from_str(args).map_err(|e| format!("{name}: bad arguments: {e}"))?;
        self.commands.prepare(
            name,
            args,
            &self.permissions,
            from_stem,
            self.events_of(from_stem),
            self.folders(),
        )
    }

    /// What a plugin's command needs to check a path as `fs` does: the
    /// app's id (for `data`) and what the user picked in a dialog.
    fn folders(&self) -> fs::Folders {
        fs::Folders {
            app_id: self.app_id.clone(),
            picked: self.picked.clone(),
        }
    }

    /// The events of a new runtime of this app, the page's or the stem's,
    /// woken with `wake`. The caller keeps it for as long as the runtime runs.
    pub(crate) fn events_sink(
        &self,
        from_stem: bool,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Arc<Sink> {
        let sink = self.commands.hub().sink(wake);
        let slot = if from_stem {
            &self.stem_events
        } else {
            &self.page_events
        };
        let _ = slot.set(Arc::downgrade(&sink));
        sink
    }

    fn events_of(&self, from_stem: bool) -> Weak<Sink> {
        let slot = if from_stem {
            &self.stem_events
        } else {
            &self.page_events
        };
        slot.get().cloned().unwrap_or_default()
    }

    /// `events.listen`: `{ name, listening }`. Listening for a plugin's
    /// events needs its key, as its commands do; an app's own need none.
    pub(crate) fn listen(&self, args: &str, from_stem: bool) -> Result<String, String> {
        // Read through `Value`, which the host has anyway: a derive here
        // costs calyx about 10 KB.
        let args: Value =
            serde_json::from_str(args).map_err(|e| format!("events.listen: bad arguments: {e}"))?;
        let (Some(name), Some(listening)) = (args["name"].as_str(), args["listening"].as_bool())
        else {
            return Err("events.listen: bad arguments: expected { name, listening }".into());
        };
        if listening
            && let Some(key) = self.commands.event_owner(&name)
            && self.permissions.plugin(key).is_none()
        {
            return Err(denied(&format!("the event {name}"), key));
        }
        if listening && name.starts_with("settings.") && !self.permissions.settings {
            return Err(denied(&format!("the event {name}"), "settings"));
        }
        if listening && name.starts_with("process.") && self.permissions.process == Scope::None {
            return Err(denied(&format!("the event {name}"), "process"));
        }
        if listening && name.starts_with("notifications.") && !self.permissions.notifications {
            return Err(denied(&format!("the event {name}"), "notifications"));
        }
        if let Some(sink) = self.events_of(from_stem).upgrade() {
            sink.listen(name, listening);
        }
        // The clicks nobody had heard yet: the one that started the app.
        if listening && name == "notifications.click" {
            self.commands
                .clicks()
                .listening(self.commands.hub(), self.events_of(from_stem));
        }
        Ok("null".to_owned())
    }

    /// End the app as `app.quit()` does. False when there is no event loop
    /// to end.
    pub(crate) fn quit(&self) -> bool {
        match &*self.quit.lock().unwrap() {
            Some(quit) => {
                quit();
                true
            }
            None => false,
        }
    }

    /// Send what the app's origin does not have as a file to the stem.
    pub fn set_stem(&self, stem: Sender<crate::stem::Message>) {
        let _ = self.stem.set(stem);
    }

    /// What `app.quit()` does. Without it, the call is refused.
    pub fn on_quit(&self, quit: impl Fn() + Send + 'static) {
        *self.quit.lock().unwrap() = Some(Box::new(quit));
    }

    /// The page changed a store the stem can read: the stem hears of it
    /// before any request the page makes after it (see `http::to_stem`).
    pub fn storage_changed(&self, changes: String) {
        if let Some(stem) = self.stem.get() {
            let _ = stem.send(crate::stem::Message::Storage(changes));
        }
    }

    /// Answer requests to the app's own origin from this folder.
    pub fn with_folder(mut self, folder: Arc<crate::net::AppFolder>) -> Self {
        self.folder = Some(folder);
        self
    }

    /// The work behind a host call, or the reason it is refused. Refusals that
    /// need no I/O happen here, before a thread is started.
    pub fn call(self: &Arc<Self>, name: &str, args: &str) -> Result<Work, String> {
        self.call_as(name, args, false)
    }

    /// [`call`](Self::call), made by the stem.
    pub fn call_from_stem(self: &Arc<Self>, name: &str, args: &str) -> Result<Work, String> {
        self.call_as(name, args, true)
    }

    fn call_as(self: &Arc<Self>, name: &str, args: &str, from_stem: bool) -> Result<Work, String> {
        let args: Value =
            serde_json::from_str(args).map_err(|e| format!("{name}: bad arguments: {e}"))?;
        let api = self.clone();
        let (group, action) = name.split_once('.').unwrap_or((name, ""));
        let action = action.to_owned();
        match group {
            "http" if action == "fetch" => match http::to_stem(self, &args) {
                Some(work) => work,
                None => Ok(Box::new(move || http::call(&api, &action, &args))),
            },
            "http" => Ok(Box::new(move || http::call(&api, &action, &args))),
            // Needs no permission: an app can always end itself, and an app
            // that keeps running with no window has no other way to.
            "app" if action == "quit" => {
                if self.quit.lock().unwrap().is_none() {
                    return Err("this host has no event loop to quit".into());
                }
                Ok(Box::new(move || {
                    api.quit();
                    Ok("null".to_owned())
                }))
            }
            // Main-thread commands are the document's (`host_work`), which
            // the stem sends them to; what reaches this is a worker's.
            "native" => self
                .commands
                .prepare(
                    &action,
                    args,
                    &self.permissions,
                    from_stem,
                    self.events_of(from_stem),
                    self.folders(),
                )
                .map(|(_, work)| work),
            "fs" => Ok(Box::new(move || fs::call(&api, &action, &args))),
            "dialog" => {
                if !self.permissions.dialog {
                    return Err(denied("showing a dialog", "dialog"));
                }
                Ok(Box::new(move || dialog::call(&api, &action, &args)))
            }
            "settings" => {
                if !self.permissions.settings {
                    return Err(denied("using the app's settings", "settings"));
                }
                let settings = self.commands.settings(Some(self.events_of(from_stem)));
                Ok(Box::new(move || {
                    crate::settings::call(&settings, &action, &args)
                }))
            }
            #[cfg(unix)]
            "process" => {
                process::check(self, &action, &args)?;
                // A child's output is signalled to the runtime that
                // spawned it.
                let events = crate::events::Events::new(
                    self.commands.hub().clone(),
                    Some(self.events_of(from_stem)),
                    None,
                );
                let caller = process::Caller::new(self, self.events_of(from_stem), events);
                Ok(Box::new(move || process::call(&caller, &action, &args)))
            }
            "notifications" => {
                notifications::check(self, &action, &args)?;
                let caller = notifications::Caller {
                    clicks: self.commands.clicks().clone(),
                    hub: self.commands.hub().clone(),
                    runtime: self.events_of(from_stem),
                    app: self.name.clone(),
                };
                Ok(Box::new(move || {
                    notifications::call(&caller, &action, &args)
                }))
            }
            "secrets" => {
                secrets::check(self, &action, &args)?;
                let id = secrets::service(self.app_id.as_deref().unwrap_or_default(), self.dev);
                Ok(Box::new(move || secrets::call(&id, &action, &args)))
            }
            "os" => {
                os::check(self, &action, &args)?;
                Ok(Box::new(move || os::call(&action, &args)))
            }
            "open" => {
                // Checked now; starting the other app can wait for the thread.
                let command = open::command(self, &args)?;
                Ok(Box::new(move || open::run(command)))
            }
            _ => Err(format!("this host has no call named {name}")),
        }
    }

    /// Remember a path the user picked in a dialog.
    fn pick(&self, path: PathBuf) {
        self.picked.lock().unwrap().push(path);
    }
}
