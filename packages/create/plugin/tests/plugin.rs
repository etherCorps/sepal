//! The plugin's commands, without an app: `App::invoke` calls one as the
//! page would, with the permissions given.

use serde_json::json;

#[test]
fn hello_answers_with_the_key_and_is_refused_without_it() {
    let app = sepal::App::new().plugin(__RUST__::init());
    assert_eq!(
        app.invoke("__NAME__.hello", json!("world"), json!({ "__NAME__": true })),
        Ok(json!("Hello, world!"))
    );
    let refused = app
        .invoke("__NAME__.hello", json!("world"), json!({}))
        .unwrap_err();
    assert!(refused.contains("`permissions.__NAME__`"), "{refused}");
}
