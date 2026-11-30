// Written by `sepal add`: it lists the app's plugins, and is written again
// when one is added or removed. Edits here are lost.
pub fn add(app: sepal::App) -> sepal::App {
    app
        .plugin(sepal_watch::init())
}
