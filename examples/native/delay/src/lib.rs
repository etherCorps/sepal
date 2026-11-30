//! A plugin for examples/native, in a crate of its own as a real one is:
//! `delay.after({ ms, value })` answers at once and sends `delay.done` with
//! `value` once, `ms` later, to the runtime that asked. One sleep on a thread
//! of its own and nothing on an interval (invariant 7). Gated by
//! `permissions.delay`.

use std::time::Duration;

use sepal::{Call, Plugin};

#[derive(serde::Deserialize)]
struct After {
    ms: u64,
    value: serde_json::Value,
}

pub fn init() -> Plugin {
    Plugin::new("delay").command("after", |call: &Call, after: After| {
        let events = call.events();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(after.ms));
            events.emit("done", &after.value);
        });
        Ok(())
    })
}
