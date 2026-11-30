//! The app's settings (`sepal/settings`): one store per app, the file
//! `settings.json` in its data directory, shared by the page, the stem and
//! the app's Rust (its commands and plugins, through [`Call::settings`] and
//! [`Setup::settings`], with no key). JavaScript needs
//! `permissions.settings`.
//!
//! The file is read at the first use and kept in memory after it. A change
//! is written whole, to a temporary file renamed over the old one, before it
//! is in memory, and only then heard as `settings.change` by every runtime
//! that listens, except the one that made it, as the web's `storage` event.
//!
//! [`Call::settings`]: crate::Call::settings
//! [`Setup::settings`]: crate::Setup::settings

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::events::{Hub, Sink};

/// The most the file may hold, in bytes: a change past it is refused.
pub const LIMIT: usize = 1 << 20;

/// One app's settings.
#[derive(Default)]
pub(crate) struct Store {
    file: OnceLock<PathBuf>,
    /// `None` until the file is read.
    values: Mutex<Option<Map<String, Value>>>,
}

impl Store {
    /// Keep the settings in `file`. The first place given is kept: a test's,
    /// or the one the app's id names when it starts.
    pub(crate) fn keep_in(&self, file: PathBuf) {
        let _ = self.file.set(file);
    }

    fn file(&self) -> Result<&PathBuf, String> {
        self.file
            .get()
            .ok_or_else(|| "the app needs an `id` or a `name` to have settings".to_owned())
    }

    /// Do `work` with the values, read from the file the first time.
    fn with<T>(
        &self,
        work: impl FnOnce(&PathBuf, &mut Map<String, Value>) -> Result<T, String>,
    ) -> Result<T, String> {
        let file = self.file()?;
        let mut values = self.values.lock().unwrap();
        if values.is_none() {
            *values = Some(read(file)?);
        }
        work(file, values.as_mut().unwrap())
    }

    /// Set `key` to `value`, or remove it (`None`), in the file and then in
    /// memory, and tell the runtimes but `writer`. Holds the lock throughout,
    /// so the file, the memory and the events have the changes in one order.
    fn change(
        &self,
        hub: &Hub,
        writer: Option<&Weak<Sink>>,
        key: &str,
        value: Option<Value>,
    ) -> Result<(), String> {
        self.with(|file, values| {
            if values.get(key) == value.as_ref() {
                return Ok(());
            }
            let mut next = values.clone();
            match &value {
                Some(value) => next.insert(key.to_owned(), value.clone()),
                None => next.remove(key),
            };
            let text = serde_json::to_string_pretty(&next).map_err(|e| e.to_string())?;
            if text.len() > LIMIT {
                return Err(format!(
                    "the settings would take {} bytes, over the limit of {LIMIT} (1 MB): keep large data in a file",
                    text.len()
                ));
            }
            write(file, &text)?;
            *values = next;
            let event = match value {
                Some(value) => json!({ "key": key, "value": value }),
                None => json!({ "key": key }),
            };
            hub.broadcast("settings.change", &event.to_string(), writer);
            Ok(())
        })
    }
}

fn read(file: &PathBuf) -> Result<Map<String, Value>, String> {
    match std::fs::read(file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(Value::Object(values)) => Ok(values),
            // Not replaced: what is there may be the user's, and the app's
            // to recover.
            _ => Err(format!(
                "{} is not a JSON object: fix it, or remove it to start again",
                file.display()
            )),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(format!("cannot read {}: {error}", file.display())),
    }
}

/// Write `text` next to `file` and rename it over: a reader, or a crash,
/// finds the old file or the new one, never half of one.
fn write(file: &PathBuf, text: &str) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("cannot write {}: {error}", file.display());
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    let temporary = file.with_extension("json.tmp");
    let mut out = std::fs::File::create(&temporary).map_err(failed)?;
    out.write_all(text.as_bytes()).map_err(failed)?;
    out.sync_all().map_err(failed)?;
    std::fs::rename(&temporary, file).map_err(failed)
}

/// The app's settings, from Rust: the same values the page and the stem
/// read. Cheap to clone and `Send + Sync`.
///
/// ```rust,ignore
/// let theme: Option<String> = call.settings().get("theme")?;
/// call.settings().set("theme", &"light")?;
/// ```
#[derive(Clone)]
pub struct Settings {
    store: Arc<Store>,
    hub: Arc<Hub>,
    /// The runtime whose call this is, which does not hear its own
    /// changes; `None` from Rust, whose changes every runtime hears.
    writer: Option<Weak<Sink>>,
}

impl Settings {
    pub(crate) fn new(store: Arc<Store>, hub: Arc<Hub>, writer: Option<Weak<Sink>>) -> Self {
        Self { store, hub, writer }
    }

    /// The value of `key`, if it is set, as `T`.
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, String> {
        let value = self.store.with(|_, values| Ok(values.get(key).cloned()))?;
        value
            .map(|value| {
                serde_json::from_value(value).map_err(|e| format!("the setting {key}: {e}"))
            })
            .transpose()
    }

    /// Set `key` to `value`, in the file before this returns. Every runtime
    /// that listens hears it (`settings.change`).
    pub fn set(&self, key: &str, value: &impl Serialize) -> Result<(), String> {
        let value = serde_json::to_value(value).map_err(|e| format!("the setting {key}: {e}"))?;
        self.store
            .change(&self.hub, self.writer.as_ref(), key, Some(value))
    }

    /// Remove `key`.
    pub fn remove(&self, key: &str) -> Result<(), String> {
        self.store
            .change(&self.hub, self.writer.as_ref(), key, None)
    }

    /// Every setting.
    pub fn all(&self) -> Result<Map<String, Value>, String> {
        self.store.with(|_, values| Ok(values.clone()))
    }
}

/// `settings.*` from JavaScript, on a worker thread: `get`, `set`,
/// `remove` and `all`.
pub(crate) fn call(settings: &Settings, action: &str, args: &Value) -> Result<String, String> {
    let key = || {
        args["key"]
            .as_str()
            .ok_or_else(|| format!("settings.{action}: bad arguments: expected {{ key }}"))
    };
    let answer = match action {
        // `{}` when it is not set: `undefined` in JavaScript, which a
        // stored `null` is not.
        "get" => match settings.get::<Value>(key()?)? {
            Some(value) => json!({ "value": value }),
            None => json!({}),
        },
        "set" => {
            let value = args
                .get("value")
                .ok_or("settings.set: bad arguments: expected { key, value }")?;
            settings.set(key()?, value)?;
            Value::Null
        }
        "remove" => {
            settings.remove(key()?)?;
            Value::Null
        }
        "all" => Value::Object(settings.all()?),
        _ => return Err(format!("this host has no call named settings.{action}")),
    };
    Ok(answer.to_string())
}
