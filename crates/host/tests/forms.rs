//! Forms in an app without the DOM layer (`examples/forms`): a click on a
//! submit button and Enter in a field reach `onsubmit`, a reset button
//! reaches `onreset` and puts the controls back, and `new FormData(form,
//! submitter)` reads one control of each kind. The page shows what its last
//! `submit` event carried.
//!
//! Build the bundle first: `pnpm run build` in the repository root.

use std::path::Path;

use sepal::SvelteDocument;
use sepal::app::AppDir;

/// What the form sends as it is written, before `intent`, the button's own.
const AS_WRITTEN: &str =
    "title=&kept=as written&token=t1&upload=file(,0)&notes=&news=yes&size=s&colour=Green&tags=a&tags=c";

fn load() -> SvelteDocument {
    let dist = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/forms/dist"
    ));
    let app = AppDir::from_dir(dist).expect("run `pnpm run build` in the repository root first");
    let mut doc = SvelteDocument::for_app(&app).unwrap();
    doc.layout(900, 700);
    doc
}

#[track_caller]
fn text(doc: &SvelteDocument, selector: &str) -> String {
    doc.text(doc.query(selector).unwrap())
}

#[track_caller]
fn click(doc: &mut SvelteDocument, selector: &str) {
    let node = doc
        .query(selector)
        .unwrap_or_else(|| panic!("nothing matches {selector}"));
    doc.click(node);
    doc.settle();
    doc.resolve();
}

fn press(doc: &mut SvelteDocument, key: &str) {
    doc.press(key);
    doc.settle();
    doc.resolve();
}

/// Click a field and type into it.
#[track_caller]
fn fill(doc: &mut SvelteDocument, selector: &str, typed: &str) {
    click(doc, selector);
    doc.type_text(typed);
    doc.settle();
}

#[test]
fn a_click_on_a_submit_button_submits_its_form() {
    let mut doc = load();
    // A <button> without a `type` is a submit button. The event names it,
    // and its own name and value are sent with the rest.
    click(&mut doc, "#save");
    assert_eq!(text(&doc, "#submits"), "1");
    assert_eq!(text(&doc, "#by"), "save");
    assert_eq!(text(&doc, "#sent"), format!("{AS_WRITTEN}&intent=save"));

    click(&mut doc, "#publish");
    assert_eq!(text(&doc, "#by"), "publish");
    assert_eq!(text(&doc, "#sent"), format!("{AS_WRITTEN}&intent=publish"));

    // A button outside the form that names it with `form`.
    click(&mut doc, "#outside");
    assert_eq!(text(&doc, "#submits"), "3");
    assert_eq!(text(&doc, "#by"), "outside");
    assert_eq!(text(&doc, "#sent"), format!("{AS_WRITTEN}&intent=outside"));
}

#[test]
fn some_buttons_submit_nothing() {
    let mut doc = load();
    // `type=button`, a disabled button, and one whose click a listener
    // cancelled with `preventDefault()`.
    for button in ["#plain", "#disabled", "#cancelled"] {
        click(&mut doc, button);
        assert_eq!(text(&doc, "#submits"), "0", "{button}");
    }
}

#[test]
fn enter_in_a_field_submits() {
    let mut doc = load();
    // The form's first submit button is its default button: Enter presses it.
    fill(&mut doc, "#title", "Hi");
    press(&mut doc, "Enter");
    assert_eq!(text(&doc, "#submits"), "1");
    assert_eq!(text(&doc, "#by"), "save");
    assert!(text(&doc, "#sent").starts_with("title=Hi&"));

    // In a <textarea> Enter is a line break.
    fill(&mut doc, "#notes", "a");
    press(&mut doc, "Enter");
    assert_eq!(text(&doc, "#submits"), "1");

    // No button and one field: Enter submits, and nothing is the submitter.
    fill(&mut doc, "#alone", "x");
    press(&mut doc, "Enter");
    assert_eq!(text(&doc, "#submits"), "2");
    assert_eq!(text(&doc, "#by"), "none");
    assert_eq!(text(&doc, "#sent"), "q=x");

    // No button and two fields: it does not.
    fill(&mut doc, "#first", "y");
    press(&mut doc, "Enter");
    assert_eq!(text(&doc, "#submits"), "2");
}

#[test]
fn form_data_reads_what_the_user_changed() {
    let mut doc = load();
    fill(&mut doc, "#title", "T");
    fill(&mut doc, "#notes", "N");
    // A ticked box is sent, with `on` when it has no value; an unticked one
    // is not; a radio button takes the place of the other in its group.
    click(&mut doc, "#agree");
    click(&mut doc, "#news");
    click(&mut doc, "#large");
    click(&mut doc, "#publish");
    assert_eq!(
        text(&doc, "#sent"),
        "title=T&kept=as written&token=t1&upload=file(,0)&notes=N&agree=on&size=l&colour=Green&tags=a&tags=c&intent=publish"
    );
}

#[test]
fn a_reset_button_puts_the_controls_back() {
    let mut doc = load();
    fill(&mut doc, "#title", "T");
    fill(&mut doc, "#notes", "N");
    click(&mut doc, "#agree");
    click(&mut doc, "#news");
    click(&mut doc, "#large");
    click(&mut doc, "#undo");
    assert_eq!(text(&doc, "#resets"), "1");
    assert_eq!(text(&doc, "#submits"), "0", "a reset is not a submit");

    click(&mut doc, "#save");
    assert_eq!(text(&doc, "#sent"), format!("{AS_WRITTEN}&intent=save"));

    // The host's own state went back too, not only what JavaScript holds:
    // typing starts from an empty field, and a click ticks the box again.
    fill(&mut doc, "#title", "x");
    fill(&mut doc, "#notes", "y");
    click(&mut doc, "#agree");
    click(&mut doc, "#news");
    click(&mut doc, "#save");
    assert_eq!(
        text(&doc, "#sent"),
        "title=x&kept=as written&token=t1&upload=file(,0)&notes=y&agree=on&size=s&colour=Green&tags=a&tags=c&intent=save"
    );
}
