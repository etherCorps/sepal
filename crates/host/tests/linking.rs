//! A module graph whose linking fails, imported again, leaves nothing alive
//! when the runtime is freed: QuickJS-ng asserts that, and aborts the process
//! otherwise (`crates/rquickjs-sys/PATCH.md`, change 3). Run on both engines.

use std::collections::HashMap;

use sepal::js::JsEngine;

/// Import `http://app.localhost/a.js` twice from `modules`, then free the
/// engine. The test passes if the process is still there.
fn import_twice_and_free(modules: &[(&str, &str)]) {
    let modules: HashMap<String, String> = modules
        .iter()
        .map(|(name, code)| (format!("http://app.localhost/{name}"), code.to_string()))
        .collect();
    let js = JsEngine::new().unwrap();
    js.set_modules(
        Box::new(move |url| modules.get(url).cloned().ok_or(format!("no {url}"))),
        None,
    );
    for _ in 0..2 {
        let _ = js.run_module("http://app.localhost/a.js", None);
    }
    drop(js);
}

#[test]
fn a_missing_import_after_a_bound_one() {
    import_twice_and_free(&[
        (
            "a.js",
            "import { x, missing } from './b.js'; export const y = x;",
        ),
        (
            "b.js",
            "export let x = 1; export function f() { return x; }",
        ),
    ]);
}

#[test]
fn a_missing_import_in_a_cycle() {
    import_twice_and_free(&[
        // b links all the way (it imports a, which is still linking) before
        // a fails on c: both go back to unlinked.
        (
            "a.js",
            "import { x } from './b.js'; import { missing } from './c.js'; export let y = 1;",
        ),
        (
            "b.js",
            "import { y } from './a.js'; export let x = 1; export const z = () => y;",
        ),
        ("c.js", "export let w = 1;"),
    ]);
}
