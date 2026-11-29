//! What an app can ask the host to do outside its window: HTTP requests,
//! files, dialogs, opening things in other apps.
//!
//! Everything is off until the app's manifest allows it (`permissions`), and
//! a refused call says which entry would allow it. The checks are here, in
//! the host: JavaScript cannot widen what it was given.
//!
//! Window and clipboard calls are not in this module. They need the window's
//! shell and run on the UI thread; see `SvelteDocument::host_work`.

mod cookies;
mod dialog;
mod fs;
mod http;
mod open;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;

pub use fs::named_dir;
pub use http::url_allowed;
pub use open::open_target;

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
}

impl Permissions {
    /// Read the block. A value of the wrong type is an error: a typo here must
    /// not quietly turn into "allowed" or "not allowed".
    pub fn parse(block: &Value) -> Result<Self, String> {
        let scope = |name: &str| -> Result<Scope, String> {
            match &block[name] {
                Value::Null | Value::Bool(false) => Ok(Scope::None),
                Value::Bool(true) => Ok(Scope::All),
                Value::Array(entries) => entries
                    .iter()
                    .map(|entry| entry.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
                    .map(Scope::Some)
                    .ok_or_else(|| {
                        format!("app.json: permissions.{name} must be a list of strings")
                    }),
                _ => Err(format!(
                    "app.json: permissions.{name} must be true, false or a list"
                )),
            }
        };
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
        Ok(Self {
            http: scope("http")?,
            fs: scope("fs")?,
            dialog: flag("dialog")?,
            clipboard: flag("clipboard")?,
            open: flag("open")?,
            window: flag("window")?,
        })
    }
}

/// The message for a call the manifest does not allow.
pub fn denied(what: &str, permission: &str) -> String {
    format!("{what} is not allowed: add it to `permissions.{permission}` in sepal.config")
}

pub struct Api {
    pub permissions: Permissions,
    /// Names the app's data directory.
    app_id: Option<String>,
    /// Paths the user chose in a dialog. Choosing a file is consent to use
    /// it, for as long as the app runs.
    picked: Mutex<Vec<PathBuf>>,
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
    /// The origin's cookies, read from the data directory when first needed.
    cookies: Mutex<Option<cookies::Jar>>,
    /// Ends the app (`app.quit()`): set by the window's event loop.
    quit: Mutex<Option<Box<dyn Fn() + Send>>>,
}

impl Api {
    pub fn new(permissions: Permissions, app_id: Option<String>) -> Self {
        Self {
            permissions,
            app_id,
            picked: Mutex::default(),
            bodies: Mutex::default(),
            next_body: Mutex::new(1),
            cancels: Mutex::default(),
            cancelled: Mutex::default(),
            folder: None,
            stem: OnceLock::new(),
            next_request: AtomicU64::new(1),
            cookies: Mutex::default(),
            quit: Mutex::default(),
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

    fn with_cookies<T>(&self, use_jar: impl FnOnce(&mut cookies::Jar) -> T) -> T {
        let mut jar = self.cookies.lock().unwrap();
        let jar = jar.get_or_insert_with(|| {
            let file = self
                .app_id
                .as_deref()
                .and_then(|id| named_dir("data", Some(id)).ok())
                .map(|dir| dir.join("cookies.json"));
            cookies::Jar::open(file)
        });
        use_jar(jar)
    }

    /// Answer requests to the app's own origin from this folder.
    pub fn with_folder(mut self, folder: Arc<crate::net::AppFolder>) -> Self {
        self.folder = Some(folder);
        self
    }

    /// The work behind a host call, or the reason it is refused. Refusals that
    /// need no I/O happen here, before a thread is started.
    pub fn call(self: &Arc<Self>, name: &str, args: &str) -> Result<Work, String> {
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
                    if let Some(quit) = &*api.quit.lock().unwrap() {
                        quit();
                    }
                    Ok("null".to_owned())
                }))
            }
            "fs" => Ok(Box::new(move || fs::call(&api, &action, &args))),
            "dialog" => {
                if !self.permissions.dialog {
                    return Err(denied("showing a dialog", "dialog"));
                }
                Ok(Box::new(move || dialog::call(&api, &action, &args)))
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
