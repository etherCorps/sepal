//! What an app adds to the host in Rust, in its `native/` crate: commands of
//! its own, and plugins. A plugin is a namespace of commands behind one
//! permission key, with a setup and a teardown.
//!
//! ```rust,ignore
//! fn main() -> std::process::ExitCode {
//!     sepal::App::new()
//!         .plugin(sepal_watch::init())
//!         .command("tracker.import", import_repo)
//!         .run()
//! }
//! ```
//!
//! The prebuilt calyx is `App::new().run()`. JavaScript calls a command with
//! `invoke(name, args)` from `sepal/native`, in the page and in the stem
//! alike: the host call `native.<name>`, queued like every host call
//! (invariant 0), on a worker thread of its own or, for a main-thread
//! command, in the document's turn.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Weak};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::api::fs::{Folders, allowed, path_argument};
use crate::api::{BUILT_IN, Permissions, Scope, Work, denied};
use crate::app::AppDir;
use crate::events::{Events, Hub, Sink};
use crate::settings::{Settings, Store};

/// Keys the host will read itself once its next APIs land. No plugin may
/// take one, so that adding them breaks no app. Each moves to `BUILT_IN`
/// as its API lands; step 6's all have.
const RESERVED: [&str; 0] = [];

/// What a command gets besides its argument.
pub struct Call {
    from_stem: bool,
    /// The plugin whose command this is; `None` for the app's own.
    plugin: Option<&'static str>,
    permission: Option<Value>,
    events: Events,
    folders: Folders,
    settings: Settings,
}

impl Call {
    /// The app's server code made the call, not its page.
    pub fn from_stem(&self) -> bool {
        self.from_stem
    }

    /// The plugin's entry in `permissions`, as the app wrote it. `None` for
    /// an app's own command, which needs none.
    pub fn permission(&self) -> Option<&Value> {
        self.permission.as_ref()
    }

    /// Events to the runtime that made this call (the page, or the stem):
    /// what a command starts, a watcher, belongs to its caller. A plugin's
    /// handle puts its name first.
    pub fn events(&self) -> Events {
        self.events.clone()
    }

    /// The app's settings, the ones `sepal/settings` reads and writes. Rust
    /// needs no key for them. A change made here is heard by every runtime
    /// that listens, the caller's too.
    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }

    /// A path a command was given, checked as `fs` checks its own. `path`
    /// is absolute, or relative to the named folder `dir` (`data`,
    /// `documents`, `downloads`, `desktop`, `home`). The path made canonical
    /// has to lie inside a folder the plugin's key allows, read as `fs`'s
    /// (`true`, or a list of named folders and absolute paths), or inside one
    /// the user picked in a dialog. So `[]` means "only what the user picks".
    /// Refused under the plugin's key. An app's own command has no key, and
    /// any path is its to use.
    pub fn allowed_path(&self, path: &str, dir: Option<&str>) -> Result<PathBuf, String> {
        let path = path_argument(path, dir, self.folders.app_id.as_deref())?;
        let (scope, key) = match self.plugin {
            None => (Scope::All, ""),
            Some(key) => (
                Scope::from_value(self.permission.as_ref().unwrap_or(&Value::Null), key)?,
                key,
            ),
        };
        allowed(&path, &scope, key, &self.folders)
    }
}

/// What a plugin's setup gets.
pub struct Setup {
    permission: Option<Value>,
    events: Events,
    settings: Settings,
}

impl Setup {
    /// The plugin's entry in `permissions`, if the app grants it: a setup
    /// can refuse one it cannot read.
    pub fn permission(&self) -> Option<&Value> {
        self.permission.as_ref()
    }

    /// Events to every runtime that listens, for what has no caller (a tray
    /// click, a shortcut). Under the plugin's name. Nothing listens yet while
    /// setup runs: keep the handle.
    pub fn events(&self) -> Events {
        self.events.clone()
    }

    /// The app's settings, as [`Call::settings`]: keep the handle to read or
    /// change them later, from any thread.
    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }
}

type Run = Arc<dyn Fn(&Call, Value) -> Result<String, String> + Send + Sync>;

#[derive(Clone)]
struct Command {
    run: Run,
    main_thread: bool,
    /// The plugin it belongs to, whose key gates it.
    plugin: Option<&'static str>,
}

/// A command's types, erased: JSON in, JSON out.
fn erase<T, U>(
    name: &str,
    run: impl Fn(&Call, T) -> Result<U, String> + Send + Sync + 'static,
) -> Run
where
    T: DeserializeOwned,
    U: Serialize,
{
    let name = name.to_owned();
    Arc::new(move |call, args| {
        let args =
            serde_json::from_value(args).map_err(|e| format!("{name}: bad arguments: {e}"))?;
        let answer = run(call, args)?;
        serde_json::to_string(&answer).map_err(|e| format!("{name}: the answer is not JSON: {e}"))
    })
}

/// Every command the app and its plugins registered, by name. The page's
/// `Api` and the stem's are the same, so both see them all.
#[derive(Clone, Default)]
pub struct Commands {
    commands: HashMap<String, Command>,
    plugins: Vec<&'static str>,
    /// Every runtime's events: shared by everything loaded with these
    /// commands, so it outlives a dev reload.
    hub: Arc<Hub>,
    /// The app's settings, one store for the page, the stem and Rust, which
    /// outlives a dev reload too.
    settings: Arc<Store>,
    /// The programs the runtimes started (`sepal/process`), so that the
    /// app's end reaches them all.
    #[cfg(unix)]
    children: Arc<crate::api::process::Children>,
    /// Where a notification's click goes, and the clicks that wait for a
    /// first listener.
    clicks: Arc<crate::api::notifications::Clicks>,
}

impl Commands {
    #[cfg(unix)]
    pub(crate) fn children(&self) -> &Arc<crate::api::process::Children> {
        &self.children
    }

    /// The permission keys the plugins claim.
    pub fn plugins(&self) -> &[&'static str] {
        &self.plugins
    }

    pub(crate) fn clicks(&self) -> &Arc<crate::api::notifications::Clicks> {
        &self.clicks
    }

    pub(crate) fn hub(&self) -> &Arc<Hub> {
        &self.hub
    }

    /// The app's settings, as `writer` changes them: a runtime, which does
    /// not hear its own changes, or `None` for Rust.
    pub(crate) fn settings(&self, writer: Option<Weak<Sink>>) -> Settings {
        Settings::new(self.settings.clone(), self.hub.clone(), writer)
    }

    /// Keep the settings in `file`, unless a place was given already. The
    /// host gives the app's data directory when it starts; a test gives a
    /// scratch file first.
    #[doc(hidden)]
    pub fn keep_settings_in(&self, file: PathBuf) {
        self.settings.keep_in(file);
    }

    /// The plugin whose events `name` is (`watch.change`), if any: listening
    /// needs its key.
    pub(crate) fn event_owner(&self, name: &str) -> Option<&'static str> {
        let first = name.split('.').next()?;
        self.plugins.iter().copied().find(|plugin| *plugin == first)
    }

    /// Whether a host call is a command that runs on the main thread.
    pub(crate) fn on_main_thread(&self, call: &str) -> bool {
        call.strip_prefix("native.")
            .and_then(|name| self.commands.get(name))
            .is_some_and(|command| command.main_thread)
    }

    /// The work behind the command `name`, and whether it runs on the main
    /// thread; or why it is refused.
    pub(crate) fn prepare(
        &self,
        name: &str,
        args: Value,
        permissions: &Permissions,
        from_stem: bool,
        caller: Weak<Sink>,
        folders: Folders,
    ) -> Result<(bool, Work), String> {
        let Some(command) = self.commands.get(name) else {
            let none = if self.commands.is_empty() {
                ": it has none (an app's own commands need a `native/` build)"
            } else {
                ""
            };
            return Err(format!("this host has no command named {name}{none}"));
        };
        let permission = match command.plugin {
            None => None,
            Some(key) => Some(
                permissions
                    .plugin(key)
                    .cloned()
                    .ok_or_else(|| denied(&format!("the command {name}"), key))?,
            ),
        };
        let call = Call {
            from_stem,
            plugin: command.plugin,
            permission,
            events: Events::new(self.hub.clone(), Some(caller), command.plugin),
            folders,
            settings: self.settings(None),
        };
        let run = command.run.clone();
        Ok((command.main_thread, Box::new(move || run(&call, args))))
    }
}

type SetupFn = Box<dyn FnOnce(&Setup) -> Result<(), String>>;

/// A plugin: commands under its name, gated by `permissions.<name>`.
pub struct Plugin {
    name: &'static str,
    commands: Vec<(String, Command)>,
    setup: Option<SetupFn>,
    teardown: Option<Box<dyn FnOnce()>>,
}

impl Plugin {
    /// `name` is the plugin's namespace and its permission key: lowercase
    /// letters, digits and `-`.
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            commands: Vec::new(),
            setup: None,
            teardown: None,
        }
    }

    fn add(mut self, name: &str, run: Run, main_thread: bool) -> Self {
        let command = Command {
            run,
            main_thread,
            plugin: Some(self.name),
        };
        self.commands.push((name.to_owned(), command));
        self
    }

    /// `<plugin>.<name>`, on a worker thread.
    pub fn command<T: DeserializeOwned, U: Serialize>(
        self,
        name: &str,
        run: impl Fn(&Call, T) -> Result<U, String> + Send + Sync + 'static,
    ) -> Self {
        let name = format!("{}.{name}", self.name);
        self.add(&name, erase(&name, run), false)
    }

    /// `<plugin>.<name>`, on the main thread, in the document's turn.
    pub fn main_thread_command<T: DeserializeOwned, U: Serialize>(
        self,
        name: &str,
        run: impl Fn(&Call, T) -> Result<U, String> + Send + Sync + 'static,
    ) -> Self {
        let name = format!("{}.{name}", self.name);
        self.add(&name, erase(&name, run), true)
    }

    /// Runs once, before any JavaScript. An `Err` stops the app.
    pub fn setup(mut self, run: impl FnOnce(&Setup) -> Result<(), String> + 'static) -> Self {
        self.setup = Some(Box::new(run));
        self
    }

    /// Runs once, when the app ends in order: after the event loop and the
    /// stem have stopped.
    pub fn teardown(mut self, run: impl FnOnce() + 'static) -> Self {
        self.teardown = Some(Box::new(run));
        self
    }
}

fn namespace_taken(command: &str, plugin: &str) -> String {
    format!("the app's command {command} is in the plugin {plugin}'s namespace")
}

/// A plugin's setup and teardown, kept for `run`.
pub(crate) struct Hooks {
    name: &'static str,
    setup: Option<SetupFn>,
    teardown: Option<Box<dyn FnOnce()>>,
}

/// Run `body` between the plugins' setups and their teardowns. A setup that
/// fails stops there; the plugins set up before it are torn down. `body` is
/// boxed so that the host has one copy of this, not one per mode.
pub(crate) fn with_plugins(
    hooks: Vec<Hooks>,
    permissions: &Permissions,
    commands: &Commands,
    body: Box<dyn FnOnce() -> Result<(), String> + '_>,
) -> Result<(), String> {
    let mut teardowns = Vec::new();
    let mut failed = None;
    for hook in hooks {
        if let Some(setup) = hook.setup {
            let setup_with = Setup {
                permission: permissions.plugin(hook.name).cloned(),
                events: Events::new(commands.hub.clone(), None, Some(hook.name)),
                settings: commands.settings(None),
            };
            if let Err(error) = setup(&setup_with) {
                failed = Some(format!("the plugin {} did not start: {error}", hook.name));
                break;
            }
        }
        teardowns.extend(hook.teardown);
    }
    let result = match failed {
        Some(error) => Err(error),
        None => body(),
    };
    for teardown in teardowns.into_iter().rev() {
        teardown();
    }
    // After the teardowns, which may still talk to one: a runtime that is
    // stuck, and so never dropped, does not keep its programs running.
    #[cfg(unix)]
    commands.children().close();
    result
}

/// The host, with what the app adds: `App::new()`, its plugins and commands,
/// then `run()`.
#[derive(Default)]
pub struct App {
    commands: Commands,
    hooks: Vec<Hooks>,
    /// Mistakes in what was registered, reported by `run` before anything
    /// starts: names are fixed when the binary is built.
    errors: Vec<String>,
}

impl App {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn plugin(mut self, plugin: Plugin) -> Self {
        let name = plugin.name;
        let valid = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !valid {
            self.errors.push(format!(
                "the plugin {name:?}: a plugin's name may only have lowercase letters, digits and '-'"
            ));
        } else if BUILT_IN.contains(&name) || RESERVED.contains(&name) {
            self.errors.push(format!(
                "the plugin {name}: `permissions.{name}` is the host's own key"
            ));
        } else if self.commands.plugins.contains(&name) {
            self.errors.push(format!("two plugins are named {name}"));
        }
        // App commands added before the plugin; `own_command` checks the
        // ones added after it.
        for (command, registered) in &self.commands.commands {
            if registered.plugin.is_none() && command.split('.').next() == Some(name) {
                self.errors.push(namespace_taken(command, name));
            }
        }
        self.commands.plugins.push(name);
        for (command, run) in plugin.commands {
            self.insert(command, run);
        }
        self.hooks.push(Hooks {
            name,
            setup: plugin.setup,
            teardown: plugin.teardown,
        });
        self
    }

    fn insert(&mut self, name: String, command: Command) {
        if name.is_empty() || name.split('.').any(str::is_empty) {
            self.errors.push(format!("{name:?} is not a command name"));
        }
        if self
            .commands
            .commands
            .insert(name.clone(), command)
            .is_some()
        {
            self.errors.push(format!("two commands are named {name}"));
        }
    }

    fn own_command(mut self, name: &str, run: Run, main_thread: bool) -> Self {
        let first = name.split('.').next().unwrap_or("");
        if self.commands.plugins.contains(&first) {
            self.errors.push(namespace_taken(name, first));
        }
        let command = Command {
            run,
            main_thread,
            plugin: None,
        };
        self.insert(name.to_owned(), command);
        self
    }

    /// The app's own command, on a worker thread. Needs no permission.
    pub fn command<T: DeserializeOwned, U: Serialize>(
        self,
        name: &str,
        run: impl Fn(&Call, T) -> Result<U, String> + Send + Sync + 'static,
    ) -> Self {
        self.own_command(name, erase(name, run), false)
    }

    /// The app's own command, on the main thread, in the document's turn:
    /// for what needs the window or AppKit. Keep it quick: the page waits.
    pub fn main_thread_command<T: DeserializeOwned, U: Serialize>(
        self,
        name: &str,
        run: impl Fn(&Call, T) -> Result<U, String> + Send + Sync + 'static,
    ) -> Self {
        self.own_command(name, erase(name, run), true)
    }

    /// What was registered, or every mistake in it. They are found as they
    /// are registered, so that a host that registers nothing (calyx) has no
    /// code for them.
    fn check(&self) -> Result<(), String> {
        match self.errors.is_empty() {
            true => Ok(()),
            false => Err(self.errors.join("\n")),
        }
    }

    /// Run one command as the page would call it, with `permissions` as the
    /// app's manifest has them: its answer, as JSON, or its error. No page,
    /// no window: for a plugin's own tests of its commands and refusals.
    /// Its events go nowhere (`Emitted::Gone`); a test that needs them loads
    /// an app folder ([`load`](Self::load)) and makes a document.
    pub fn invoke(&self, name: &str, args: Value, permissions: Value) -> Result<Value, String> {
        self.check()?;
        let permissions = Permissions::parse_claiming(&permissions, self.commands.plugins())?;
        let (_, work) = self.commands.prepare(
            name,
            args,
            &permissions,
            false,
            std::sync::Weak::new(),
            Folders::default(),
        )?;
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
            .unwrap_or_else(|_| Err(format!("{name} panicked")))?;
        serde_json::from_str(&answer).map_err(|e| format!("{name}: the answer is not JSON: {e}"))
    }

    /// Load an app folder the way `run` does: with these commands, claiming
    /// the plugins' permission keys. For tests, here and in plugin crates.
    pub fn load(&self, dir: &Path) -> Result<AppDir, String> {
        self.check()?;
        AppDir::load(dir, Arc::new(self.commands.clone()))
    }

    /// Keep the app's settings in `file` instead of its data directory.
    /// For tests, which must not write there.
    #[doc(hidden)]
    pub fn keep_settings_in(&self, file: PathBuf) {
        self.commands.keep_settings_in(file);
    }

    /// The handle `plugin`'s setup gets ([`Setup::events`]): to every
    /// runtime that listens. For tests, which run no setups.
    #[doc(hidden)]
    pub fn plugin_events(&self, plugin: &'static str) -> Events {
        Events::new(self.commands.hub.clone(), None, Some(plugin))
    }

    /// Everything `calyx` does (the modes are listed in `src/cli.rs`), with
    /// these commands and plugins.
    pub fn run(self) -> ExitCode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let code = match self.run_args(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("{message}");
                ExitCode::FAILURE
            }
        };
        // Last of all: the version an update installed, if one did.
        crate::updater::relaunch_installed();
        code
    }

    /// [`run`](Self::run) with these arguments.
    #[doc(hidden)]
    pub fn run_args(self, args: &[String]) -> Result<(), String> {
        self.check()?;
        crate::cli::run(args, Arc::new(self.commands), self.hooks)
    }
}
