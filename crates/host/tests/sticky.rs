//! `position: sticky` (blitz-dom patch 17): a box stays inside its scrollport
//! while what is around it scrolls, as far as its containing block lets it.
//! What is drawn, what a click hits and what a script measures all move with
//! it; the scroll box's scrollbar is drawn over it.
//!
//! Uses the shadcn example's bundle for its DOM layer, with a page of its
//! own. Build it first: `pnpm run build` in the repository root.

use std::path::Path;

use sepal::SvelteDocument;

/// A 100px list below a 30px header. In what the list scrolls over: `#top`
/// (sticky, 0-20), rows 0-9 (20-220), `#mid` (sticky 20px down, at 220), rows
/// 10-19 (240-440), `#group` (440-540) with `#inner` (sticky) and four rows,
/// rows 20-49 (540-1140). Under the list `#bar` (sticky to the window, at
/// 130) and 2000px more, so the page scrolls too.
const CSS: &str = "
    body { margin: 0 }
    #head { height: 30px }
    #list { height: 100px; width: 200px; overflow-y: scroll }
    #list div { height: 20px }
    #list #group { height: 100px }
    #top { position: sticky; top: 0; background: rgb(255, 0, 0) }
    #mid { position: sticky; top: 20px; background: rgb(0, 0, 255) }
    #inner { position: sticky; top: 0; background: rgb(0, 128, 0) }
    #bar { position: sticky; top: 10px; height: 20px; background: rgb(255, 0, 255) }
    #tall { height: 2000px }
    #list .flat { position: static }
";

const SETUP: &str = "
    (() => {
        document.body.textContent = '';
        const add = (parent, id) => {
            const node = document.createElement('div');
            node.id = id;
            node.addEventListener('click', (event) => {
                globalThis.clicked = id;
                event.stopPropagation();
            });
            parent.appendChild(node);
            return node;
        };
        add(document.body, 'head');
        const list = add(document.body, 'list');
        add(list, 'top');
        for (let n = 0; n < 10; n++) add(list, 'row' + n);
        add(list, 'mid');
        for (let n = 10; n < 20; n++) add(list, 'row' + n);
        const group = add(list, 'group');
        add(group, 'inner');
        for (let n = 0; n < 4; n++) add(group, 'in' + n);
        for (let n = 20; n < 50; n++) add(list, 'row' + n);
        add(document.body, 'bar');
        add(document.body, 'tall');
        return '';
    })()
";

fn page() -> SvelteDocument {
    let mut doc = SvelteDocument::with_css(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/shadcn/dist"
        )),
        CSS,
    )
    .expect("run `pnpm run build` in the repository root first");
    doc.layout(400, 300);
    eval(&mut doc, SETUP);
    doc
}

fn eval(doc: &mut SvelteDocument, code: &str) -> String {
    let result = doc.js().eval_string(code).unwrap();
    doc.settle();
    doc.resolve();
    result
}

/// Scroll the list to `top`, as a script does.
fn scroll(doc: &mut SvelteDocument, top: u32) {
    eval(
        doc,
        &format!("document.getElementById('list').scrollTop = {top}; ''"),
    );
}

/// Where a box's top edge is in the window.
fn top_of(doc: &SvelteDocument, id: &str) -> f64 {
    let node = doc.query(&format!("#{id}")).unwrap();
    doc.rect(node).unwrap().1
}

/// What a click at a point lands on.
fn at(doc: &mut SvelteDocument, x: f32, y: f32) -> String {
    eval(doc, "globalThis.clicked = ''; ''");
    doc.click_at(x, y);
    eval(doc, "clicked")
}

#[test]
fn a_sticky_box_stays_in_its_scroll_box() {
    let mut doc = page();
    assert_eq!(top_of(&doc, "top"), 30.0, "where it is in flow");
    assert_eq!(top_of(&doc, "mid"), 250.0, "further down, out of view");

    // Not reached yet: it scrolls with the rows.
    scroll(&mut doc, 100);
    assert_eq!(top_of(&doc, "top"), 30.0, "the first one stays");
    assert_eq!(top_of(&doc, "mid"), 150.0);
    assert_eq!(top_of(&doc, "row0"), -50.0, "a row goes");

    // Reached: 20px under the list's top edge, its `top`.
    scroll(&mut doc, 210);
    assert_eq!(top_of(&doc, "mid"), 50.0);
    scroll(&mut doc, 300);
    assert_eq!(top_of(&doc, "top"), 30.0);
    assert_eq!(top_of(&doc, "mid"), 50.0);

    // And back to where it was in flow.
    scroll(&mut doc, 0);
    assert_eq!(top_of(&doc, "top"), 30.0);
    assert_eq!(top_of(&doc, "mid"), 250.0);

    // The wheel moves it as a script does.
    doc.wheel(50.0, 80.0, 0.0, 300.0);
    assert_eq!(top_of(&doc, "mid"), 50.0);
}

#[test]
fn a_sticky_box_leaves_with_its_containing_block() {
    let mut doc = page();
    // `#group` is at 440-540 of what the list scrolls.
    scroll(&mut doc, 430);
    assert_eq!(top_of(&doc, "inner"), 40.0, "not at the top yet");
    scroll(&mut doc, 450);
    assert_eq!(top_of(&doc, "inner"), 30.0, "stuck to the list's top edge");
    assert_eq!(top_of(&doc, "in0"), 40.0, "the row after it went under it");
    // The group's last 20px are all that is left of it: the box fills them.
    scroll(&mut doc, 530);
    assert_eq!(top_of(&doc, "group") + 100.0, 40.0);
    assert_eq!(top_of(&doc, "inner"), 20.0, "pushed out by the group's end");
    scroll(&mut doc, 600);
    assert_eq!(top_of(&doc, "inner"), -50.0, "gone with it");
}

#[test]
fn a_click_lands_on_a_sticky_box_where_it_is_drawn() {
    let mut doc = page();
    assert_eq!(at(&mut doc, 50.0, 35.0), "top");
    assert_eq!(at(&mut doc, 50.0, 55.0), "row0");

    scroll(&mut doc, 300);
    assert_eq!(at(&mut doc, 50.0, 35.0), "top", "still at the top");
    assert_eq!(at(&mut doc, 50.0, 55.0), "mid", "stuck under it");
    // Under the two: what scrolled there. 300 + 45 is in row 15, at 340-360.
    assert_eq!(at(&mut doc, 50.0, 75.0), "row15");

    // A script measures it where it is drawn.
    assert_eq!(
        eval(
            &mut doc,
            "['top', 'mid'].map((id) => document.getElementById(id).getBoundingClientRect().top).join()"
        ),
        "30,50"
    );
}

#[test]
fn a_box_that_stops_being_sticky_goes_back_and_a_removed_one_is_forgotten() {
    let mut doc = page();
    scroll(&mut doc, 300);
    assert_eq!(top_of(&doc, "mid"), 50.0);

    eval(&mut doc, "document.getElementById('mid').className = 'flat'; ''");
    assert_eq!(top_of(&doc, "mid"), -50.0, "in flow: 30 + 220 - 300");
    eval(&mut doc, "document.getElementById('mid').className = ''; ''");
    assert_eq!(top_of(&doc, "mid"), 50.0, "sticky again");

    eval(&mut doc, "document.getElementById('mid').remove(); ''");
    scroll(&mut doc, 320);
    assert_eq!(top_of(&doc, "top"), 30.0, "the other one still sticks");
    // Row 10 moved up by the 20px `#mid` took: 30 + 220 - 320.
    assert_eq!(top_of(&doc, "row10"), -70.0);
}

#[test]
fn a_sticky_box_sticks_to_the_window_when_the_page_scrolls() {
    let mut doc = page();
    assert_eq!(top_of(&doc, "bar"), 130.0, "under the list");

    // The wheel outside the list scrolls the page.
    doc.wheel(300.0, 200.0, 0.0, 60.0);
    assert_eq!(top_of(&doc, "list"), -30.0, "the page scrolled");
    assert_eq!(top_of(&doc, "bar"), 70.0, "not reached yet");

    doc.wheel(300.0, 200.0, 0.0, 440.0);
    assert_eq!(top_of(&doc, "bar"), 10.0, "10px under the window's top edge");
    assert_eq!(at(&mut doc, 50.0, 20.0), "bar", "and a click finds it there");
    assert_eq!(at(&mut doc, 50.0, 50.0), "tall");

    doc.wheel(300.0, 200.0, 0.0, -5000.0);
    assert_eq!(top_of(&doc, "bar"), 130.0, "back in flow");
}

#[cfg(feature = "screenshot")]
#[test]
fn a_sticky_box_is_drawn_where_it_sticks_under_the_scrollbar() {
    use sepal::screenshot::render_rgba;

    let mut doc = page();
    let pixel = |rgba: &[u8], x: usize, y: usize| {
        let at = (y * 400 + x) * 4;
        (rgba[at], rgba[at + 1], rgba[at + 2])
    };
    const RED: (u8, u8, u8) = (255, 0, 0);
    const BLUE: (u8, u8, u8) = (0, 0, 255);

    scroll(&mut doc, 300);
    let (drawn, ..) = render_rgba(&mut doc, 400, 300, 1.0);
    assert_eq!(pixel(&drawn, 50, 35), RED, "`#top` at the list's top edge");
    assert_eq!(pixel(&drawn, 50, 55), BLUE, "`#mid` under it");
    assert_ne!(pixel(&drawn, 50, 75), BLUE, "and rows under that");
    assert_ne!(pixel(&drawn, 50, 25), RED, "nothing above the list");

    // Scrolled a little, the scrollbar's thumb is at the top of the list, where
    // `#top` sticks: it is drawn over it, not under.
    scroll(&mut doc, 10);
    let (drawn, ..) = render_rgba(&mut doc, 400, 300, 1.0);
    // To look at it: STICKY_PNG=/tmp/sticky.png cargo test --features screenshot --test sticky
    if let Ok(file) = std::env::var("STICKY_PNG") {
        std::fs::write(file, sepal::screenshot::render_png(&mut doc, 400, 300, 2.0)).unwrap();
    }
    assert_eq!(pixel(&drawn, 50, 40), RED, "`#top`, stuck");
    assert!(
        (150..200).any(|x| pixel(&drawn, x, 40) != RED),
        "the scrollbar is drawn over the sticky box: {:?}",
        (180..200).map(|x| pixel(&drawn, x, 40)).collect::<Vec<_>>()
    );
}
