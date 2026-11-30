//! __NAME__, a Sepal plugin. An app adds it with `sepal add <its package>`;
//! its commands are `__NAME__.<command>`, which run only when the app grants
//! `permissions.__NAME__`.

use sepal::{Call, Plugin};

/// The plugin, for `sepal::App::new().plugin(__RUST__::init())`.
pub fn init() -> Plugin {
    Plugin::new("__NAME__").command("hello", |call: &Call, name: String| {
        // What the app granted, as written in its permissions: the plugin's
        // to read (a list of folders, an object, `true`).
        let _granted = call.permission();
        Ok(format!("Hello, {name}!"))
    })
}
