//! This app's own host. JavaScript calls a command with `invoke('hello',
//! 'world')` from `sepal/native`; see https://github.com/etherCorps/sepal.
mod plugins;

fn main() -> std::process::ExitCode {
    plugins::add(sepal::App::new())
        .plugin(sepal_delay::init())
        .command("hello", |_call: &sepal::Call, name: String| {
            Ok(format!("Hello, {name}!"))
        })
        .run()
}
