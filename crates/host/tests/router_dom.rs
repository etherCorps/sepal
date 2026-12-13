//! SvelteKit's router and the DOM layer together: `examples/router-dom-probe`,
//! two routes under one layout, each with a Bits UI Select, Dialog and
//! Tooltip. Bits UI portals its popups into `<body>`, outside the route that
//! made them, so this checks they go when the route goes, and that the
//! router still hears link clicks with the DOM layer loaded.
//!
//! Build the bundle first: `pnpm run build` in the repository root.

use std::path::Path;

use sepal::SvelteDocument;
use sepal::app::AppDir;

fn load() -> SvelteDocument {
    let dist = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/router-dom-probe/dist"
    ));
    let app = AppDir::from_dir(dist).expect("run `pnpm run build` in the repository root first");
    let mut doc = SvelteDocument::for_app(&app).unwrap();
    doc.layout(900, 700);
    doc
}

#[track_caller]
fn text(doc: &SvelteDocument, selector: &str) -> String {
    let node = doc
        .query(selector)
        .unwrap_or_else(|| panic!("nothing matches {selector}"));
    doc.text(node)
}

#[track_caller]
fn click(doc: &mut SvelteDocument, selector: &str) {
    let node = doc
        .query(selector)
        .unwrap_or_else(|| panic!("nothing matches {selector}"));
    doc.click(node);
    doc.settle();
    doc.resolve();
    // SvelteKit lets the page repaint before it follows a link: a
    // `requestAnimationFrame`, then a `setTimeout(0)`, which runs a turn later.
    doc.wait(0.04);
}

/// Click something inside the Dialog. The box is centred with
/// `translate(-50%, -50%)`, which `doc.rect` does not apply and hit testing does.
#[track_caller]
fn click_in_dialog(doc: &mut SvelteDocument, selector: &str) {
    let (_, _, dialog_width, dialog_height) = doc
        .rect(doc.query("[data-slot=dialog-content]").unwrap())
        .unwrap();
    let (x, y, width, height) = doc.rect(doc.query(selector).unwrap()).unwrap();
    doc.click_at(
        (x - dialog_width / 2.0 + width / 2.0) as f32,
        (y - dialog_height / 2.0 + height / 2.0) as f32,
    );
    doc.settle();
    doc.resolve();
}

fn focused(doc: &SvelteDocument) -> String {
    doc.query(":focus")
        .and_then(|node| doc.attr(node, "id").or_else(|| doc.attr(node, "data-slot")))
        .unwrap_or_default()
}

/// Whatever Bits UI left in `<body>` besides the app's own tree.
fn popups(doc: &SvelteDocument) -> usize {
    [
        "[data-select-content]",
        "[role=dialog]",
        "[data-dialog-overlay]",
        "[data-tooltip-content]",
        "[data-bits-floating-content-wrapper]",
    ]
    .iter()
    .map(|selector| doc.query_all(selector).len())
    .sum()
}

/// Open and close everything on the page, the way a user would.
fn use_the_page(doc: &mut SvelteDocument, name: &str) {
    assert_eq!(text(doc, "#title"), format!("Page {name}"));

    // Select: opens with this route's items, Escape closes it, focus stays on the trigger.
    click(doc, "#fruit");
    doc.wait(0.2);
    assert_eq!(doc.query_all("[data-select-content]").len(), 1);
    assert!(
        text(doc, "[data-select-content]").contains(&format!("Apple {name}")),
        "the list belongs to page {name}: {}",
        text(doc, "[data-select-content]")
    );
    doc.press("Escape");
    doc.wait(0.3);
    assert!(
        doc.query("[data-select-content]").is_none(),
        "Select closed"
    );
    assert_eq!(focused(doc), "fruit");

    // Dialog: a click inside it reaches its button, Escape closes it, focus goes back.
    click(doc, "#open-dialog");
    doc.wait(0.3);
    assert_eq!(doc.query_all("[role=dialog]").len(), 1);
    assert_eq!(
        text(doc, "[role=dialog] [data-slot=dialog-title]"),
        format!("Dialog {name}")
    );
    click_in_dialog(doc, "#in-dialog");
    assert_eq!(text(doc, "#in-dialog"), "clicked 1");
    assert!(
        doc.query("[role=dialog]").is_some(),
        "the click did not dismiss it"
    );
    doc.press("Escape");
    doc.wait(0.4);
    assert!(doc.query("[role=dialog]").is_none(), "Dialog closed");
    assert_eq!(focused(doc), "open-dialog");
    assert_eq!(doc.attr(doc.query("body").unwrap(), "style"), None);

    // Tooltip: appears on hover, goes when the pointer leaves.
    let (left, top, width, height) = doc.rect(doc.query("#tip").unwrap()).unwrap();
    doc.move_to(5.0, 690.0);
    doc.move_to((left + width / 2.0) as f32, (top + height / 2.0) as f32);
    doc.wait(0.3);
    assert_eq!(text(doc, "[data-tooltip-content]"), format!("Tip {name}"));
    doc.move_to(5.0, 690.0);
    doc.wait(0.4);
    assert!(
        doc.query("[data-tooltip-content]").is_none(),
        "Tooltip gone"
    );

    assert_eq!(popups(doc), 0, "nothing left open on page {name}");
}

#[test]
fn bits_ui_survives_twenty_navigations() {
    let mut doc = load();
    assert_eq!(text(&doc, "#location"), "/");
    let body_children = doc.query_all("body > *").len();

    let mut live = Vec::new();
    for round in 0..20 {
        let (name, link, path) = if round % 2 == 0 {
            ("B", "#nav-b", "/b")
        } else {
            ("A", "#nav-a", "/")
        };
        // SvelteKit's click listener sits on `<html>`; the DOM layer must not
        // keep it from seeing a click on a link. `#nav-a` is under SvelteKit's
        // route announcer, which must not take the click (sveltekit.js).
        click(&mut doc, link);
        doc.wait(0.1);
        assert_eq!(text(&doc, "#location"), path, "round {round}");
        assert_eq!(popups(&doc), 0, "round {round}: nothing from the last page");
        assert_eq!(
            doc.query_all("body > *").len(),
            body_children,
            "round {round}: no portal containers left in <body>"
        );
        use_the_page(&mut doc, name);
        doc.collect_garbage();
        live.push(doc.live_nodes());
    }
    println!("live nodes after each navigation: {live:?}");
    assert!(
        live.iter().all(|&n| n == live[0]),
        "live nodes grow with navigation: {live:?}"
    );
}

/// A link inside portalled content (the Dialog) still navigates, and the
/// Dialog it was in goes with the page.
#[test]
fn a_link_inside_a_dialog_navigates() {
    let mut doc = load();
    click(&mut doc, "#open-dialog");
    doc.wait(0.3);
    click_in_dialog(&mut doc, "#dialog-link");
    doc.wait(0.5);
    assert_eq!(text(&doc, "#location"), "/b");
    assert_eq!(text(&doc, "#title"), "Page B");
    assert_eq!(popups(&doc), 0, "the Dialog went with page A");
    assert_eq!(
        doc.attr(doc.query("body").unwrap(), "style"),
        None,
        "scrolling unlocked"
    );
    // And page B works.
    use_the_page(&mut doc, "B");

    // From the keyboard, as a command palette does: Enter on a focused link
    // in the Dialog. Focus starts on the content; Tab reaches the button, then the link.
    click(&mut doc, "#open-dialog");
    doc.wait(0.3);
    doc.press("Tab");
    doc.press("Tab");
    assert_eq!(focused(&doc), "dialog-link");
    doc.press("Enter");
    doc.wait(0.5);
    assert_eq!(text(&doc, "#location"), "/");
    assert_eq!(popups(&doc), 0, "the Dialog went with page B");
    use_the_page(&mut doc, "A");
}

/// A click on an item in the Select's list picks it: SvelteKit's listener
/// on `<html>` sees the click too, and must leave it alone.
#[test]
fn a_click_in_a_select_list_picks() {
    let mut doc = load();
    click(&mut doc, "#nav-b");
    click(&mut doc, "#fruit");
    doc.wait(0.2);
    // The list is placed with a transform, which `doc.rect` does not apply.
    let style = doc
        .attr(
            doc.query("[data-bits-floating-content-wrapper]").unwrap(),
            "style",
        )
        .unwrap();
    let inner = style
        .split_once("translate(")
        .unwrap()
        .1
        .split_once(')')
        .unwrap()
        .0;
    let px = |v: &str| v.trim().trim_end_matches("px").parse::<f64>().unwrap();
    let (x, y) = inner.split_once(',').map(|(x, y)| (px(x), px(y))).unwrap();
    let item = doc
        .rect(doc.query("[data-select-item][data-value=banana]").unwrap())
        .unwrap();
    doc.click_at(
        (x + item.0 + item.2 / 2.0) as f32,
        (y + item.1 + item.3 / 2.0) as f32,
    );
    doc.wait(0.4);
    assert_eq!(text(&doc, "#fruit"), "banana");
    assert_eq!(text(&doc, "#location"), "/b", "no navigation");
    assert_eq!(popups(&doc), 0);
}

/// Click a field and type into it.
#[track_caller]
fn fill(doc: &mut SvelteDocument, selector: &str, typed: &str) {
    click(doc, selector);
    doc.type_text(typed);
    doc.settle();
}

fn eval(doc: &SvelteDocument, script: &str) -> String {
    doc.js().eval_string(script).unwrap()
}

/// A GET form is the router's: SvelteKit's `submit` listener clones the
/// form, reads `method` and `action` off the copy, builds the query from
/// `new FormData(form, submitter)` and navigates. Nothing is loaded.
#[test]
fn a_get_form_navigates_through_the_router() {
    let mut doc = load();
    click(&mut doc, "#nav-forms");
    assert_eq!(text(&doc, "#location"), "/forms");

    // By its button, whose own name and value go with the field's.
    fill(&mut doc, "#q", "green tea");
    click(&mut doc, "#go");
    doc.wait(0.1);
    assert_eq!(text(&doc, "#location"), "/b?q=green+tea&via=button");
    assert_eq!(text(&doc, "#title"), "Page B");

    // By Enter in the field, which presses that button.
    click(&mut doc, "#nav-forms");
    fill(&mut doc, "#q", "x");
    doc.press("Enter");
    doc.settle();
    doc.wait(0.1);
    assert_eq!(text(&doc, "#location"), "/b?q=x&via=button");

    // A listener of the form's own that cancels the submit keeps the page:
    // the router leaves a prevented event alone.
    click(&mut doc, "#nav-forms");
    click(&mut doc, "#stay-go");
    doc.wait(0.1);
    assert_eq!(text(&doc, "#kept"), "1");
    assert_eq!(text(&doc, "#location"), "/forms");
}

/// `use:enhance` attaches (it reads `method` off a clone of the form), and
/// takes a POST form's submit: its callback gets the data, the button and
/// the action. This app has no server, so the callback cancels the request.
#[test]
fn enhance_takes_a_post_form() {
    let mut doc = load();
    click(&mut doc, "#nav-forms");
    fill(&mut doc, "#name", "Ada");
    click(&mut doc, "#remember");
    click(&mut doc, "#send");
    doc.wait(0.1);
    assert_eq!(
        text(&doc, "#seen"),
        "name=Ada&remember=on&intent=send by send to /forms?/save"
    );
    assert_eq!(text(&doc, "#location"), "/forms", "the router left it");
}

/// The form's methods, called by a script: `requestSubmit()` with and
/// without a button, and `reset()` the way SvelteKit calls it.
#[test]
fn request_submit_and_reset_from_a_script() {
    let mut doc = load();
    click(&mut doc, "#nav-forms");
    fill(&mut doc, "#name", "Ada");
    click(&mut doc, "#remember");

    eval(&doc, "document.querySelector('#post').requestSubmit(); ''");
    doc.settle();
    doc.wait(0.1);
    assert_eq!(
        text(&doc, "#seen"),
        "name=Ada&remember=on by nothing to /forms?/save"
    );
    eval(
        &doc,
        "document.querySelector('#post').requestSubmit(document.querySelector('#send')); ''",
    );
    doc.settle();
    doc.wait(0.1);
    assert_eq!(
        text(&doc, "#seen"),
        "name=Ada&remember=on&intent=send by send to /forms?/save"
    );
    // A button of another form is refused, as is something that is no button.
    assert_eq!(
        eval(
            &doc,
            "const post = document.querySelector('#post');
             const refused = (submitter) => { try { post.requestSubmit(submitter); return 'taken'; } catch (error) { return error.name; } };
             refused(document.querySelector('#go')) + ' ' + refused(document.querySelector('#name'))"
        ),
        "NotFoundError TypeError"
    );

    eval(
        &doc,
        "HTMLFormElement.prototype.reset.call(document.querySelector('#post')); ''",
    );
    doc.settle();
    doc.resolve();
    assert_eq!(text(&doc, "#resets"), "1");
    // The field is empty again in the host, and the box unticked: typing
    // starts over, and one click ticks it.
    fill(&mut doc, "#name", "x");
    click(&mut doc, "#remember");
    click(&mut doc, "#send");
    doc.wait(0.1);
    assert_eq!(
        text(&doc, "#seen"),
        "name=x&remember=on&intent=send by send to /forms?/save"
    );
}

/// A link out of the app, as on the page sv creates: SvelteKit's click
/// listener leaves another origin to the browser, and here that is a
/// request to the host to open it (refused: this app has no
/// `permissions.open`, so nothing opens). The page stays where it is, and
/// the router goes on working; a link inside the app asks for nothing.
#[test]
fn a_link_out_of_the_app_is_handed_to_the_system() {
    let mut doc = load();
    watch_links(&doc);

    click(&mut doc, "#nav-out");
    assert_eq!(eval(&doc, "opened.join()"), "https://svelte.dev/docs/kit");
    assert_eq!(
        eval(&doc, "warned.join('\\n')"),
        "sepal: a click on the link to https://svelte.dev/docs/kit did nothing: opening things in other apps is not allowed: add it to `permissions.open` in sepal.config"
    );
    assert_eq!(text(&doc, "#location"), "/");
    use_the_page(&mut doc, "A");

    click(&mut doc, "#nav-b");
    doc.wait(0.5);
    assert_eq!(text(&doc, "#location"), "/b");
    assert_eq!(text(&doc, "#title"), "Page B");
    assert_eq!(eval(&doc, "opened.length + ''"), "1");
}

/// The requests to open something that the page made of the host, and
/// what it was told. Nothing opens: this app has no `permissions.open`.
fn watch_links(doc: &SvelteDocument) {
    eval(
        doc,
        "globalThis.warned = []; console.warn = (...said) => void warned.push(said.join(' '));
         globalThis.opened = [];
         const call = __sb_host.call;
         __sb_host.call = (id, name, args) => {
             if (name === 'open.open') opened.push(JSON.parse(args).target);
             return call(id, name, args);
         };
         ''",
    );
}

/// An app guards unsaved changes in `beforeNavigate`. The user clicks a
/// link out of the app, comes back, and clicks a link inside it: the guard
/// runs for that navigation too. SvelteKit takes a click on a link out as
/// the page about to unload, and noted that it was navigating so that the
/// unload would not ask the guard twice; here nothing unloads, and the note
/// stayed until a navigation had finished, which skipped the guard. `sepal()`
/// takes that note out of SvelteKit's client (the third edit in `patch`).
#[test]
fn before_navigate_runs_for_the_navigation_after_a_link_out() {
    let mut doc = load();
    // The guard runs for a navigation, and for the link out itself.
    click(&mut doc, "#nav-b");
    doc.wait(0.5);
    assert_eq!(text(&doc, "#guards"), "1", "an ordinary navigation");
    click(&mut doc, "#nav-out");
    assert_eq!(text(&doc, "#guards"), "2", "the link out");
    assert_eq!(text(&doc, "#location"), "/b");

    click(&mut doc, "#nav-a");
    doc.wait(0.5);
    assert_eq!(text(&doc, "#location"), "/", "the navigation itself");
    assert_eq!(
        text(&doc, "#guards"),
        "3",
        "the guard did not run for the navigation after a link out"
    );
}

/// A guard that cancels keeps the user in the app: for a link out, the
/// host is not asked to open anything, as a browser would not leave the
/// page. Once there is nothing unsaved, the link opens again.
#[test]
fn a_guard_that_cancels_keeps_a_link_out_from_opening() {
    let mut doc = load();
    watch_links(&doc);

    click(&mut doc, "#unsaved");
    click(&mut doc, "#nav-out");
    assert_eq!(text(&doc, "#guards"), "1", "the guard was asked");
    assert_eq!(
        eval(&doc, "opened.length + ''"),
        "0",
        "and nothing was asked of the host"
    );
    assert_eq!(eval(&doc, "warned.join()"), "");
    // It keeps a link inside the app from being followed too.
    click(&mut doc, "#nav-b");
    doc.wait(0.5);
    assert_eq!(text(&doc, "#location"), "/");
    assert_eq!(text(&doc, "#guards"), "2");

    click(&mut doc, "#unsaved");
    click(&mut doc, "#nav-out");
    assert_eq!(eval(&doc, "opened.join()"), "https://svelte.dev/docs/kit");
    assert_eq!(text(&doc, "#guards"), "3");
}
