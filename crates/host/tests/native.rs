//! examples/native: the page, with the plugin it builds into its own host
//! (examples/native/delay, a crate of its own) and the app's own command,
//! as `native/src/main.rs` registers them. The page greets through the
//! command and shows what the plugin sends back a moment later.
//!
//! Build the app first: `pnpm run build` in the repository root. Building
//! `native/` itself is cargo's, through the CLI (`sepal native build`).

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use sepal::{App, Call, SvelteDocument};

#[test]
fn the_example_greets_and_hears_from_its_plugin() {
    // As examples/native/native/src/main.rs and plugins.rs have it.
    let app = App::new()
        .plugin(sepal_watch::init())
        .plugin(sepal_delay::init())
        .command("hello", |_call: &Call, name: String| {
            Ok(format!("Hello, {name}!"))
        });
    let built = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/native/dist"
    ));
    assert!(
        built.join("app.json").is_file(),
        "run `pnpm run build` first"
    );
    // A copy without `fs`: the page's `mkdir` of its data folder is then
    // refused, and the test makes nothing outside its scratch directory.
    let dist = std::env::temp_dir().join(format!("sepal-native-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dist);
    fs::create_dir_all(dist.join("assets")).unwrap();
    for entry in fs::read_dir(built)
        .unwrap()
        .chain(fs::read_dir(built.join("assets")).unwrap())
    {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            let relative = entry.path().strip_prefix(built).unwrap().to_owned();
            fs::copy(entry.path(), dist.join(relative)).unwrap();
        }
    }
    let manifest = fs::read_to_string(dist.join("app.json")).unwrap();
    let mut manifest: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    manifest["permissions"]
        .as_object_mut()
        .unwrap()
        .remove("fs");
    fs::write(dist.join("app.json"), manifest.to_string()).unwrap();
    let mut doc = SvelteDocument::for_app(&app.load(&dist).unwrap()).unwrap();
    doc.layout(480, 320);

    let text = |doc: &SvelteDocument, selector: &str| doc.text(doc.query(selector).unwrap());
    let started = Instant::now();
    while text(&doc, "#later") == "waiting" {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the plugin never answered"
        );
        doc.wait(0.02);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(text(&doc, "#greeting"), "Hello, world!");
    assert_eq!(text(&doc, "#later"), "a moment later");
    assert!(
        text(&doc, "#changes").contains("permissions.fs"),
        "{}",
        text(&doc, "#changes")
    );
}
