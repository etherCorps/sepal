//! examples/native: the page, with the plugin it builds into its own host
//! (examples/native/delay, a crate of its own) and the app's own command,
//! as `native/src/main.rs` registers them. The page greets through the
//! command and shows what the plugin sends back a moment later.
//!
//! Build the app first: `pnpm run build` in the repository root. Building
//! `native/` itself is cargo's, through the CLI (`sepal native build`).

use std::path::Path;
use std::time::{Duration, Instant};

use sepal::{App, Call, SvelteDocument};

#[test]
fn the_example_greets_and_hears_from_its_plugin() {
    // As examples/native/native/src/main.rs has it.
    let app = App::new()
        .plugin(sepal_delay::init())
        .command("hello", |_call: &Call, name: String| {
            Ok(format!("Hello, {name}!"))
        });
    let dist = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/native/dist"
    ));
    let mut doc =
        SvelteDocument::for_app(&app.load(dist).expect("run `pnpm run build` first")).unwrap();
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
}
