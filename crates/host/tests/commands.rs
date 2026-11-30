//! Commands written in Rust (`sepal::App`, `src/command.rs`): an app's own
//! and its plugins', called with `invoke()` from `sepal/native` in the page
//! and in the stem; their permission keys; and what `run()` does with
//! plugins around the app.
//!
//! The app is examples/stem, whose page puts `invoke` on `globalThis` and
//! whose server code calls it for `POST /api/invoke`. A copy per test, so a
//! test can change the manifest.
//!
//! Build the app first: `pnpm run build` in the repository root.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

use blitz_dom::Document;
use serde_json::{Value, json};

use sepal::app::AppDir;
use sepal::{App, Call, Plugin, SvelteDocument};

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
fn fixture(name: &str, edit: impl FnOnce(&mut Value)) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("sepal-commands-{}-{name}", std::process::id()));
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
    dir
}

fn thread_name() -> String {
    std::thread::current().name().unwrap_or("").to_owned()
}

/// An app with a command of each kind, and the plugin `probe`, whose
/// command answers with the value the app granted it.
fn app() -> App {
    App::new()
        .command("echo.who", |call: &Call, args: Value| {
            Ok(json!({
                "from_stem": call.from_stem(),
                "args": args,
                "permission": call.permission(),
                "thread": thread_name(),
            }))
        })
        .main_thread_command("echo.main", |call: &Call, (): ()| {
            Ok(json!({ "from_stem": call.from_stem(), "thread": thread_name() }))
        })
        .command("typed.add", |_: &Call, (a, b): (u32, u32)| Ok(a + b))
        .command("boom.worker", |_: &Call, (): ()| -> Result<(), String> {
            panic!("a command that panics")
        })
        .main_thread_command("boom.main", |_: &Call, (): ()| -> Result<(), String> {
            panic!("a main-thread command that panics")
        })
        .plugin(
            Plugin::new("probe").command("value", |call: &Call, (): ()| {
                Ok(json!({ "permission": call.permission(), "from_stem": call.from_stem() }))
            }),
        )
}

fn open(app: &App, dir: &Path) -> SvelteDocument {
    let mut doc = SvelteDocument::for_app(&app.load(dir).unwrap()).unwrap();
    doc.layout(480, 320);
    doc
}

/// Start `expression` in the page. Its outcome, once there: `{ value }` or
/// `{ error }`.
fn start(doc: &SvelteDocument, expression: &str) {
    let script = format!(
        "globalThis.__result = undefined;
         (async () => {{
             try {{ globalThis.__result = JSON.stringify({{ value: await ({expression}) }}); }}
             catch (error) {{ globalThis.__result = JSON.stringify({{ error: String(error.message ?? error) }}); }}
         }})();
         'started'"
    );
    doc.js().eval_string(&script).unwrap();
}

fn outcome(doc: &SvelteDocument) -> Option<Value> {
    let result = doc
        .js()
        .eval_string("String(globalThis.__result ?? '<pending>')")
        .unwrap();
    (result != "<pending>").then(|| serde_json::from_str(&result).unwrap())
}

/// Run `expression` in the page and wait for it, in real time: commands
/// answer from threads.
fn page(doc: &mut SvelteDocument, expression: &str) -> Value {
    start(doc, expression);
    let started = Instant::now();
    loop {
        doc.wait(0.02);
        if let Some(outcome) = outcome(doc) {
            return outcome;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{expression} never finished"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// `invoke(name, args)` from the page: the answer, or `{ error }`.
fn from_page(doc: &mut SvelteDocument, name: &str, args: Value) -> Value {
    let outcome = page(doc, &format!("invoke({name:?}, {args})"));
    match outcome.get("error") {
        Some(error) => json!({ "error": error }),
        None => outcome["value"].clone(),
    }
}

/// `invoke(name, args)` from the stem: the answer, or `{ error }`.
fn from_stem(doc: &mut SvelteDocument, name: &str, args: Value) -> Value {
    let body = json!({ "name": name, "args": args }).to_string();
    let outcome = page(
        doc,
        &format!(
            "fetch('/api/invoke', {{ method: 'POST', body: {body:?} }}).then((r) => r.json())"
        ),
    );
    assert!(outcome["error"].is_null(), "{outcome}");
    match outcome["value"].get("error") {
        Some(error) => json!({ "error": error }),
        None => outcome["value"]["value"].clone(),
    }
}

fn error(answer: &Value) -> &str {
    answer["error"]
        .as_str()
        .unwrap_or_else(|| panic!("expected an error: {answer}"))
}

#[test]
fn an_app_command_answers_the_page_and_the_stem() {
    let app = app();
    let mut doc = open(&app, &fixture("both", |_| {}));

    let answer = from_page(&mut doc, "echo.who", json!({ "a": 1 }));
    assert_eq!(answer["from_stem"], false);
    assert_eq!(answer["args"], json!({ "a": 1 }));
    // An app's own command needs no permission, and is given none.
    assert_eq!(answer["permission"], Value::Null);
    assert!(
        answer["thread"].as_str().unwrap().starts_with("sepal-"),
        "a worker thread: {answer}"
    );

    let answer = from_stem(&mut doc, "echo.who", json!([1, 2]));
    assert_eq!(answer["from_stem"], true);
    assert_eq!(answer["args"], json!([1, 2]));
}

#[test]
fn a_main_thread_command_runs_in_the_turn_and_waits_for_the_window() {
    let app = app();
    let dir = fixture("main", |_| {});
    let mut doc = open(&app, &dir);
    let answer = from_page(&mut doc, "echo.main", Value::Null);
    assert_eq!(answer["from_stem"], false);
    assert_eq!(answer["thread"], thread_name(), "the document's thread");
    let answer = from_stem(&mut doc, "echo.main", Value::Null);
    assert_eq!(answer["from_stem"], true);
    assert_eq!(
        answer["thread"],
        thread_name(),
        "sent to the document's turn"
    );

    // Going into a window that does not exist yet: the command waits for
    // the window's first poll, as the window's own calls do.
    let mut doc = SvelteDocument::for_window(&app.load(&dir).unwrap()).unwrap();
    doc.layout(480, 320);
    start(&doc, "invoke('echo.main')");
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(300) {
        doc.settle();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(outcome(&doc), None, "held until there is a window");
    doc.poll(Some(Context::from_waker(Waker::noop())));
    let started = Instant::now();
    let answer = loop {
        doc.settle();
        if let Some(outcome) = outcome(&doc) {
            break outcome;
        }
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(answer["value"]["from_stem"], false, "{answer}");
}

#[test]
fn a_plugins_command_needs_its_key() {
    let app = app();

    let mut doc = open(&app, &fixture("no-key", |_| {}));
    let refused = from_page(&mut doc, "probe.value", Value::Null);
    assert_eq!(
        error(&refused),
        "the command probe.value is not allowed: add it to `permissions.probe` in sepal.config"
    );
    assert_eq!(from_stem(&mut doc, "probe.value", Value::Null), refused);

    let mut doc = open(
        &app,
        &fixture("key-false", |m| {
            m["permissions"] = json!({ "probe": false })
        }),
    );
    assert_eq!(from_page(&mut doc, "probe.value", Value::Null), refused);
    assert_eq!(from_stem(&mut doc, "probe.value", Value::Null), refused);

    let granted = json!({ "probe": ["notes", { "deep": true }] });
    let mut doc = open(
        &app,
        &fixture("key", |m| m["permissions"] = granted.clone()),
    );
    let answer = from_page(&mut doc, "probe.value", Value::Null);
    assert_eq!(
        answer["permission"], granted["probe"],
        "the value, as written"
    );
    let answer = from_stem(&mut doc, "probe.value", Value::Null);
    assert_eq!(answer["permission"], granted["probe"]);
    assert_eq!(answer["from_stem"], true);
}

#[test]
fn an_unknown_permission_key_stops_the_load() {
    let dir = fixture("unknown", |m| m["permissions"] = json!({ "probe": true }));
    // No plugin claims it.
    let error = AppDir::from_dir(&dir).err().unwrap();
    assert!(
        error.contains("`permissions.probe` is not a permission this host knows")
            && error.contains("from plugins: none")
            && error.contains("the app needs a `native/` build that adds the plugin"),
        "{error}"
    );
    // The plugin claims it.
    let loaded = app().load(&dir).unwrap();
    assert_eq!(
        loaded.manifest.permissions.plugin("probe"),
        Some(&json!(true))
    );

    // A typo is one too, plugins or not.
    let dir = fixture("typo", |m| m["permissions"] = json!({ "clipbaord": true }));
    let error = app().load(&dir).err().unwrap();
    assert!(
        error.contains("`permissions.clipbaord`") && error.contains("from plugins: probe"),
        "{error}"
    );
}

#[test]
fn mistakes_in_what_is_registered_stop_run() {
    let version = ["--version".to_owned()];
    let ok = |_: &Call, (): ()| Ok(());
    assert_eq!(app().run_args(&version), Ok(()));

    let cases: Vec<(App, &str)> = vec![
        (
            App::new().command("a.b", ok).command("a.b", ok),
            "two commands are named a.b",
        ),
        (
            App::new()
                .command("probe.mine", ok)
                .plugin(Plugin::new("probe")),
            "the app's command probe.mine is in the plugin probe's namespace",
        ),
        (
            App::new()
                .plugin(Plugin::new("probe").command("x", ok))
                .plugin(Plugin::new("probe").command("y", ok)),
            "two plugins are named probe",
        ),
        (
            App::new().plugin(Plugin::new("fs")),
            "the plugin fs: `permissions.fs` is the host's own key",
        ),
        (
            App::new().plugin(Plugin::new("secrets")),
            "the plugin secrets: `permissions.secrets` is the host's own key",
        ),
        (
            App::new().plugin(Plugin::new("Probe")),
            "a plugin's name may only have lowercase letters, digits and '-'",
        ),
        (
            App::new().command("a..b", ok),
            "\"a..b\" is not a command name",
        ),
    ];
    for (app, expected) in cases {
        let error = app.run_args(&version).err().unwrap();
        assert!(error.contains(expected), "{expected}: {error}");
    }
}

#[test]
fn bad_arguments_and_panics_are_answers() {
    let app = app();
    let mut doc = open(&app, &fixture("bad", |_| {}));
    assert_eq!(from_page(&mut doc, "typed.add", json!([2, 3])), json!(5));
    let bad = from_page(&mut doc, "typed.add", json!({ "a": 1 }));
    assert!(
        error(&bad).starts_with("typed.add: bad arguments: "),
        "{bad}"
    );
    let missing = from_page(&mut doc, "nope.x", Value::Null);
    assert_eq!(error(&missing), "this host has no command named nope.x");

    let failed = "the host failed while handling this call";
    assert_eq!(
        error(&from_page(&mut doc, "boom.worker", Value::Null)),
        failed
    );
    assert_eq!(
        error(&from_page(&mut doc, "boom.main", Value::Null)),
        failed
    );
    assert_eq!(
        error(&from_stem(&mut doc, "boom.main", Value::Null)),
        failed
    );
    // The page and the stem carry on.
    assert_eq!(from_page(&mut doc, "typed.add", json!([1, 1])), json!(2));
    assert_eq!(from_stem(&mut doc, "typed.add", json!([1, 2])), json!(3));
}

#[test]
fn a_host_without_commands_says_so() {
    // The prebuilt calyx.
    let mut doc = open(&App::new(), &fixture("none", |_| {}));
    let missing = from_page(&mut doc, "echo.who", Value::Null);
    assert_eq!(
        error(&missing),
        "this host has no command named echo.who: it has none (an app's own commands need a `native/` build)"
    );
    assert_eq!(from_stem(&mut doc, "echo.who", Value::Null), missing);
}

#[test]
fn idle_turns_do_no_work_with_a_plugin() {
    let app = app();
    let mut doc = open(
        &app,
        &fixture("idle", |m| m["permissions"] = json!({ "probe": true })),
    );
    assert!(from_page(&mut doc, "probe.value", Value::Null)["permission"] == true);
    assert!(from_stem(&mut doc, "probe.value", Value::Null)["permission"] == true);
    doc.wait(1.0);
    for _ in 0..3 {
        assert!(!doc.poll(None), "poll reports no change while idle");
        assert_eq!(doc.last_turn().ops, 0);
        assert!(!doc.last_turn().frame, "and asks for no frame");
    }
    assert!(!doc.base().has_changes());
}

#[test]
fn an_app_granting_a_plugins_key_bundles_and_launches() {
    let dir = fixture("bundle", |m| {
        m["name"] = json!("Probed");
        m["id"] = json!("app.sepal.test.probed");
        m["permissions"] = json!({ "probe": ["notes"] });
    });
    let out = dir.with_file_name(format!("{}-out", dir.file_name().unwrap().display()));
    let _ = fs::remove_dir_all(&out);
    let bundle = |app: App| {
        app.run_args(&[
            "--bundle".to_owned(),
            dir.display().to_string(),
            out.display().to_string(),
        ])
    };

    // Without the plugin, the key is unknown, and bundling stops.
    let error = bundle(App::new()).err().unwrap();
    assert!(
        error.contains("`permissions.probe` is not a permission"),
        "{error}"
    );

    bundle(app()).unwrap();
    // As the bundled binary loads it at launch, from Finder.
    let resources = out.join("Probed.app/Contents/Resources");
    let loaded = app().load(&resources).unwrap();
    assert_eq!(
        loaded.manifest.permissions.plugin("probe"),
        Some(&json!(["notes"]))
    );
    assert!(
        AppDir::from_dir(&resources).is_err(),
        "and only with the plugin"
    );
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn setups_run_before_the_app_and_teardowns_after() {
    let dir = fixture("hooks", |m| {
        m["permissions"] = json!({ "first": { "x": 1 } })
    });
    let shot = dir.join("shot.png");
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let plugin = |name: &'static str, fails: bool| {
        let (set_up, torn_down) = (log.clone(), log.clone());
        Plugin::new(name)
            .setup(move |setup| {
                set_up.lock().unwrap().push(format!(
                    "setup {name} {}",
                    setup.permission().cloned().unwrap_or_default()
                ));
                if fails { Err("no".into()) } else { Ok(()) }
            })
            .teardown(move || torn_down.lock().unwrap().push(format!("teardown {name}")))
    };
    let args = [
        "--screenshot".to_owned(),
        shot.display().to_string(),
        dir.display().to_string(),
    ];

    let app = App::new()
        .plugin(plugin("first", false))
        .plugin(plugin("second", false))
        // A setup has the app's settings, the store the page reads.
        .plugin(Plugin::new("third").setup(|setup| setup.settings().set("set up", &true)));
    let settings = dir.join("data/settings.json");
    app.keep_settings_in(settings.clone());
    app.run_args(&args).unwrap();
    assert!(shot.is_file(), "the app ran between them");
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        "{\n  \"set up\": true\n}"
    );
    assert_eq!(
        *log.lock().unwrap(),
        [
            r#"setup first {"x":1}"#,
            "setup second null",
            "teardown second",
            "teardown first"
        ]
    );

    // A setup that fails stops the app; those set up before it are torn down.
    fs::remove_file(&shot).unwrap();
    log.lock().unwrap().clear();
    let error = App::new()
        .plugin(plugin("first", false))
        .plugin(plugin("second", true))
        .run_args(&args)
        .err()
        .unwrap();
    assert_eq!(error, "the plugin second did not start: no");
    assert!(!shot.exists(), "the app did not run");
    assert_eq!(
        *log.lock().unwrap(),
        [
            r#"setup first {"x":1}"#,
            "setup second null",
            "teardown first"
        ]
    );
}
