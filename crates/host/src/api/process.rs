//! `process.*`: running other programs (`sepal/process`), under
//! `permissions.process`: `true`, or a list of program names and absolute
//! paths. Never through a shell: a program and its arguments, as they are.
//!
//! A name is looked for in the app's `PATH` and then in the usual install
//! folders ([`folders`]), because a bundle opened from Finder gets launchd's
//! `PATH`, not the shell profile's. Nothing is executed to find them.
//!
//! Output is taken, not pushed: each pipe has a thread blocked in `read`
//! that fills a buffer of at most [`BUFFER`] bytes and then waits, so the
//! child blocks on its next write as it would on a terminal nobody reads.
//! Bytes into an empty buffer send one `process.output` signal to the
//! runtime that spawned the child, and `process.read` takes what there is.
//!
//! A child is the runtime's that spawned it, the page's or the stem's, and
//! leads a process group of its own: when that runtime goes
//! (`Sink::when_gone`), or the app quits, the group is killed.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};

use serde_json::{Value, json};

use super::{Api, Scope, denied};
use crate::events::{Emitted, Events, Sink};

/// How much of one pipe's output waits for JavaScript before the pipe stops
/// being read: the stem's window size.
pub const BUFFER: usize = 256 * 1024;

/// Programs that run whatever they are given: a list that names one allows
/// anything, as `true` does. Warned about, not refused.
pub const SHELLS: [&str; 21] = [
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "ksh",
    "csh",
    "tcsh",
    "osascript",
    "powershell",
    "pwsh",
    "cmd",
    "env",
    "xargs",
    "python",
    "perl",
    "ruby",
    "node",
    "bun",
    "deno",
    "npx",
];

/// The `PATH` an app gets when it is not started from a shell: launchd's on
/// macOS, the usual session's on Linux.
const LAUNCHER_PATH: &str = if cfg!(target_os = "macos") {
    "/usr/bin:/bin:/usr/sbin:/sbin"
} else {
    "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
};

/// Where a program's name is looked for, in order: `path` (a `PATH`), then
/// the usual install folders, the system's before the user's. The folders
/// of `path` come first, so a file in a user folder cannot take the place of
/// `/usr/bin/git`.
pub fn folders(path: Option<&std::ffi::OsStr>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut add = |folder: PathBuf| {
        // A relative entry (`.`, an empty one) means the current folder,
        // which is not a place to find programs in.
        if folder.is_absolute() && !found.contains(&folder) {
            found.push(folder);
        }
    };
    path.into_iter()
        .flat_map(std::env::split_paths)
        .for_each(&mut add);
    if cfg!(target_os = "macos") {
        // What `path_helper` gives a login shell, read as files.
        let mut lists = vec![PathBuf::from("/etc/paths")];
        let mut more: Vec<PathBuf> = std::fs::read_dir("/etc/paths.d")
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        more.sort();
        lists.extend(more);
        for list in lists {
            let text = std::fs::read_to_string(list).unwrap_or_default();
            text.lines()
                .map(|line| PathBuf::from(line.trim()))
                .for_each(&mut add);
        }
        ["/opt/homebrew/bin", "/opt/homebrew/sbin", "/opt/local/bin"]
            .map(PathBuf::from)
            .into_iter()
            .for_each(&mut add);
    } else {
        ["/usr/local/bin", "/snap/bin"]
            .map(PathBuf::from)
            .into_iter()
            .for_each(&mut add);
    }
    if let Some(home) = home {
        let pnpm = if cfg!(target_os = "macos") {
            "Library/pnpm"
        } else {
            ".local/share/pnpm"
        };
        [
            ".local/bin",
            ".cargo/bin",
            // Version managers that keep one folder of shims. nvm does not:
            // its folders are per version, and the shell says which.
            ".volta/bin",
            ".local/share/mise/shims",
            ".asdf/shims",
            ".bun/bin",
            ".deno/bin",
            pnpm,
            ".nix-profile/bin",
        ]
        .into_iter()
        .for_each(|folder| add(home.join(folder)));
    }
    [
        "/nix/var/nix/profiles/default/bin",
        "/run/current-system/sw/bin",
        "/home/linuxbrew/.linuxbrew/bin",
    ]
    .map(PathBuf::from)
    .into_iter()
    .for_each(&mut add);
    if let Some(home) = home {
        add(home.join(".linuxbrew/bin"));
    }
    found
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// This app's folders: its own `PATH` first.
fn own_folders() -> Vec<PathBuf> {
    folders(std::env::var_os("PATH").as_deref(), home().as_deref())
}

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
        && !asks_to_install(path)
}

/// Whether `path` is one of Apple's stand-ins with nothing behind it. On
/// macOS `/usr/bin/git`, `python3`, `make`, `clang` and some seventy more
/// are one file under many names (hard links), which runs the real tool
/// from the developer folder. Without Xcode or the Command Line Tools it
/// only asks to install them: there, but not the program. Told apart
/// without running anything: the same file as `/usr/bin/git`, and no
/// developer folder (where `xcode-select` points, Xcode, or the tools').
fn asks_to_install(path: &Path) -> bool {
    if !cfg!(target_os = "macos") || path.parent() != Some(Path::new("/usr/bin")) {
        return false;
    }
    use std::os::unix::fs::MetadataExt;
    let (Ok(file), Ok(git)) = (path.metadata(), Path::new("/usr/bin/git").metadata()) else {
        return false;
    };
    let stand_in = file.nlink() > 1 && file.ino() == git.ino() && file.dev() == git.dev();
    stand_in
        && !(std::fs::read_link("/var/db/xcode_select_link").is_ok_and(|tools| tools.is_dir())
            || Path::new("/Applications/Xcode.app/Contents/Developer").is_dir()
            || Path::new("/Library/Developer/CommandLineTools/usr/bin").is_dir())
}

/// The file that runs for `program`, a name or an absolute path, looked for
/// in `folders`; `None` when there is none.
pub fn find(program: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    if program.contains('/') {
        let path = PathBuf::from(program);
        return (path.is_absolute() && executable(&path)).then_some(path);
    }
    folders
        .iter()
        .map(|folder| folder.join(program))
        .find(|path| executable(path))
}

/// A folder as the user would write it: `~/.cargo/bin`.
fn shown(folder: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
}

/// Why `program` cannot run: where it was looked for, and what to do.
fn not_found(program: &str, listed: bool, folders: &[PathBuf]) -> String {
    let listed = if listed {
        "is in permissions.process but "
    } else {
        ""
    };
    // Apple's stand-in is passed over: say so, or `/usr/bin` in the list
    // below reads as a mistake.
    let name = program.rsplit('/').next().unwrap_or(program);
    let tools = if asks_to_install(&Path::new("/usr/bin").join(name)) {
        format!(
            ". /usr/bin/{name} is Apple's stand-in for a tool of the Command Line Tools, which are not installed: `xcode-select --install` installs them"
        )
    } else {
        String::new()
    };
    if program.contains('/') {
        return format!("`{program}` {listed}is not an executable file{tools}");
    }
    let home = home();
    // The folders are the app's `PATH` first, each once.
    let mut own: Vec<PathBuf> = Vec::new();
    for folder in std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
    {
        if folder.is_absolute() && !own.contains(&folder) {
            own.push(folder);
        }
    }
    let mut looked = String::new();
    for (index, folder) in folders.iter().enumerate() {
        if index > 0 {
            looked.push_str(", ");
        }
        looked.push_str(&shown(folder, home.as_deref()));
        if index + 1 == own.len() {
            looked.push_str(" (this app's PATH)");
        }
    }
    let launcher = if cfg!(target_os = "macos") {
        "A bundle opened from Finder"
    } else {
        "An app started from the desktop"
    };
    format!(
        "`{program}` {listed}was not found. Looked in: {looked}. {launcher} does not get the PATH your shell profile sets: install the program in one of these folders, or list its absolute path{tools}"
    )
}

/// A name without its version: `python3.12` is `python`.
fn runner(program: &str) -> Option<&'static str> {
    let name = program.rsplit('/').next().unwrap_or(program);
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    SHELLS.into_iter().find(|shell| *shell == name)
}

/// What dev says about `permissions.process` when the app starts: the
/// entries that can run anything, and the names a bundle would not run as
/// dev does, because it is not started from a shell.
pub fn warnings(scope: &Scope) -> Vec<String> {
    let home = home();
    let dev = own_folders();
    let bundle = folders(Some(LAUNCHER_PATH.as_ref()), home.as_deref());
    warnings_for(scope, &dev, &bundle)
}

fn warnings_for(scope: &Scope, dev: &[PathBuf], bundle: &[PathBuf]) -> Vec<String> {
    let entries = match scope {
        Scope::None => return Vec::new(),
        Scope::All => {
            return vec![
                "permissions.process is true: the app can run any program. List the programs it needs instead".to_owned(),
            ];
        }
        Scope::Some(entries) => entries,
    };
    let mut warnings = Vec::new();
    for entry in entries {
        if let Some(shell) = runner(entry) {
            warnings.push(format!(
                "permissions.process lists `{entry}`: {shell} runs whatever it is given, so the app can run any program"
            ));
        }
        if entry.contains('/') {
            continue;
        }
        let real = |path: Option<PathBuf>| path.map(|path| path.canonicalize().unwrap_or(path));
        let (here, there) = (find(entry, dev), find(entry, bundle));
        match (real(here.clone()), real(there.clone())) {
            (Some(_), None) => warnings.push(format!(
                "permissions.process: `{entry}` is {} here, which only your shell's PATH has: the bundled app will not find it. Install it in a usual folder, or list its absolute path",
                here.unwrap().display()
            )),
            (Some(ours), Some(theirs)) if ours != theirs => warnings.push(format!(
                "permissions.process: `{entry}` is {} here, but the bundled app will run {}: it does not get your shell's PATH. List the absolute path to run the same one",
                here.unwrap().display(),
                there.unwrap().display()
            )),
            _ => {}
        }
    }
    warnings
}

/// Refused here, before a thread starts: what the key does not allow.
pub(super) fn check(api: &Api, action: &str, args: &Value) -> Result<(), String> {
    let scope = &api.permissions.process;
    match action {
        "spawn" | "which" => {
            let program = args["program"].as_str().ok_or_else(|| {
                format!("process.{action}: bad arguments: expected {{ program }}")
            })?;
            let allowed = match scope {
                Scope::All => true,
                Scope::Some(entries) => entries.iter().any(|entry| entry == program),
                Scope::None => false,
            };
            if !allowed {
                return Err(denied(&format!("running {program}"), "process"));
            }
            if program.contains('/') && !program.starts_with('/') {
                return Err(format!(
                    "process.{action}: {program:?} must be a program's name or an absolute path"
                ));
            }
            Ok(())
        }
        "read" | "write" | "close" | "kill" if *scope == Scope::None => {
            Err(denied("running programs", "process"))
        }
        "read" | "write" | "close" | "kill" => Ok(()),
        _ => Err(format!("this host has no call named process.{action}")),
    }
}

/// Every child of an `App`'s runtimes, so that none outlives them.
#[derive(Default)]
pub struct Children {
    next: AtomicU64,
    running: Mutex<Table>,
}

#[derive(Default)]
struct Table {
    by_id: HashMap<u64, Arc<Running>>,
    /// The runtimes with children, whose end is waited for: one
    /// `when_gone` each, however many programs it runs.
    runtimes: std::collections::HashSet<usize>,
    /// The app is quitting: nothing more starts.
    closed: bool,
}

struct Running {
    id: u64,
    /// The runtime that spawned it: its sink's address.
    owner: usize,
    /// The child's pid, and its group's id. Ours to signal until the child
    /// is reaped (`State::exit`), which keeps the number from being reused.
    pid: i32,
    events: Events,
    state: Mutex<State>,
    /// Room in a full buffer, or no more need of one.
    room: Condvar,
    stdin: Mutex<Option<ChildStdin>>,
}

#[derive(Default)]
struct State {
    /// stdout and stderr.
    pipes: [Pipe; 2],
    /// JavaScript was told there is something to take, and has not yet.
    signalled: bool,
    /// Set when the child is reaped, after both pipes ended.
    exit: Option<Value>,
    /// Its runtime has gone: what it still writes is dropped.
    gone: bool,
}

#[derive(Default)]
struct Pipe {
    bytes: Vec<u8>,
    ended: bool,
}

impl Running {
    /// Tell the runtime once that there is something to take. Counted only
    /// when it was queued: unheard, the next bytes try again.
    fn signal(&self, state: &mut State) {
        if state.signalled || state.gone {
            return;
        }
        match self
            .events
            .emit("process.output", &json!({ "id": self.id }))
        {
            Emitted::Sent => state.signalled = true,
            // Its runtime has gone, and nobody will take this: the child
            // ends here, as `abandon` would end it.
            Emitted::Gone => {
                state.gone = true;
                self.kill(state, libc::SIGKILL);
                self.room.notify_all();
            }
            _ => {}
        }
    }

    /// Read `pipe` to its end into the buffer `which`, waiting while that
    /// is full.
    fn pump(&self, which: usize, mut pipe: impl Read) {
        let mut chunk = vec![0; 64 * 1024];
        loop {
            let count = match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            let mut state = self.state.lock().unwrap();
            while state.pipes[which].bytes.len() >= BUFFER && !state.gone {
                state = self.room.wait(state).unwrap();
            }
            if !state.gone {
                state.pipes[which].bytes.extend_from_slice(&chunk[..count]);
                self.signal(&mut state);
            }
        }
        self.state.lock().unwrap().pipes[which].ended = true;
    }

    /// Send `signal` to the child's group, while there is one.
    fn kill(&self, state: &State, signal: i32) {
        if state.exit.is_none() {
            // SAFETY: the pid is the child's until it is reaped, which
            // happens with this lock held.
            unsafe { libc::kill(-self.pid, signal) };
        }
    }

    /// The runtime has gone: kill the group, and let the pipes' threads
    /// run to the end.
    fn abandon(&self) {
        let mut state = self.state.lock().unwrap();
        state.gone = true;
        self.kill(&state, libc::SIGKILL);
        self.room.notify_all();
        drop(state);
        // Without `try_lock` this would wait behind a write the child
        // never read.
        if let Ok(mut stdin) = self.stdin.try_lock() {
            stdin.take();
        }
    }
}

impl Children {
    /// Kill the children the runtime `owner` spawned: it has gone.
    fn abandon(&self, owner: usize) {
        let mut table = self.running.lock().unwrap();
        table.runtimes.remove(&owner);
        table.by_id.retain(|_, running| {
            if running.owner == owner {
                running.abandon();
            }
            running.owner != owner
        });
    }

    /// The app is quitting: kill every child, and start no more.
    pub(crate) fn close(&self) {
        let mut table = self.running.lock().unwrap();
        table.closed = true;
        for (_, running) in table.by_id.drain() {
            running.abandon();
        }
    }

    fn get(&self, id: u64) -> Result<Arc<Running>, String> {
        let table = self.running.lock().unwrap();
        table
            .by_id
            .get(&id)
            .cloned()
            .ok_or_else(|| "this process has ended".to_owned())
    }

    fn spawn(self: &Arc<Self>, by: &Caller, args: &Value) -> Result<Value, String> {
        let program = args["program"].as_str().unwrap_or_default();
        let folders = own_folders();
        let path =
            find(program, &folders).ok_or_else(|| not_found(program, by.listed, &folders))?;
        let mut command = Command::new(&path);
        for argument in args["args"].as_array().into_iter().flatten() {
            command.arg(
                argument
                    .as_str()
                    .ok_or("process.spawn: bad arguments: `args` must be strings")?,
            );
        }
        // The folders the program was looked for in, so that what it runs
        // by name (`#!/usr/bin/env node`) is found as it was.
        if let Ok(path) = std::env::join_paths(&folders) {
            command.env("PATH", path);
        }
        for (name, value) in args["env"].as_object().into_iter().flatten() {
            command.env(
                name,
                value
                    .as_str()
                    .ok_or("process.spawn: bad arguments: `env` values must be strings")?,
            );
        }
        if let Some(cwd) = args["cwd"].as_str() {
            command.current_dir(cwd);
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // A group of its own, which `kill` and the runtime's end reach
            // whole: `npm run` and a script's own children too.
            .process_group(0);

        // Held to the end: were this the last reference, dropping it with
        // the table locked would end the runtime's children from in here.
        let runtime = by
            .runtime
            .upgrade()
            .ok_or("the runtime that asked for the program has gone")?;
        let owner = Arc::as_ptr(&runtime) as usize;
        let mut table = self.running.lock().unwrap();
        if table.closed {
            return Err("the app is quitting".into());
        }
        if table.runtimes.insert(owner) {
            // Not a weak reference: the last runtime's end is the app's,
            // and these children have to outlive the `Api` by that much.
            let children = self.clone();
            runtime.when_gone(move || children.abandon(owner));
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("cannot run {}: {error}", path.display()))?;
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let running = Arc::new(Running {
            id,
            owner,
            pid: child.id() as i32,
            events: by.events.clone(),
            state: Mutex::default(),
            room: Condvar::new(),
            stdin: Mutex::new(child.stdin.take()),
        });
        table.by_id.insert(id, running.clone());
        drop(table);

        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        let errors = running.clone();
        let stderr = std::thread::Builder::new()
            .name("sepal-process-stderr".into())
            .spawn(move || errors.pump(1, stderr.unwrap()));
        let pid = running.pid;
        let started = std::thread::Builder::new()
            .name("sepal-process".into())
            .spawn(move || {
                running.pump(0, stdout.unwrap());
                match stderr {
                    Ok(stderr) => drop(stderr.join()),
                    Err(_) => running.state.lock().unwrap().pipes[1].ended = true,
                }
                running.reap(child);
            });
        if let Err(error) = started {
            // Nothing will read it or wait for it.
            // SAFETY: just spawned, and not reaped.
            unsafe { libc::kill(-pid, libc::SIGKILL) };
            self.running.lock().unwrap().by_id.remove(&id);
            return Err(format!("cannot start a thread for the process: {error}"));
        }
        Ok(json!({ "id": id, "pid": pid }))
    }
}

impl Running {
    /// Wait for the child, after its output ended, and say how it ended.
    fn reap(&self, mut child: Child) {
        // Wait without reaping: the zombie keeps the pid, so a `kill` that
        // comes now still reaches this group and no other.
        loop {
            // SAFETY: `info` is only written to.
            let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
            let waited = unsafe {
                libc::waitid(
                    libc::P_PID,
                    self.pid as libc::id_t,
                    &mut info,
                    libc::WEXITED | libc::WNOWAIT,
                )
            };
            if waited == 0
                || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
            {
                break;
            }
        }
        let mut state = self.state.lock().unwrap();
        state.exit = Some(match child.wait() {
            Ok(status) => {
                json!({ "code": status.code(), "signal": status.signal().map(signal_name) })
            }
            Err(_) => json!({ "code": null, "signal": null }),
        });
        // A signal of its own when nothing is waiting to be taken: `read`
        // then answers with the exit alone.
        self.signal(&mut state);
    }
}

const SIGNALS: [(&str, i32); 5] = [
    ("SIGTERM", libc::SIGTERM),
    ("SIGKILL", libc::SIGKILL),
    ("SIGINT", libc::SIGINT),
    ("SIGHUP", libc::SIGHUP),
    ("SIGQUIT", libc::SIGQUIT),
];

fn signal_name(signal: i32) -> String {
    SIGNALS
        .iter()
        .find(|(_, number)| *number == signal)
        .map(|(name, _)| (*name).to_owned())
        .unwrap_or_else(|| signal.to_string())
}

/// How many bytes at the end of `bytes` start a UTF-8 character and do not
/// finish it: they wait for the next read.
fn unfinished(bytes: &[u8]) -> usize {
    for back in 1..=bytes.len().min(3) {
        let byte = bytes[bytes.len() - back];
        let needs = match byte {
            0x80..=0xBF => continue,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => 1,
        };
        return if needs > back { back } else { 0 };
    }
    0
}

/// Take a pipe's text, leaving a character cut by the read for later.
fn take_text(pipe: &mut Pipe) -> String {
    let keep = if pipe.ended {
        0
    } else {
        unfinished(&pipe.bytes)
    };
    let rest = pipe.bytes.split_off(pipe.bytes.len() - keep);
    let text = String::from_utf8_lossy(&pipe.bytes).into_owned();
    pipe.bytes = rest;
    text
}

/// Who makes a `process.*` call: a runtime, not the `Api`, which the page
/// and the stem share and which outlives a page whose stem stays.
pub(super) struct Caller {
    children: Arc<Children>,
    runtime: Weak<Sink>,
    /// The runtime's events, for a child's signal.
    events: Events,
    /// The key is a list, not `true`: said when a program is not found.
    listed: bool,
}

impl Caller {
    pub(super) fn new(api: &Api, runtime: Weak<Sink>, events: Events) -> Self {
        Self {
            children: api.commands.children().clone(),
            runtime,
            events,
            listed: matches!(api.permissions.process, Scope::Some(_)),
        }
    }
}

/// `process.*`, on a worker thread.
pub(super) fn call(by: &Caller, action: &str, args: &Value) -> Result<String, String> {
    let children = &by.children;
    let running = || {
        let id = args["id"]
            .as_u64()
            .ok_or_else(|| format!("process.{action}: bad arguments: expected {{ id }}"))?;
        children.get(id)
    };
    let answer = match action {
        "which" => {
            let program = args["program"].as_str().unwrap_or_default();
            json!(find(program, &own_folders()))
        }
        "spawn" => children.spawn(by, args)?,
        // What the child wrote since the last read, and how it ended once
        // it has and all of its output is taken.
        "read" => {
            let running = running()?;
            let mut state = running.state.lock().unwrap();
            let [stdout, stderr] = &mut state.pipes;
            let mut answer = json!({ "stdout": take_text(stdout), "stderr": take_text(stderr) });
            state.signalled = false;
            running.room.notify_all();
            let exit = state.exit.clone();
            // Not with the table's lock inside this one: `abandon` takes
            // them the other way round.
            drop(state);
            if let Some(exit) = exit {
                answer["exit"] = exit;
                children.running.lock().unwrap().by_id.remove(&running.id);
            }
            answer
        }
        "write" => {
            let data = args["data"]
                .as_str()
                .ok_or("process.write: bad arguments: expected { id, data }")?;
            let running = running()?;
            let mut stdin = running.stdin.lock().unwrap();
            let pipe = stdin.as_mut().ok_or("the process's input is closed")?;
            pipe.write_all(data.as_bytes())
                .map_err(|error| format!("cannot write to the process: {error}"))?;
            Value::Null
        }
        "close" => {
            running()?.stdin.lock().unwrap().take();
            Value::Null
        }
        "kill" => {
            let name = args["signal"].as_str().unwrap_or("SIGTERM");
            let (_, signal) = SIGNALS
                .iter()
                .find(|(known, _)| *known == name)
                .ok_or_else(|| {
                    format!("process.kill: {name:?} is not a signal this sends: SIGTERM, SIGKILL, SIGINT, SIGHUP or SIGQUIT")
                })?;
            // Ended already is not an error: the two race.
            if let Ok(running) = running() {
                running.kill(&running.state.lock().unwrap(), *signal);
            }
            Value::Null
        }
        _ => return Err(format!("this host has no call named process.{action}")),
    };
    Ok(answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_cut_by_a_read_waits_for_the_rest() {
        let text = "héllo €";
        let bytes = text.as_bytes();
        for cut in 0..=bytes.len() {
            let mut pipe = Pipe {
                bytes: bytes[..cut].to_vec(),
                ended: false,
            };
            let mut taken = take_text(&mut pipe);
            pipe.bytes.extend_from_slice(&bytes[cut..]);
            pipe.ended = true;
            taken.push_str(&take_text(&mut pipe));
            assert_eq!(taken, text, "cut at {cut}");
        }
        // Not text at all: replaced, never kept back for ever.
        let mut pipe = Pipe {
            bytes: vec![b'a', 0xFF, 0xFF, 0xFF, 0xFF],
            ended: false,
        };
        assert_eq!(take_text(&mut pipe), "a\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}");
    }

    /// Apple's stand-ins are one file under many names; with the tools
    /// installed, as on any machine that builds this, they are the tools.
    #[cfg(target_os = "macos")]
    #[test]
    fn apples_stand_ins_count_when_the_tools_are_installed() {
        use std::os::unix::fs::MetadataExt;
        let (git, make) = ("/usr/bin/git", "/usr/bin/make");
        let inode = |path: &str| Path::new(path).metadata().unwrap().ino();
        assert_eq!(
            inode(git),
            inode(make),
            "no longer one file: see asks_to_install"
        );
        assert_ne!(inode(git), inode("/usr/bin/env"));
        assert!(!asks_to_install(Path::new(git)));
        assert!(!asks_to_install(Path::new("/usr/bin/env")));
        assert_eq!(
            find("git", &[PathBuf::from("/usr/bin")]),
            Some(PathBuf::from(git))
        );
    }

    #[test]
    fn the_shells_are_known_by_name_and_version() {
        assert_eq!(runner("npx"), Some("npx"));
        assert_eq!(runner("/opt/homebrew/bin/bun"), Some("bun"));
        assert_eq!(runner("/bin/sh"), Some("sh"));
        assert_eq!(runner("python3.12"), Some("python"));
        assert_eq!(runner("node"), Some("node"));
        assert_eq!(runner("git"), None);
        assert_eq!(runner("shellcheck"), None);
    }

    /// Two trees of folders: dev's `PATH` has a `tool` the bundle's lookup
    /// finds elsewhere, and a `mine` it does not find at all.
    #[test]
    fn dev_warns_when_the_bundle_would_run_something_else() {
        let root = std::env::temp_dir().join(format!("sepal-process-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let program = |folder: &str, name: &str| {
            let folder = root.join(folder);
            std::fs::create_dir_all(&folder).unwrap();
            let path = folder.join(name);
            std::fs::write(&path, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            folder
        };
        let shell = program("shell", "tool");
        program("shell", "mine");
        let system = program("system", "tool");
        program("system", "same");
        // One file under two names, as Homebrew links its programs.
        std::os::unix::fs::symlink(system.join("same"), shell.join("same")).unwrap();
        std::fs::write(system.join("data"), "not a program").unwrap();
        let dev = [shell.clone(), system.clone()];
        let bundle = [system.clone()];

        assert_eq!(find("tool", &dev), Some(shell.join("tool")));
        assert_eq!(find("tool", &bundle), Some(system.join("tool")));
        assert_eq!(find("data", &bundle), None, "not executable");
        assert_eq!(find("system", &[root.clone()]), None, "a folder");

        let list = |names: &[&str]| Scope::Some(names.iter().map(|n| n.to_string()).collect());
        let warnings = warnings_for(&list(&["tool", "mine", "same", "absent"]), &dev, &bundle);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings[0].contains("`tool`") && warnings[0].contains("will run"));
        assert!(warnings[1].contains("`mine`") && warnings[1].contains("will not find"));

        let shells = warnings_for(&list(&["bash", "/usr/bin/python3"]), &dev, &bundle);
        assert!(shells[0].contains("`bash`") && shells[1].contains("python runs whatever"));
        assert_eq!(warnings_for(&Scope::All, &dev, &bundle).len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_folders_keep_the_path_first_and_each_once() {
        let home = Path::new("/home/someone");
        let found = folders(Some("/usr/bin:.::/opt/x:/usr/bin".as_ref()), Some(home));
        assert_eq!(found[0], Path::new("/usr/bin"));
        assert_eq!(found[1], Path::new("/opt/x"));
        assert!(found.iter().all(|folder| folder.is_absolute()));
        let at = |folder: &str| found.iter().position(|f| f == Path::new(folder)).unwrap();
        assert!(at("/home/someone/.local/bin") < at("/home/someone/.cargo/bin"));
        assert!(at("/home/someone/.cargo/bin") < at("/home/someone/.volta/bin"));
        assert!(at("/home/someone/.nix-profile/bin") < at("/nix/var/nix/profiles/default/bin"));
        assert_eq!(
            found.iter().filter(|f| *f == Path::new("/usr/bin")).count(),
            1
        );
    }
}
