//! Runs a Svelte app compiled for the `sepal` renderer on top of Blitz.
//!
//! ```text
//! index.html  --parsed-->  blitz-dom
//! its scripts (Svelte + renderer)  --op batches-->  SvelteDocument  -->  blitz-dom  -->  paint
//!                                  <---events----
//! ```

//!
//! The crate's API is [`App`]: an app's own host, with its commands and
//! plugins (`src/command.rs`). **Anything not on this page can change in
//! any release.** The other modules are public for the host's own tests
//! and tools, and hidden from the documentation: they are not part of
//! that API.

mod cli;
mod command;
mod events;
mod hud;
mod page;
mod settings;
mod timers;

pub use command::{App, Call, Plugin, Setup};
pub use events::{Emitted, Events};
pub use settings::Settings;

#[doc(hidden)]
pub mod api;
#[doc(hidden)]
pub mod app;
#[doc(hidden)]
pub mod bundle;
#[doc(hidden)]
pub mod bytecode;
#[doc(hidden)]
pub mod document;
#[doc(hidden)]
pub mod js;
#[doc(hidden)]
pub mod net;
#[doc(hidden)]
pub mod ops;
#[doc(hidden)]
pub mod scroll;
#[doc(hidden)]
pub mod stem;
#[doc(hidden)]
pub mod testing;
#[doc(hidden)]
pub mod updater;

#[cfg(feature = "screenshot")]
#[doc(hidden)]
pub mod screenshot;

#[cfg(feature = "window")]
#[doc(hidden)]
pub mod window;

#[doc(hidden)]
pub use command::Commands;
#[doc(hidden)]
pub use document::{SvelteDocument, TurnStats};
