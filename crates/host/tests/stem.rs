//! The stem: the app's server code on its own thread (`stem.rs`), and the
//! page's requests to the app's origin that it answers (`api/http.rs`).
//!
//! The app is examples/stem: a page, and `_server/index.js`, a fetch-style
//! handler with a route for each thing tested here. A copy of it per test,
//! so a test can change the manifest.
//!
//! The stem runs on real time, so these tests wait in real time for what it
//! does, while the page's virtual time moves in steps (`run`).
//!
//! Build the app first: `pnpm run build` in the repository root.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use sepal::SvelteDocument;
use sepal::app::AppDir;
use sepal::stem::{Message, Reply, Request};

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A copy of the built fixture, with `edit` applied to its manifest.
fn fixture(name: &str, edit: impl FnOnce(&mut Value)) -> AppDir {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir: PathBuf =
        std::env::temp_dir().join(format!("sepal-stem-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let built = root.join("../../examples/stem/dist");
    assert!(
        built.join("_server/index.js").is_file(),
        "run `pnpm run build` in the repository root first"
    );
    copy_dir(&built, &dir);
    let path = dir.join("app.json");
    let mut manifest: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    edit(&mut manifest);
    fs::write(&path, manifest.to_string()).unwrap();
    AppDir::from_dir(&dir).unwrap()
}

fn open(app: &AppDir) -> SvelteDocument {
    let mut doc = SvelteDocument::for_app(app).unwrap();
    doc.layout(480, 320);
    doc
}

/// Run `script` in the page, which fills `globalThis.seen` and sets
/// `globalThis.done`. Returns `seen`.
fn run(doc: &mut SvelteDocument, script: &str) -> Value {
    let wrapped = format!(
        "globalThis.seen = {{}}; globalThis.done = false;
         (async () => {{ {script} }})().then(
             () => (globalThis.done = true),
             (error) => {{ globalThis.seen.error = String(error); globalThis.done = true; }}
         );
         'started'"
    );
    doc.js().eval_string(&wrapped).unwrap();
    let started = Instant::now();
    while doc.js().eval_string("String(globalThis.done)").unwrap() != "true" {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{script} never finished"
        );
        doc.wait(0.02);
        std::thread::sleep(Duration::from_millis(2));
    }
    let seen: Value = serde_json::from_str(
        &doc.js()
            .eval_string("JSON.stringify(globalThis.seen)")
            .unwrap(),
    )
    .unwrap();
    assert!(seen["error"].is_null(), "{script}: {}", seen["error"]);
    seen
}

/// `[status, text]` of a request, for scripts.
const TEXT: &str = "const text = async (path, init) => {
    const response = await fetch(path, init);
    return [response.status, await response.text()];
};";

#[test]
fn files_are_files_and_the_rest_of_the_origin_is_the_stems() {
    let app = fixture("routing", |_| {});
    let mut doc = open(&app);
    let seen = run(
        &mut doc,
        &format!(
            "{TEXT}
             seen.file = await text('/hello.txt');
             seen.head = (await fetch('/hello.txt', {{ method: 'HEAD' }})).status;
             seen.api = await text('/api/hello');
             seen.post = await text('/hello.txt', {{ method: 'POST', body: 'x' }});
             seen.echo = JSON.parse((await text('/api/echo?a=1', {{ method: 'PUT', body: 'payload' }}))[1]);
             seen.server = await text('/_server/index.js');
             seen.throws = await text('/api/throws');
             seen.after_throw = await text('/api/hello');
             try {{ await import('http://app.localhost/_server/index.js'); seen.import = 'loaded'; }}
             catch (error) {{ seen.import = String(error.message); }}"
        ),
    );
    assert_eq!(seen["file"], json!([200, "a file from the app folder\n"]));
    assert_eq!(seen["head"], 200);
    assert_eq!(seen["api"], json!([200, "hello from the stem"]));
    // A file, but not a GET: the stem's.
    assert_eq!(seen["post"], json!([404, "nothing at /hello.txt"]));
    assert_eq!(
        seen["echo"],
        json!({ "method": "PUT", "path": "/api/echo?a=1", "body": "payload", "cookie": null })
    );
    // The server code is never the page's to read or run.
    assert_eq!(seen["server"], json!([404, "nothing at /_server/index.js"]));
    assert!(
        seen["import"].as_str().unwrap().contains("not found"),
        "{}",
        seen["import"]
    );
    // A handler that throws gives the page a 500, and the stem goes on.
    assert_eq!(seen["throws"], json!([500, "Internal Error"]));
    assert_eq!(seen["after_throw"], json!([200, "hello from the stem"]));
    // What the page asked for while it started.
    let answer = doc.query("#answer").unwrap();
    assert_eq!(doc.text(answer), "hello from the stem");

    // Without `server: true` there is no stem, and the origin is only files.
    let app = fixture("routing-off", |manifest| manifest["server"] = json!(false));
    let mut doc = open(&app);
    assert!(doc.stem().is_none());
    let seen = run(
        &mut doc,
        &format!(
            "{TEXT} seen.api = await text('/api/hello'); seen.post = await text('/hello.txt', {{ method: 'POST' }});"
        ),
    );
    assert_eq!(seen["api"], json!([404, ""]));
    assert_eq!(seen["post"], json!([405, ""]));
}

#[test]
fn context_follows_each_request_through_host_calls_and_timers() {
    let app = fixture("context", |_| {});
    let mut doc = open(&app);
    // `a` waits longer, so `b` runs in between, and both make a host call
    // (the file) and wait on a timer, in the stem.
    let seen = run(
        &mut doc,
        "const ask = async (who, ms) => (await fetch(`/api/context?who=${who}&ms=${ms}`)).json();
         [seen.a, seen.b] = await Promise.all([ask('a', 40), ask('b', 5)]);",
    );
    assert_eq!(
        seen["a"],
        json!({ "who": "a", "file": "a file from the app folder" })
    );
    assert_eq!(
        seen["b"],
        json!({ "who": "b", "file": "a file from the app folder" })
    );
}

#[test]
fn responses_stream_and_keep_alive_comments_are_dropped() {
    let app = fixture("stream", |_| {});
    let mut doc = open(&app);
    // The second event is sent only once the page asks for it, after it has
    // read the first: so the first came while the response was still open.
    // A keep-alive comment follows each event, and none reaches the page.
    let seen = run(
        &mut doc,
        "const response = await fetch('/api/events');
         seen.type = response.headers.get('content-type');
         const reader = response.body.getReader();
         const decoder = new TextDecoder();
         const read = async () => {
             const { value, done } = await reader.read();
             return done ? null : decoder.decode(value);
         };
         seen.first = await read();
         await fetch('/api/release', { method: 'POST' });
         seen.second = await read();
         seen.end = await read();",
    );
    assert_eq!(seen["type"], "text/event-stream");
    assert_eq!(seen["first"], "data: 1\n\n");
    assert_eq!(seen["second"], "data: 2\n\n");
    assert_eq!(seen["end"], Value::Null);

    // Cancelled while a read waits for the next event: the stem's stream
    // is cancelled too, and stops.
    let seen = run(
        &mut doc,
        "const response = await fetch('/api/events');
         const reader = response.body.getReader();
         await reader.read();
         const waiting = reader.read();
         await reader.cancel();
         seen.waiting = (await waiting).done;
         const deadline = Date.now() + 5000;
         do { seen.cancelled = await (await fetch('/api/cancelled')).json(); }
         while (seen.cancelled === 0 && Date.now() < deadline);",
    );
    assert_eq!(seen["waiting"], true);
    assert_eq!(seen["cancelled"], 1);
}

#[test]
fn cookies_the_stem_sets_are_ignored() {
    let app = fixture("cookies", |_| {});
    let mut doc = open(&app);
    // No jar yet: a cookie lasts for the request that sets it. JavaScript
    // never sees `Set-Cookie`, as in a browser.
    let seen = run(
        &mut doc,
        "const response = await fetch('/api/cookies/set');
         seen.text = await response.text();
         seen.shown = response.headers.get('set-cookie');
         seen.next = (await (await fetch('/api/echo')).json()).cookie;",
    );
    assert_eq!(seen["text"], "set");
    assert_eq!(seen["shown"], Value::Null);
    assert_eq!(seen["next"], Value::Null);
}

#[test]
fn storage_changes_reach_the_stem_before_the_requests_made_after_them() {
    let app = fixture("storage", |_| {});
    let mut doc = open(&app);
    // Four calls in one turn: each request sees the change made before it,
    // and not the one made after.
    let seen = run(
        &mut doc,
        "const change = (id, value) => __sb_host.call(id, 'storage.change', JSON.stringify([['k', value]]));
         change(900001, 'v1');
         const first = fetch('/api/storage?key=k');
         change(900002, 'v2');
         const second = fetch('/api/storage?key=k');
         seen.first = await (await first).json();
         seen.second = await (await second).json();
         change(900003, null);
         seen.removed = await (await fetch('/api/storage?key=k')).json();",
    );
    assert_eq!(seen["first"], "v1");
    assert_eq!(seen["second"], "v2");
    assert_eq!(seen["removed"], Value::Null);
}

#[test]
fn the_stem_is_refused_what_the_manifest_does_not_allow() {
    let app = fixture("refusals", |_| {});
    let mut doc = open(&app);
    let seen = run(
        &mut doc,
        "seen.refused = await (await fetch('/api/refusals')).json();",
    );
    let refused = &seen["refused"];
    let says = |name: &str, what: &str| {
        let message = refused[name].as_str().unwrap_or_default();
        assert!(message.contains(what), "{name}: {message}");
    };
    says("fs", "is not allowed: add it to `permissions.fs`");
    // Run on the main thread, through the document, and refused there.
    says("window", "changing the window is not allowed");
    says("clipboard", "using the clipboard is not allowed");
    says("os", "reading the system's details is not allowed");
    says("settings", "using the app's settings is not allowed");
    #[cfg(unix)]
    says("process", "running sh is not allowed");
    says("secrets", "using the keychain is not allowed");
    says("notifications", "showing notifications is not allowed");
    says("network", "a request to https://example.com is not allowed");
    says("node:fs", "there is no Node here");
    says("page module", "server code loads only from _server/");
}

/// The stem has `navigator` too, the user's locales and the platform,
/// without a permission.
#[test]
fn the_stem_has_navigator() {
    let app = fixture("locales", |_| {});
    let mut doc = open(&app);
    let seen = run(
        &mut doc,
        "seen.navigator = await (await fetch('/api/navigator')).json();",
    );
    assert_eq!(
        seen["navigator"]["languages"],
        serde_json::json!(sepal::api::locales())
    );
    let platform = if cfg!(target_os = "macos") {
        "MacIntel"
    } else if cfg!(windows) {
        "Win32"
    } else if cfg!(target_arch = "aarch64") {
        "Linux aarch64"
    } else {
        "Linux x86_64"
    };
    assert_eq!(seen["navigator"]["platform"], platform);
}

/// `calyx --compile` compiles `_server/` too, reading it as the stem does,
/// and the stem loads that bytecode.
#[cfg(not(feature = "engine-v8"))]
#[test]
fn the_server_code_runs_from_bytecode() {
    let app = fixture("bytecode", |_| {});
    let dir = app.dir.clone().unwrap();
    let done = sepal::js::compile_folder(&dir).unwrap();
    assert!(done.left.is_empty(), "{:?}", done.left);
    assert!(dir.join("_server/index.js.qbc").is_file());
    let mut doc = open(&AppDir::from_dir(&dir).unwrap());
    let seen = run(
        &mut doc,
        "seen.source = await (await fetch('/api/source')).text();
         seen.hello = await (await fetch('/api/hello')).text();",
    );
    assert!(
        seen["source"].as_str().unwrap().contains("[native code]"),
        "{}",
        seen["source"]
    );
    assert_eq!(seen["hello"], "hello from the stem");
}

#[test]
fn the_stem_sleeps_until_something_arrives() {
    let app = fixture("sleeps", |_| {});
    let mut doc = open(&app);
    run(&mut doc, "await fetch('/api/hello');");
    let status = doc.stem().unwrap().status();

    // Idle: nothing wakes it.
    let idle = status.wakes();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(status.wakes(), idle, "the stem woke with nothing to do");

    // A request that sets a timer: one wake-up for the request, one for the
    // timer, and none after.
    run(&mut doc, "await (await fetch('/api/timer?ms=150')).text();");
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(status.wakes(), idle + 2);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(status.wakes(), idle + 2, "the stem woke with nothing to do");
    let seen = run(
        &mut doc,
        "seen.fired = await (await fetch('/api/fired')).json();",
    );
    assert_eq!(seen["fired"], 1);
}

#[test]
fn a_large_streamed_body_does_not_run_ahead_of_the_page() {
    let app = fixture("backpressure", |_| {});
    let mut doc = open(&app);
    // 10 MB in 64 KB chunks, made as they are asked for. The page reads one,
    // then holds its thread for 300 ms and reads nothing: the stem may fill
    // its window (256 KB) and no more.
    let seen = run(
        &mut doc,
        "const response = await fetch('/api/big');
         const reader = response.body.getReader();
         let total = (await reader.read()).value.length;
         const until = Date.now() + 300;
         while (Date.now() < until);
         seen.pulled = await (await fetch('/api/pulled')).json();
         for (;;) {
             const { value, done } = await reader.read();
             if (done) break;
             total += value.length;
         }
         seen.total = total;",
    );
    let pulled = seen["pulled"].as_u64().unwrap();
    assert!(
        pulled <= 10,
        "the stem made {pulled} of 160 chunks ahead of the page"
    );
    assert_eq!(seen["total"], 160 * 64 * 1024);
}

#[test]
fn stopping_interrupts_a_handler_that_never_returns() {
    let app = fixture("spin", |_| {});
    let mut doc = open(&app);
    run(&mut doc, "await fetch('/api/hello');");
    doc.js().eval("fetch('/api/spin').catch(() => {})").unwrap();
    let status = doc.stem().unwrap().status();
    // The request leaves at the end of the turn; then the stem spins.
    let wakes = status.wakes();
    let sent = Instant::now();
    while status.wakes() == wakes {
        assert!(
            sent.elapsed() < Duration::from_secs(5),
            "the request never reached the stem"
        );
        doc.wait(0.02);
    }
    std::thread::sleep(Duration::from_millis(100));
    let stopping = Instant::now();
    drop(doc);
    let took = stopping.elapsed();
    assert!(took < Duration::from_millis(1000), "stopping took {took:?}");
    assert!(!status.running());
}

#[test]
fn stopping_right_after_start_interrupts_an_entry_that_never_returns() {
    let app = fixture("spin-at-load", |_| {});
    let dir = app.dir.clone().unwrap();
    fs::write(dir.join("_server/index.js"), "for (;;);").unwrap();
    let _ = fs::remove_file(dir.join("_server/index.js.qbc"));
    let bound = Duration::from_millis(250);

    // Stopped at once, most often before the thread has made its engine and
    // stored its interrupt: the entry must not run unstopped.
    let folder = sepal::net::AppFolder::new(Some(&dir));
    for _ in 0..10 {
        let api = Arc::new(sepal::api::Api::new(Default::default(), None));
        let (calls, _main_calls) = std::sync::mpsc::channel();
        let main = sepal::stem::MainThread {
            calls,
            waker: Arc::default(),
        };
        let stem = sepal::stem::Stem::start(&folder, api, main, false).unwrap();
        let status = stem.status();
        let stopping = Instant::now();
        drop(stem);
        let took = stopping.elapsed();
        assert!(took < bound, "stopping took {took:?}");
        assert!(!status.running());
    }

    // And as the window stops it, once the page is up and the entry spins.
    let doc = open(&AppDir::from_dir(&dir).unwrap());
    let status = doc.stem().unwrap().status();
    let stopping = Instant::now();
    drop(doc);
    let took = stopping.elapsed();
    assert!(took < bound, "stopping took {took:?}");
    assert!(!status.running());
}

/// Stopped at every point of its start: before its thread has an engine,
/// while `_server/` loads and links, and once it runs. A stop that
/// interrupted the linking used to abort the process when the runtime was
/// freed (`crates/rquickjs-sys/PATCH.md`, change 3).
#[test]
fn many_stems_stopped_right_after_they_start() {
    let app = fixture("many", |_| {});
    for i in 0..100 {
        let doc = SvelteDocument::for_app(&app).unwrap();
        std::thread::sleep(Duration::from_micros(i % 20 * 500));
        drop(doc);
    }
}

#[test]
fn an_entry_that_throws_while_it_loads_leaves_the_app_running() {
    let app = fixture("broken-entry", |_| {});
    let dir = app.dir.clone().unwrap();
    fs::write(
        dir.join("_server/index.js"),
        "throw new Error('broken at load');",
    )
    .unwrap();
    let _ = fs::remove_file(dir.join("_server/index.js.qbc"));
    let mut doc = open(&AppDir::from_dir(&dir).unwrap());
    // Every request to the stem says why; files and the page go on.
    let seen = run(
        &mut doc,
        &format!(
            "{TEXT}
             const why = (path) => fetch(path).then(() => 'answered', (error) => error.message);
             seen.first = await why('/api/hello');
             seen.again = await why('/api/echo');
             seen.file = await text('/hello.txt');"
        ),
    );
    for name in ["first", "again"] {
        let message = seen[name].as_str().unwrap();
        assert!(
            message.contains("did not start") && message.contains("broken at load"),
            "{name}: {message}"
        );
    }
    assert_eq!(seen["file"], json!([200, "a file from the app folder\n"]));
    let answer = doc.query("#answer").unwrap();
    assert!(
        doc.text(answer).contains("broken at load"),
        "{}",
        doc.text(answer)
    );
    let status = doc.stem().unwrap().status();
    drop(doc);
    assert!(!status.running());
}

#[test]
fn the_stem_stops_with_the_document() {
    let app = fixture("stops", |_| {});
    let mut doc = open(&app);
    run(&mut doc, "await fetch('/api/hello');");
    let status = doc.stem().unwrap().status();
    assert!(status.running());
    drop(doc);
    assert!(!status.running());
}

/// A request straight to the stem, as the page's would arrive: the head and
/// the whole body.
fn ask(stem: &sepal::stem::Stem, id: u64, path: &str) -> (u16, String) {
    let (reply, replies) = std::sync::mpsc::channel();
    stem.sender()
        .send(Message::Request(Request {
            id,
            method: "GET".into(),
            url: format!("http://app.localhost{path}"),
            headers: Vec::new(),
            body: None,
            reply,
        }))
        .unwrap();
    let wait = Duration::from_secs(10);
    let Reply::Head { status, .. } = replies.recv_timeout(wait).unwrap() else {
        panic!("no head");
    };
    let mut body = Vec::new();
    loop {
        match replies.recv_timeout(wait).unwrap() {
            Reply::Data(chunk) => body.extend(chunk),
            Reply::End => break,
            Reply::Fail(message) => panic!("{message}"),
            Reply::Head { .. } => panic!("a second head"),
        }
    }
    (status, String::from_utf8(body).unwrap())
}

#[test]
fn in_the_background_the_stem_outlives_the_window_until_the_app_quits() {
    let app = fixture("background", |manifest| {
        manifest["background"] = json!(true)
    });
    assert!(app.manifest.background);
    let mut doc = open(&app);
    let quit = Arc::new(AtomicBool::new(false));
    let quitting = quit.clone();
    doc.on_quit(move || quitting.store(true, Ordering::SeqCst));
    run(&mut doc, "await fetch('/api/hello');");

    // What the window does when the last window closes: it keeps the stem.
    let stem = doc.stem().unwrap();
    drop(doc);
    assert!(stem.status().running());
    assert_eq!(
        ask(&stem, 1_000_001, "/api/hello"),
        (200, "hello from the stem".into())
    );
    // Without a window, a window call is refused, not lost.
    let (_, refused) = ask(&stem, 1_000_002, "/api/refusals");
    let refused: Value = serde_json::from_str(&refused).unwrap();
    assert_eq!(
        refused["window"],
        "the app has no window open: its last window was closed"
    );

    // `app.quit()` from the stem, on a timer, with no window: the event
    // loop is told (here, the flag), and stopping the stem is its part.
    ask(&stem, 1_000_003, "/api/quit?ms=50");
    let started = Instant::now();
    while !quit.load(Ordering::SeqCst) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "app.quit() never arrived"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let status = stem.status();
    drop(stem);
    assert!(!status.running());
}

#[test]
fn the_page_can_quit_the_app_too() {
    let app = fixture("quit", |manifest| manifest["server"] = json!(false));
    let mut doc = open(&app);
    // Headless, nothing can quit: the call says so.
    let seen = run(
        &mut doc,
        "const { promise, resolve } = Promise.withResolvers();
         globalThis.__sb.resolve = ((resolve_call) => (id, ok, payload) => {
             if (id === 900100) resolve([ok, payload]);
             else resolve_call(id, ok, payload);
         })(globalThis.__sb.resolve);
         __sb_host.call(900100, 'app.quit', 'null');
         seen.answer = await promise;",
    );
    assert_eq!(
        seen["answer"],
        json!([false, "this host has no event loop to quit"])
    );

    let quit = Arc::new(AtomicBool::new(false));
    let quitting = quit.clone();
    doc.on_quit(move || quitting.store(true, Ordering::SeqCst));
    doc.js()
        .eval("__sb_host.call(900101, 'app.quit', 'null')")
        .unwrap();
    let started = Instant::now();
    while !quit.load(Ordering::SeqCst) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "app.quit() never arrived"
        );
        doc.wait(0.02);
    }
}

/// The stem runs programs as the page does, and they are its own: a
/// child it left running ends with it.
#[cfg(unix)]
#[test]
fn the_stems_programs_end_with_it() {
    let app = fixture("process", |manifest| {
        manifest["permissions"]["process"] = serde_json::json!(["/bin/echo", "sh"]);
    });
    let mut doc = open(&app);
    let seen = run(
        &mut doc,
        "const ask = async (body) => (await fetch('/api/process', { method: 'POST', body: JSON.stringify(body) })).json();
         seen.echo = await ask({ program: '/bin/echo', args: ['from the stem'] });
         seen.kept = await ask({ program: 'sh', args: ['-c', 'sleep 300'], keep: true });",
    );
    assert_eq!(seen["echo"]["stdout"], "from the stem\n", "{seen}");
    assert_eq!(seen["echo"]["code"], 0, "{seen}");
    let pid = seen["kept"]["pid"].as_u64().unwrap().to_string();
    let alive = || {
        std::process::Command::new("kill")
            .args(["-0", &pid])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    assert!(alive());
    drop(doc);
    let started = Instant::now();
    while alive() {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the stem's child outlived it"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The page's programs are the page's, not the app's: in an app that
/// stays in the background, the window closing ends them while the stem,
/// and what the stem runs, go on. One of them writes without end, and so
/// waits on a full buffer once nobody takes its output.
#[cfg(unix)]
#[test]
fn a_pages_programs_end_with_the_page_while_the_stem_stays() {
    let app = fixture("page-process", |manifest| {
        manifest["background"] = json!(true);
        manifest["permissions"]["process"] = json!(["sh", "yes"]);
    });
    let mut doc = open(&app);
    let seen = run(
        &mut doc,
        "const child = await programs.spawn('sh', ['-c', 'sleep 300 & echo $!; wait'], {
             onOutput: (output) => (seen.grandchild = Number(output.stdout))
         });
         seen.child = child.pid;
         seen.endless = (await programs.spawn('yes')).pid;
         const kept = await fetch('/api/process', { method: 'POST', body: JSON.stringify({ program: 'sh', args: ['-c', 'sleep 300'], keep: true }) });
         seen.stems = (await kept.json()).pid;
         while (!seen.grandchild) await new Promise((later) => setTimeout(later, 5));",
    );
    let alive = |pid: &Value| {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    let gone = |pid: &Value| {
        let started = Instant::now();
        while alive(pid) {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "the process {pid} is still running"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    for pid in ["child", "grandchild", "endless", "stems"] {
        assert!(alive(&seen[pid]), "{pid}: {seen}");
    }

    let stem = doc.stem().unwrap();
    drop(doc);
    gone(&seen["child"]);
    gone(&seen["grandchild"]);
    gone(&seen["endless"]);
    assert!(stem.status().running());
    assert!(alive(&seen["stems"]), "the stem's own program goes on");
    drop(stem);
    gone(&seen["stems"]);
}
