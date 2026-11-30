//! The file-watching plugin (`plugins/watch`, `sepal-watch`): its key, its
//! arguments, and changes on disk reaching the page with one wake-up and no
//! polling, merged while the page has not taken them.
//!
//! The app is examples/stem, whose page puts `on` and `invoke` on
//! `globalThis`. Build it first: `pnpm run build` in the repository root.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::task::{Context, Wake, Waker};
use std::time::{Duration, Instant};

use blitz_dom::Document;
use serde_json::{Value, json};

use sepal::{App, SvelteDocument};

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

/// A scratch directory to watch, and a copy of the fixture whose manifest
/// has `permissions` (`DIR` in it is the scratch directory).
fn setup(name: &str, permissions: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("sepal-watch-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let watched = root.join("watched");
    fs::create_dir_all(&watched).unwrap();
    let watched = watched.canonicalize().unwrap();
    let app = root.join("app");
    let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stem/dist");
    assert!(
        built.join("index.html").is_file(),
        "run `pnpm run build` in the repository root first"
    );
    copy_dir(&built, &app);
    let manifest_path = app.join("app.json");
    let mut manifest: Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    manifest["permissions"] =
        serde_json::from_str(&permissions.replace("DIR", &watched.display().to_string())).unwrap();
    fs::write(&manifest_path, manifest.to_string()).unwrap();
    (watched, app)
}

fn open(app: &Path) -> SvelteDocument {
    let loaded = App::new().plugin(sepal_watch::init()).load(app).unwrap();
    let mut doc = SvelteDocument::for_app(&loaded).unwrap();
    doc.layout(480, 320);
    doc
}

/// Run `expression` in the page and wait for it, in real time.
fn page(doc: &mut SvelteDocument, expression: &str) -> Value {
    doc.js()
        .eval_string(&format!(
            "globalThis.__result = undefined;
             (async () => {{
                 try {{ globalThis.__result = JSON.stringify({{ value: await ({expression}) }}); }}
                 catch (error) {{ globalThis.__result = JSON.stringify({{ error: String(error.message ?? error) }}); }}
             }})();
             'started'"
        ))
        .unwrap();
    let started = Instant::now();
    loop {
        doc.wait(0.02);
        let result = doc
            .js()
            .eval_string("String(globalThis.__result ?? '<pending>')")
            .unwrap();
        if result != "<pending>" {
            return serde_json::from_str(&result).unwrap();
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{expression} never finished"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Listen as the package does, and start watching the scratch directory.
/// Each signal is counted; each batch taken is kept in `batches`.
fn start(doc: &mut SvelteDocument, watched: &Path) {
    doc.js()
        .eval(
            "globalThis.signals = 0; globalThis.batches = [];
             on('watch.changed', async ({ id }) => {
                 signals++;
                 batches.push(await invoke('watch.take', { id }));
             });",
        )
        .unwrap();
    let started = page(
        doc,
        &format!(
            "invoke('watch.start', {{ path: {:?}, recursive: true }})",
            watched.display().to_string()
        ),
    );
    assert!(started["error"].is_null(), "{started}");
}

fn read(doc: &SvelteDocument, what: &str) -> Value {
    serde_json::from_str(
        &doc.js()
            .eval_string(&format!("JSON.stringify({what})"))
            .unwrap(),
    )
    .unwrap()
}

/// Every change the page has taken, merged in order, by path (relative to
/// `watched`).
fn taken(doc: &SvelteDocument, watched: &Path) -> Vec<(String, String)> {
    let mut changes = Vec::new();
    for batch in read(doc, "batches").as_array().unwrap() {
        for change in batch["changes"].as_array().unwrap() {
            let path = PathBuf::from(change["path"].as_str().unwrap());
            let path = path
                .strip_prefix(watched)
                .unwrap_or(&path)
                .display()
                .to_string();
            changes.push((path, change["kind"].as_str().unwrap().to_owned()));
        }
    }
    changes
}

/// Let the OS deliver what happened on disk, and the page take it.
fn settle(doc: &mut SvelteDocument) {
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(10));
        doc.wait(0.02);
    }
}

#[test]
fn the_key_is_needed_and_scopes_the_paths() {
    let (watched, app) = setup("key", "{}");
    let mut doc = open(&app);
    let path = format!("{:?}", watched.display().to_string());
    let refused = page(
        &mut doc,
        &format!("invoke('watch.start', {{ path: {path} }})"),
    );
    assert_eq!(
        refused["error"],
        "the command watch.start is not allowed: add it to `permissions.watch` in sepal.config"
    );

    // Granted, but for another folder: refused as `fs` refuses, under `watch`.
    let (watched, app) = setup("scope", r#"{ "watch": ["documents"] }"#);
    let mut doc = open(&app);
    let path = format!("{:?}", watched.display().to_string());
    let outside = page(
        &mut doc,
        &format!("invoke('watch.start', {{ path: {path} }})"),
    );
    assert_eq!(
        outside["error"],
        format!(
            "using {} is not allowed: add it to `permissions.watch` in sepal.config",
            watched.display()
        )
    );
    // `[]`: only what the user picks, and nothing is picked.
    let (watched, app) = setup("picks-only", r#"{ "watch": [] }"#);
    let mut doc = open(&app);
    let path = format!("{:?}", watched.display().to_string());
    let none = page(
        &mut doc,
        &format!("invoke('watch.start', {{ path: {path} }})"),
    );
    assert!(
        none["error"].as_str().unwrap().starts_with("using "),
        "{none}"
    );

    // Arguments: a path is needed; a relative one needs `dir`.
    let (_, app) = setup("arguments", r#"{ "watch": true }"#);
    let mut doc = open(&app);
    let bad = page(&mut doc, "invoke('watch.start', {})");
    assert!(
        bad["error"]
            .as_str()
            .unwrap()
            .starts_with("watch.start: bad arguments: missing field `path`"),
        "{bad}"
    );
    let relative = page(&mut doc, "invoke('watch.start', { path: 'notes' })");
    assert!(
        relative["error"].as_str().unwrap().contains("is relative"),
        "{relative}"
    );
    let missing = page(&mut doc, "invoke('watch.take', { id: 999 })");
    assert_eq!(missing["error"], "there is no watch 999");
}

struct Count(mpsc::Sender<()>);
impl Wake for Count {
    fn wake(self: Arc<Self>) {
        let _ = self.0.send(());
    }
}

#[test]
fn a_change_on_disk_reaches_the_page_with_one_wake_up() {
    let (watched, app) = setup("wake", r#"{ "watch": ["DIR"] }"#);
    let mut doc = open(&app);
    start(&mut doc, &watched);
    let (sender, woken) = mpsc::channel();
    let waker = Waker::from(Arc::new(Count(sender)));
    let poll = |doc: &mut SvelteDocument| doc.poll(Some(Context::from_waker(&waker)));
    poll(&mut doc);
    // The page's own start-up may still be answered: let it go quiet.
    let quiet = Instant::now();
    while woken.recv_timeout(Duration::from_millis(300)).is_ok() {
        assert!(
            quiet.elapsed() < Duration::from_secs(5),
            "the page never went quiet"
        );
        poll(&mut doc);
    }

    fs::write(watched.join("a.txt"), "one").unwrap();
    woken
        .recv_timeout(Duration::from_secs(3))
        .expect("woken for the change");
    // FSEvents and inotify may report one write as several events: they
    // land in the same batch, which was signalled once.
    assert!(
        woken.recv_timeout(Duration::from_millis(300)).is_err(),
        "woken once"
    );
    assert_eq!(read(&doc, "signals"), 0, "not before the turn");
    poll(&mut doc);
    assert_eq!(read(&doc, "signals"), 1);
    settle(&mut doc);
    assert_eq!(
        taken(&doc, &watched),
        [("a.txt".to_owned(), "create".to_owned())]
    );
}

#[test]
fn changes_merge_while_the_page_has_not_taken_them() {
    let (watched, app) = setup("merge", r#"{ "watch": ["DIR"] }"#);
    fs::write(watched.join("saved.txt"), "before").unwrap();
    fs::write(watched.join("busy.txt"), "0").unwrap();
    fs::write(watched.join("gone.txt"), "here").unwrap();
    // FSEvents may still report writes made just before a stream starts:
    // these are the state the page starts from, not changes.
    std::thread::sleep(Duration::from_millis(1000));
    let mut doc = open(&app);
    start(&mut doc, &watched);
    settle(&mut doc);
    doc.js().eval("batches.length = 0; signals = 0").unwrap();

    // While the page is busy (no turns): many writes to one file; a file that
    // comes and goes; a save as editors do it (a temporary file renamed over
    // the original); a removal.
    for n in 0..50 {
        fs::write(watched.join("busy.txt"), n.to_string()).unwrap();
    }
    fs::write(watched.join("brief.txt"), "brief").unwrap();
    fs::remove_file(watched.join("brief.txt")).unwrap();
    fs::write(watched.join(".saved.txt.swp"), "after").unwrap();
    fs::rename(watched.join(".saved.txt.swp"), watched.join("saved.txt")).unwrap();
    fs::remove_file(watched.join("gone.txt")).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    settle(&mut doc);

    assert_eq!(read(&doc, "signals"), 1, "one signal for the whole batch");
    let mut changes = taken(&doc, &watched);
    changes.sort();
    assert_eq!(
        changes,
        [
            ("busy.txt".to_owned(), "modify".to_owned()),
            ("gone.txt".to_owned(), "remove".to_owned()),
            ("saved.txt".to_owned(), "modify".to_owned()),
        ],
        "brief.txt came and went; the save is a modify, not a delete and a new file"
    );
}

#[test]
fn past_the_bound_a_batch_is_a_rescan() {
    let (watched, app) = setup("rescan", r#"{ "watch": ["DIR"] }"#);
    let mut doc = open(&app);
    start(&mut doc, &watched);
    settle(&mut doc);
    doc.js().eval("batches.length = 0").unwrap();
    for n in 0..=sepal_watch::LIMIT {
        fs::write(watched.join(format!("{n}.txt")), "").unwrap();
    }
    std::thread::sleep(Duration::from_millis(1000));
    settle(&mut doc);
    let batches = read(&doc, "batches");
    assert!(
        batches
            .as_array()
            .unwrap()
            .iter()
            .any(|batch| batch["rescan"] == true),
        "{}",
        batches.to_string().chars().take(300).collect::<String>()
    );
}

#[test]
fn idle_turns_do_no_work_with_a_watcher_open() {
    let (watched, app) = setup("idle", r#"{ "watch": ["DIR"] }"#);
    let mut doc = open(&app);
    start(&mut doc, &watched);
    doc.wait(1.0);
    for _ in 0..3 {
        assert!(!doc.poll(None), "poll reports no change while idle");
        assert_eq!(doc.last_turn().ops, 0);
        assert!(!doc.last_turn().frame, "and asks for no frame");
    }
    assert!(!doc.base().has_changes());
    assert_eq!(read(&doc, "signals"), 0);
}

#[test]
fn a_watch_goes_with_its_page() {
    let (watched, app) = setup("gone", r#"{ "watch": ["DIR"] }"#);
    let mut doc = open(&app);
    start(&mut doc, &watched);
    drop(doc);
    // The next change finds the page gone and stops the watch; nothing
    // breaks, and a new page watches afresh.
    fs::write(watched.join("after.txt"), "x").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let mut doc = open(&app);
    start(&mut doc, &watched);
    fs::write(watched.join("again.txt"), "x").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    settle(&mut doc);
    assert!(taken(&doc, &watched).contains(&("again.txt".to_owned(), "create".to_owned())));
    let _ = json!(null);
}

#[test]
fn a_command_runs_without_a_page_for_a_plugins_own_tests() {
    let app = App::new().plugin(sepal_watch::init());
    let refused = app
        .invoke("watch.take", json!({ "id": 1 }), json!({}))
        .unwrap_err();
    assert_eq!(
        refused,
        "the command watch.take is not allowed: add it to `permissions.watch` in sepal.config"
    );
    let missing = app
        .invoke("watch.take", json!({ "id": 1 }), json!({ "watch": true }))
        .unwrap_err();
    assert_eq!(missing, "there is no watch 1");
    let unknown = app
        .invoke("watch.take", json!({}), json!({ "tray": true }))
        .unwrap_err();
    assert!(
        unknown.contains("`permissions.tray` is not a permission"),
        "{unknown}"
    );
}

/// Writes `between.txt` into a watched folder whose path ends in
/// `between/watched`, between the OS's watch starting and the listing.
fn write_between(path: &Path) {
    if path.to_string_lossy().contains("-between/watched") {
        fs::write(path.join("between.txt"), "made in between").unwrap();
    }
}

#[test]
fn a_change_between_watching_and_listing_is_not_lost() {
    let (watched, app) = setup("between", r#"{ "watch": ["DIR"] }"#);
    let mut doc = open(&app);
    *sepal_watch::BETWEEN_WATCH_AND_LIST.lock().unwrap() = Some(write_between);
    start(&mut doc, &watched);
    *sepal_watch::BETWEEN_WATCH_AND_LIST.lock().unwrap() = None;
    std::thread::sleep(Duration::from_millis(300));
    settle(&mut doc);
    // The OS saw it, and the listing has it: at worst a new file as `modify`.
    let changes = taken(&doc, &watched);
    assert!(
        changes.iter().any(|(path, _)| path == "between.txt"),
        "{changes:?}"
    );
}

#[test]
fn ignored_names_are_neither_listed_nor_reported() {
    let (watched, app) = setup("ignore", r#"{ "watch": ["DIR"] }"#);
    fs::create_dir_all(watched.join("node_modules/pkg")).unwrap();
    fs::write(watched.join("node_modules/pkg/old.js"), "old").unwrap();
    std::thread::sleep(Duration::from_millis(1000));
    let mut doc = open(&app);
    doc.js()
        .eval(
            "globalThis.signals = 0; globalThis.batches = [];
             on('watch.changed', async ({ id }) => { signals++; batches.push(await invoke('watch.take', { id })); });",
        )
        .unwrap();
    let started = page(
        &mut doc,
        &format!(
            "invoke('watch.start', {{ path: {:?}, recursive: true, ignore: ['node_modules'] }})",
            watched.display().to_string()
        ),
    );
    assert!(started["error"].is_null(), "{started}");
    settle(&mut doc);
    doc.js().eval("batches.length = 0").unwrap();

    fs::write(watched.join("node_modules/pkg/new.js"), "new").unwrap();
    fs::remove_file(watched.join("node_modules/pkg/old.js")).unwrap();
    fs::write(watched.join("kept.txt"), "kept").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    settle(&mut doc);
    assert_eq!(
        taken(&doc, &watched),
        [("kept.txt".to_owned(), "create".to_owned())]
    );
}
