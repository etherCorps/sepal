//! `calyx`, the prebuilt host: Sepal's host with its built-in APIs and
//! nothing else. An app's own host is this line with its commands and
//! plugins (`sepal::App`); `src/cli.rs` has the command line both take.

fn main() -> std::process::ExitCode {
    sepal::App::new().run()
}
