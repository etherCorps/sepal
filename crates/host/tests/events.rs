//! Events from Rust to JavaScript (`src/events.rs`): `emit` on the handle a
//! command or a plugin's setup gets, `on(name, fn)` from `sepal/native` in
//! the page and in the stem.
//!
//! The app is examples/stem, whose page puts `on` and `invoke` on
//! `globalThis` and whose server code listens with `POST /api/on` and says
//! what it heard at `/api/heard`. A copy per test, so a test can change the
//! manifest.
//!
//! Build the app first: `pnpm run build` in the repository root.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::task::{Context, Wake, Waker};
use std::time::{Duration, Instant};

use blitz_dom::Document;
use serde_json::{Value, json};

use sepal::{App, Call, Emitted, Events, Plugin, SvelteDocument};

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

/// A copy of the built fixture, with `permissions` as its manifest's.
fn fixture(name: &str, permissions: Value) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("sepal-events-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let built = root.join("../../examples/stem/dist");
    assert!(
        built.join("_server/index.js").is_file(),
        "run `pnpm run build` in the repository root first"
    );
    copy_dir(&built, &dir);
    let path = dir.join("app.json");
    let mut manifest: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    manifest["permissions"] = permissions;
    fs::write(&path, manifest.to_string()).unwrap();
    dir
}

/// The handles the commands got, by the tag each call passed.
type Handles = Arc<Mutex<Vec<(String, Events)>>>;

/// The plugin `probe`, whose `probe.watch` keeps the handle its call got,
/// and an app command, `mine.watch`, that does the same.
fn app(handles: &Handles) -> App {
    let keep = |handles: &Handles| {
        let handles = handles.clone();
        move |call: &Call, tag: String| -> Result<(), String> {
            handles.lock().unwrap().push((tag, call.events()));
            Ok(())
        }
    };
    App::new()
        .command("mine.watch", keep(handles))
        .plugin(Plugin::new("probe").command("watch", keep(handles)))
}

fn handle(handles: &Handles, tag: &str) -> Events {
    let handles = handles.lock().unwrap();
    let (_, events) = handles.iter().find(|(t, _)| t == tag).expect(tag);
    events.clone()
}

fn open(app: &App, dir: &Path) -> SvelteDocument {
    let mut doc = SvelteDocument::for_app(&app.load(dir).unwrap()).unwrap();
    doc.layout(480, 320);
    doc
}

/// Run `expression` in the page and wait for it, in real time.
fn page(doc: &mut SvelteDocument, expression: &str) -> Value {
    let script = format!(
        "globalThis.__result = undefined;
         (async () => {{
             try {{ globalThis.__result = JSON.stringify({{ value: await ({expression}) }}); }}
             catch (error) {{ globalThis.__result = JSON.stringify({{ error: String(error.message ?? error) }}); }}
         }})();
         'started'"
    );
    doc.js().eval_string(&script).unwrap();
    let started = Instant::now();
    loop {
        doc.wait(0.02);
        let result = doc
            .js()
            .eval_string("String(globalThis.__result ?? '<pending>')")
            .unwrap();
        if result != "<pending>" {
            let outcome: Value = serde_json::from_str(&result).unwrap();
            assert!(outcome["error"].is_null(), "{expression}: {outcome}");
            return outcome["value"].clone();
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{expression} never finished"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A request to the stem, answered as JSON.
fn stem(doc: &mut SvelteDocument, path: &str, body: Value) -> Value {
    page(
        doc,
        &format!(
            "fetch({path:?}, {{ method: 'POST', body: {:?} }}).then((r) => r.json())",
            body.to_string()
        ),
    )
}

/// The page listens for `name`, logging what it hears in `heard[name]`.
fn page_listens(doc: &mut SvelteDocument, name: &str) {
    doc.js()
        .eval(&format!(
            "globalThis.heard ??= {{}}; globalThis.offs ??= {{}};
             heard[{name:?}] = [];
             offs[{name:?}] = on({name:?}, (value, cut) => heard[{name:?}].push(cut ? {{ dropped: cut.dropped }} : value));"
        ))
        .unwrap();
    // `events.listen` goes at the end of the turn.
    doc.wait(0.02);
}

fn page_heard(doc: &SvelteDocument, name: &str) -> Vec<Value> {
    let json = doc
        .js()
        .eval_string(&format!("JSON.stringify(heard[{name:?}])"))
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

fn stem_heard(doc: &mut SvelteDocument) -> Vec<Value> {
    serde_json::from_value(stem(doc, "/api/heard", Value::Null)).unwrap()
}

/// Emit from a thread of its own, as a watcher would.
fn emit_from_thread(events: &Events, name: &'static str, value: Value) -> Emitted {
    let events = events.clone();
    std::thread::spawn(move || events.emit(name, &value))
        .join()
        .unwrap()
}

struct Count(mpsc::Sender<()>);
impl Wake for Count {
    fn wake(self: Arc<Self>) {
        let _ = self.0.send(());
    }
}

#[test]
fn an_event_from_another_thread_reaches_the_page_with_one_wake_up() {
    let handles = Handles::default();
    let app = app(&handles);
    let mut doc = open(&app, &fixture("page-wake", json!({ "probe": true })));
    page_listens(&mut doc, "probe.tick");
    page(&mut doc, "invoke('probe.watch', 'page')");
    let events = handle(&handles, "page");

    // As in a window: the loop's waker, counting.
    let (sender, woken) = mpsc::channel();
    let waker = Waker::from(Arc::new(Count(sender)));
    doc.poll(Some(Context::from_waker(&waker)));
    // The page's own `fetch('/api/hello')` at mount may still be answered
    // (late, under load): let it, until nothing wakes the page.
    let quiet = Instant::now();
    while woken.recv_timeout(Duration::from_millis(300)).is_ok() {
        assert!(
            quiet.elapsed() < Duration::from_secs(5),
            "the page never went quiet"
        );
        doc.poll(Some(Context::from_waker(&waker)));
    }

    assert_eq!(
        emit_from_thread(&events, "tick", json!({ "n": 1 })),
        Emitted::Sent
    );
    woken
        .recv_timeout(Duration::from_secs(2))
        .expect("woken for the event");
    assert!(
        woken.recv_timeout(Duration::from_millis(300)).is_err(),
        "woken once"
    );
    assert!(
        page_heard(&doc, "probe.tick").is_empty(),
        "not before the turn"
    );
    doc.poll(Some(Context::from_waker(&waker)));
    assert_eq!(page_heard(&doc, "probe.tick"), [json!({ "n": 1 })]);
    assert!(
        woken.recv_timeout(Duration::from_millis(300)).is_err(),
        "and nothing after it"
    );
}

#[test]
fn an_event_from_another_thread_reaches_the_stem_with_one_wake_up() {
    let handles = Handles::default();
    let app = app(&handles);
    let mut doc = open(&app, &fixture("stem-wake", json!({ "probe": true })));
    stem(&mut doc, "/api/on", json!({ "name": "probe.tick" }));
    stem(
        &mut doc,
        "/api/invoke",
        json!({ "name": "probe.watch", "args": "stem" }),
    );
    let events = handle(&handles, "stem");
    let status = doc.stem().unwrap().status();

    std::thread::sleep(Duration::from_millis(100));
    let before = status.wakes();
    assert_eq!(
        emit_from_thread(&events, "tick", json!({ "n": 1 })),
        Emitted::Sent
    );
    let sent = Instant::now();
    while status.wakes() == before {
        assert!(
            sent.elapsed() < Duration::from_secs(2),
            "the stem was never woken"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(status.wakes(), before + 1, "woken once");
    assert_eq!(
        stem_heard(&mut doc),
        [json!({ "name": "probe.tick", "value": { "n": 1 } })]
    );
}

#[test]
fn a_call_reaches_its_caller_and_a_setup_every_listener() {
    let handles = Handles::default();
    let app = app(&handles);
    let mut doc = open(&app, &fixture("aimed", json!({ "probe": true })));
    page_listens(&mut doc, "probe.tick");
    stem(&mut doc, "/api/on", json!({ "name": "probe.tick" }));
    page(&mut doc, "invoke('probe.watch', 'page')");
    stem(
        &mut doc,
        "/api/invoke",
        json!({ "name": "probe.watch", "args": "stem" }),
    );

    let from_stem = handle(&handles, "stem");
    assert_eq!(from_stem.emit("tick", &"to the stem"), Emitted::Sent);
    let from_page = handle(&handles, "page");
    assert_eq!(from_page.emit("tick", &"to the page"), Emitted::Sent);
    // What a plugin's setup gets.
    let everyone = app.plugin_events("probe");
    assert_eq!(everyone.emit("tick", &"to both"), Emitted::Sent);

    doc.wait(0.02);
    assert_eq!(
        page_heard(&doc, "probe.tick"),
        [json!("to the page"), json!("to both")]
    );
    let started = Instant::now();
    let heard = loop {
        let heard = stem_heard(&mut doc);
        if heard.len() >= 2 || started.elapsed() > Duration::from_secs(5) {
            break heard;
        }
    };
    let values: Vec<&Value> = heard.iter().map(|event| &event["value"]).collect();
    assert_eq!(values, [&json!("to the stem"), &json!("to both")]);
}

#[test]
fn only_what_a_runtime_listens_for_is_sent() {
    let handles = Handles::default();
    let app = app(&handles);
    let mut doc = open(&app, &fixture("listening", json!({ "probe": true })));
    page(&mut doc, "invoke('probe.watch', 'page')");
    let events = handle(&handles, "page");

    assert_eq!(events.emit("tick", &1), Emitted::Unheard, "before `on`");
    page_listens(&mut doc, "probe.tick");
    assert_eq!(events.emit("tick", &2), Emitted::Sent);
    assert_eq!(events.emit("other", &3), Emitted::Unheard, "another name");
    doc.wait(0.02);
    doc.js().eval("offs['probe.tick']()").unwrap();
    doc.wait(0.02);
    assert_eq!(events.emit("tick", &4), Emitted::Unheard, "after `off()`");
    doc.wait(0.02);
    assert_eq!(page_heard(&doc, "probe.tick"), [json!(2)]);
}

#[test]
fn a_burst_is_bounded_per_name_cut_in_order_and_spread_over_turns() {
    let handles = Handles::default();
    let app = app(&handles);
    let mut doc = open(&app, &fixture("burst", json!({ "probe": true })));
    page_listens(&mut doc, "probe.tick");
    page_listens(&mut doc, "probe.click");
    page(&mut doc, "invoke('probe.watch', 'page')");
    let events = handle(&handles, "page");

    // 10 KB events, until the name's share is full, and five more.
    let padding = "x".repeat(10_000);
    let mut sent = 0;
    let mut full = 0;
    while full < 6 {
        match events.emit("tick", &json!({ "n": sent, "padding": padding })) {
            Emitted::Sent => sent += 1,
            Emitted::Full => full += 1,
            other => panic!("{other:?}"),
        }
    }
    assert!((100..=110).contains(&sent), "about 1 MB of them: {sent}");
    assert_eq!(
        events.emit("click", &"click"),
        Emitted::Sent,
        "another name has room"
    );

    // One turn takes at most 64; the rest come in the turns after.
    doc.poll(None);
    let first = page_heard(&doc, "probe.tick").len();
    assert_eq!(first, 64);
    // Room again: this one gets in, after the cut.
    assert_eq!(events.emit("tick", &json!({ "n": "late" })), Emitted::Sent);
    for _ in 0..10 {
        doc.poll(None);
    }

    let ticks = page_heard(&doc, "probe.tick");
    let mut expected: Vec<Value> = (0..sent).map(|n| json!(n)).collect();
    expected.push(json!({ "dropped": full }));
    expected.push(json!("late"));
    let got: Vec<Value> = ticks
        .iter()
        .map(|tick| match tick.get("dropped") {
            Some(_) => tick.clone(),
            None => tick["n"].clone(),
        })
        .collect();
    assert_eq!(got, expected);
    assert_eq!(page_heard(&doc, "probe.click"), [json!("click")]);
}

#[test]
fn listening_for_a_plugins_events_needs_its_key() {
    let handles = Handles::default();
    let app = app(&handles);
    let mut doc = open(&app, &fixture("refused", json!({})));
    doc.js()
        .eval("globalThis.errors = []; console.error = (...parts) => errors.push(parts.join(' '))")
        .unwrap();
    page_listens(&mut doc, "probe.tick");
    page_listens(&mut doc, "mine.tick");
    page_listens(&mut doc, "settings.change");
    page_listens(&mut doc, "process.output");
    page_listens(&mut doc, "notifications.click");
    doc.wait(0.02);
    let errors = doc.js().eval_string("JSON.stringify(errors)").unwrap();
    let errors: Vec<String> = serde_json::from_str(&errors).unwrap();
    assert_eq!(
        errors,
        [
            "the event probe.tick is not allowed: add it to `permissions.probe` in sepal.config",
            "the event settings.change is not allowed: add it to `permissions.settings` in sepal.config",
            "the event process.output is not allowed: add it to `permissions.process` in sepal.config",
            "the event notifications.click is not allowed: add it to `permissions.notifications` in sepal.config"
        ]
    );

    // An app's own command's handle sends names as given: the plugin's
    // name still needs the key, the app's own needs none.
    page(&mut doc, "invoke('mine.watch', 'mine')");
    let events = handle(&handles, "mine");
    assert_eq!(events.emit("probe.tick", &1), Emitted::Unheard);
    assert_eq!(events.emit("mine.tick", &2), Emitted::Sent);
}

/// The settings are one store: a change from the page is read and heard in
/// the stem, one from the stem in the page, and one from Rust in both. A
/// runtime does not hear its own, as the web's `storage` event.
#[test]
fn settings_changes_reach_the_other_runtimes() {
    let app = App::new().command("put", |call: &Call, (key, value): (String, Value)| {
        call.settings().set(&key, &value)
    });
    let dir = fixture("settings", json!({ "settings": true }));
    let loaded = app.load(&dir).unwrap();
    loaded
        .commands
        .keep_settings_in(dir.join("data/settings.json"));
    let mut doc = SvelteDocument::for_app(&loaded).unwrap();
    doc.layout(480, 320);
    page_listens(&mut doc, "settings.change");
    stem(&mut doc, "/api/on", json!({ "name": "settings.change" }));

    let stem_hears = |doc: &mut SvelteDocument, count: usize| {
        let started = Instant::now();
        loop {
            let heard = stem_heard(doc);
            if heard.len() >= count {
                return heard;
            }
            assert!(started.elapsed() < Duration::from_secs(5), "{heard:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let change = |key: &str, value: Value| json!({ "name": "settings.change", "value": { "key": key, "value": value } });

    page(&mut doc, "settings.set('theme', 'dark')");
    assert_eq!(stem_hears(&mut doc, 1), [change("theme", json!("dark"))]);
    assert_eq!(
        stem(
            &mut doc,
            "/api/settings",
            json!({ "action": "get", "key": "theme" })
        ),
        json!({ "value": "dark" })
    );

    stem(
        &mut doc,
        "/api/settings",
        json!({ "action": "set", "key": "size", "value": 14 }),
    );
    page(&mut doc, "new Promise((done) => setTimeout(done, 50))");
    assert_eq!(
        page_heard(&doc, "settings.change"),
        [json!({ "key": "size", "value": 14 })]
    );
    assert_eq!(page(&mut doc, "settings.get('size')"), json!(14));

    // From Rust: everyone, the runtime whose call it was included.
    page(&mut doc, "invoke('put', ['mode', 'compact'])");
    let heard = stem_hears(&mut doc, 2);
    assert_eq!(heard[1], change("mode", json!("compact")));
    page(&mut doc, "new Promise((done) => setTimeout(done, 50))");
    assert_eq!(
        page_heard(&doc, "settings.change"),
        [
            json!({ "key": "size", "value": 14 }),
            json!({ "key": "mode", "value": "compact" })
        ]
    );

    // A removal: no value.
    page(&mut doc, "settings.remove('theme')");
    assert_eq!(
        stem_hears(&mut doc, 3)[2],
        json!({ "name": "settings.change", "value": { "key": "theme" } })
    );
    assert_eq!(
        stem(&mut doc, "/api/settings", json!({ "action": "all" })),
        json!({ "size": 14, "mode": "compact" })
    );
}

#[test]
fn a_handle_is_gone_once_its_runtime_is() {
    let handles = Handles::default();
    let app = app(&handles);
    let mut doc = open(&app, &fixture("gone", json!({ "probe": true })));
    page(&mut doc, "invoke('probe.watch', 'page')");
    stem(
        &mut doc,
        "/api/invoke",
        json!({ "name": "probe.watch", "args": "stem" }),
    );
    let (page_events, stem_events) = (handle(&handles, "page"), handle(&handles, "stem"));
    assert!(!page_events.is_closed() && !stem_events.is_closed());

    drop(doc);
    assert!(page_events.is_closed() && stem_events.is_closed());
    assert_eq!(page_events.emit("tick", &1), Emitted::Gone);
    assert_eq!(stem_events.emit("tick", &1), Emitted::Gone);
    let everyone = app.plugin_events("probe");
    assert!(
        !everyone.is_closed(),
        "a handle to every runtime is never closed"
    );
    assert_eq!(everyone.emit("tick", &1), Emitted::Unheard);
}

#[test]
fn idle_turns_do_no_work_with_listeners() {
    let handles = Handles::default();
    let app = app(&handles);
    let mut doc = open(&app, &fixture("idle", json!({ "probe": true })));
    page_listens(&mut doc, "probe.tick");
    stem(&mut doc, "/api/on", json!({ "name": "probe.tick" }));
    page(&mut doc, "invoke('probe.watch', 'page')");
    let _held = handle(&handles, "page");
    let status = doc.stem().unwrap().status();

    doc.wait(1.0);
    let wakes = status.wakes();
    for _ in 0..3 {
        assert!(!doc.poll(None), "poll reports no change while idle");
        assert_eq!(doc.last_turn().ops, 0);
        assert!(!doc.last_turn().frame, "and asks for no frame");
    }
    assert!(!doc.base().has_changes());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(status.wakes(), wakes, "the stem sleeps");
}
