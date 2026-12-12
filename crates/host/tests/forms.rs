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

/// What a reset goes back to is taken again after each reset: the second
/// one returns to what the controls held when the user started editing
/// again, which here is what the app wrote in between.
#[test]
fn each_reset_starts_from_what_was_there_after_the_last() {
    let mut doc = load();
    fill(&mut doc, "#title", "one");
    fill(&mut doc, "#kept", "!");
    click(&mut doc, "#agree");
    click(&mut doc, "#undo");
    assert_eq!(text(&doc, "#resets"), "1");
    click(&mut doc, "#save");
    assert_eq!(text(&doc, "#sent"), format!("{AS_WRITTEN}&intent=save"));

    // The app writes another value, and the user edits again.
    click(&mut doc, "#rewrite");
    fill(&mut doc, "#title", "two");
    fill(&mut doc, "#kept", "?");
    click(&mut doc, "#agree");
    click(&mut doc, "#undo");
    assert_eq!(text(&doc, "#resets"), "2");
    let rewritten = AS_WRITTEN.replace("kept=as written", "kept=rewritten");
    click(&mut doc, "#save");
    assert_eq!(text(&doc, "#sent"), format!("{rewritten}&intent=save"));

    // A reset with nothing edited since changes nothing, in the host either.
    click(&mut doc, "#undo");
    fill(&mut doc, "#title", "x");
    click(&mut doc, "#save");
    assert_eq!(
        text(&doc, "#sent"),
        format!("{}&intent=save", rewritten.replace("title=", "title=x"))
    );
}

/// `bind:value` follows a reset, and no `input` event is sent for one: the
/// field's own `oninput` counts key presses only.
#[test]
fn a_bound_field_follows_a_reset_without_an_input_event() {
    let mut doc = load();
    fill(&mut doc, "#draft", "ab");
    assert_eq!(text(&doc, "#draft-state"), "ab");
    assert_eq!(text(&doc, "#heard"), "2");
    click(&mut doc, "#draft-undo");
    assert_eq!(text(&doc, "#draft-state"), "");
    assert_eq!(text(&doc, "#heard"), "2");

    // And again: the field is empty in the host, and the state follows.
    fill(&mut doc, "#draft", "c");
    assert_eq!(text(&doc, "#draft-state"), "c");
    click(&mut doc, "#draft-undo");
    assert_eq!(text(&doc, "#draft-state"), "");
    assert_eq!(text(&doc, "#heard"), "3");
}

/// What Sepal does not do for a form is said, once per form: constraints
/// are not enforced, and a submit that no listener takes loads nothing.
#[test]
fn what_is_not_done_is_said_once_per_form() {
    let mut doc = load();
    doc.js()
        .eval_string("globalThis.warned = []; console.warn = (...said) => void warned.push(said.join(' ')); ''")
        .unwrap();
    let warned = |doc: &SvelteDocument| -> Vec<String> {
        serde_json::from_str(&doc.js().eval_string("JSON.stringify(warned)").unwrap()).unwrap()
    };

    click(&mut doc, "#lost");
    click(&mut doc, "#lost");
    let said = warned(&doc);
    assert_eq!(said.len(), 2, "{said:?}");
    let form = r#"sepal: <form id="strict" action="/nowhere">"#;
    assert!(
        said[0].starts_with(form)
            && said[0].contains("(required, minlength)")
            && said[0].contains("does not enforce them yet"),
        "{said:?}"
    );
    assert!(
        said[1].starts_with(form)
            && said[1].contains("(POST)")
            && said[1].contains("no listener took it"),
        "{said:?}"
    );

    // A form without constraints whose listener takes the submit says nothing.
    click(&mut doc, "#save");
    assert_eq!(text(&doc, "#submits"), "1");
    assert_eq!(warned(&doc).len(), 2);
}

/// What the page asked the host to open, and what it was told when a click
/// did nothing. The app has no `permissions.open`, so every call is refused
/// and nothing opens on the machine that runs this.
fn watch_links(doc: &SvelteDocument) {
    doc.js()
        .eval_string(
            "globalThis.warned = []; console.warn = (...said) => void warned.push(said.join(' '));
             globalThis.opened = [];
             const call = __sb_host.call;
             __sb_host.call = (id, name, args) => {
                 if (name === 'open.open') opened.push(JSON.parse(args).target);
                 return call(id, name, args);
             };
             ''",
        )
        .unwrap();
}

fn list(doc: &SvelteDocument, name: &str) -> Vec<String> {
    serde_json::from_str(
        &doc.js()
            .eval_string(&format!("JSON.stringify({name})"))
            .unwrap(),
    )
    .unwrap()
}

const REFUSED: &str =
    "opening things in other apps is not allowed: add it to `permissions.open` in sepal.config";

/// A click on a link out of the app asks the host to open it, with the
/// permission `open()` needs. Refused, it says so, once per address.
#[test]
fn a_click_on_a_link_out_of_the_app_asks_to_open_it() {
    let mut doc = load();
    doc.layout(900, 1200);
    watch_links(&doc);

    click(&mut doc, "#out");
    assert_eq!(list(&doc, "opened"), ["https://example.com/docs"]);
    assert_eq!(
        list(&doc, "warned"),
        [format!(
            "sepal: a click on the link to https://example.com/docs did nothing: {REFUSED}"
        )]
    );
    // Asked again, said once.
    click(&mut doc, "#out");
    assert_eq!(list(&doc, "opened").len(), 2);
    assert_eq!(list(&doc, "warned").len(), 1);

    // On something inside the link, with `target`: there is no other window.
    click(&mut doc, "#blank-inner");
    // Mail, the same way; another scheme is the host's to refuse.
    click(&mut doc, "#mail");
    click(&mut doc, "#phone");
    assert_eq!(
        list(&doc, "opened")[2..],
        [
            "https://example.com/blank",
            "mailto:someone@example.com",
            "tel:+15550100"
        ]
    );
    let said = list(&doc, "warned");
    assert_eq!(said.len(), 4, "{said:?}");
    assert!(said[1].contains("https://example.com/blank") && said[1].ends_with(REFUSED));
    assert!(said[2].contains("mailto:someone@example.com") && said[2].ends_with(REFUSED));
    assert!(said[3].contains("tel:+15550100"), "{said:?}");
}

/// Enter on a link that has the focus, a click with a key held and the
/// middle button do what a click does: there is no tab to open a link in.
#[test]
fn enter_a_held_key_and_the_middle_button_follow_a_link_too() {
    let mut doc = load();
    doc.layout(900, 1200);
    watch_links(&doc);

    // Tab to the link, as a keyboard user gets there.
    let keyed = doc.query("#keyed").unwrap();
    for _ in 0..60 {
        if doc.base().get_focussed_node_id() == Some(keyed) {
            break;
        }
        press(&mut doc, "Tab");
    }
    assert_eq!(
        doc.base().get_focussed_node_id(),
        Some(keyed),
        "Tab never reached the link"
    );
    assert!(list(&doc, "opened").is_empty());
    press(&mut doc, "Enter");
    assert_eq!(list(&doc, "opened"), ["https://example.com/keyed"]);
    // Space is not Enter: on a link it scrolls, in a browser.
    press(&mut doc, " ");
    assert_eq!(list(&doc, "opened").len(), 1);

    let held = doc.query("#held").unwrap();
    doc.click_with(held, keyboard_types::Modifiers::META);
    doc.settle();
    doc.resolve();
    let middle = doc.query("#middle").unwrap();
    doc.middle_click(middle);
    doc.settle();
    doc.resolve();
    assert_eq!(
        list(&doc, "opened")[1..],
        ["https://example.com/held", "https://example.com/middle"]
    );
    assert_eq!(list(&doc, "warned").len(), 3);

    // The middle button on a button is nothing.
    let submits = text(&doc, "#submits");
    doc.middle_click(doc.query("#save").unwrap());
    doc.settle();
    assert_eq!(text(&doc, "#submits"), submits);
}

/// What a click on a link does not do: a cancelled one, one inside the
/// app, a script, a download.
#[test]
fn a_link_that_is_cancelled_or_leads_nowhere_out_opens_nothing() {
    let mut doc = load();
    doc.layout(900, 1200);
    watch_links(&doc);

    for link in ["#cancelled-link", "#inside", "#script", "#saved"] {
        click(&mut doc, link);
    }
    assert!(list(&doc, "opened").is_empty());
    assert!(
        list(&doc, "warned").is_empty(),
        "{:?}",
        list(&doc, "warned")
    );

    // Inside the app in a new window: there is none, and that is said.
    click(&mut doc, "#inside-blank");
    click(&mut doc, "#inside-blank");
    assert!(list(&doc, "opened").is_empty());
    assert_eq!(
        list(&doc, "warned"),
        [
            r#"sepal: a click on the link to http://app.localhost/elsewhere did nothing: target="_blank" asks for another window, and an app has one"#
        ]
    );
}
