# Patched copy of blitz-dom 0.3.0-beta.4

This is the crates.io source of `blitz-dom` 0.3.0-beta.4 (MIT OR Apache-2.0,
https://github.com/DioxusLabs/blitz) with nineteen changes. `crates/host/Cargo.toml`
swaps it in through `[patch.crates-io]`.

## The changes

**1. Inline SVG colours.** `src/node/serialize.rs`, in `write_outer_html_in_style`: the colour substituted
for `currentColor` when an inline `<svg>` is handed to usvg is converted to
legacy sRGB first (`into_srgb_legacy()`), so it serialises as `rgb(...)`.

Without it, a colour computed in another colour space serialises as
`lab(...)` or `oklch(...)`. usvg cannot parse those: strokes disappear and
fills turn black. Tailwind v4's whole palette is affected.

**2. No panic on an unresolvable URL.** `src/document.rs`, `resolve_url`:
upstream panics when a URL cannot be resolved against the document's base URL.
That happens for a malformed URL (`<img src="http://[">`), and for any relative
URL when the base is the default `data:` URL. The URL comes from app content,
so it now resolves to `about:invalid` instead, which the net provider rejects.

**3. Hit testing a box in a line of text.** `src/node/node.rs`, `hit_inner`:
when a node lays its children out as a line (an "inline root"), the point is
moved into the node's content box, because the text layout is measured from
there. Upstream moves it back for out-of-flow children only. Boxes in the
line (a `<button>` between words, any `inline-block`) are placed relative to
the border box too, so they were tested as if shifted right and down by the
container's padding and border: a button in a `padding: 24px` box only took
clicks 24 px below and to the right of where it was drawn. The point is now
moved back for every child. `tests/shadcn.rs` has the test.

**4. A press moves the focus.** `src/events/pointer.rs`, `handle_pointerdown`
and `handle_click`: in a browser the focus moves when the mouse button goes
down, to the nearest ancestor that can take it (a button, a link, anything
with `tabindex`), or away from whatever had it. Upstream moves it on `click`,
only to text inputs, checkboxes and a few others, and clears it after any
click that matched none of those. So a clicked `<button>` never had the focus
(no keys reached it), and a click that landed somewhere else, or was
synthesised from the keyboard, took the focus away from the element that had
just been given it. The press now does it, without a focus ring, and
`handle_click` no longer clears. Component libraries depend on this: Bits UI
handles a Select's arrow keys on its trigger, which has the focus because it
was pressed.

**5. `:focus-visible` matches.** `src/stylo.rs`: upstream answers `false` for
this pseudo-class, so no focus ring styled with it ever shows, which is every
Tailwind `focus-visible:` utility. It now matches elements whose state has
`FOCUSRING`, which Blitz already sets on keyboard focus (and change 4 leaves
off for a press). `:focus-within` is still always false.

**6. Asking what is animating.** `src/stylo.rs`, `BaseDocument::animations_end`:
a new public method that says when the last CSS animation or transition
running on a node ends. The animation sets are private to the crate, and the
host needs this to answer `element.getAnimations()`, which component libraries
wait on before they remove an element that is animating out.

**7. Siblings are restyled only when they can depend on each other.**
`src/mutator.rs`, `set_attribute` and `clear_attribute`: upstream restyles the
whole subtree of the parent whenever an attribute is set, in case a selector
such as `a + b` or `a ~ b` styles a sibling by it. On a list of 1000 rows that
restyles all of them for one class change. Stylo records on the parent whether
a selector with a sibling combinator was ever tried on its children
(`HAS_SLOW_SELECTOR_LATER_SIBLINGS`), so the parent is now only restyled when
that is set. `crates/host/tests/restyle.rs` checks that descendants and
siblings still follow an attribute change, in a family that has such a
selector and in one that does not.

**8. `:has()` works.** Three places.

- `src/document.rs`, next to the other Stylo preferences:
  `layout.css.has-selector.enabled` is set. Without it Stylo drops every rule
  that contains `:has()` while it parses the stylesheet, so upstream styles
  nothing with it. Tailwind's `has-*` and `group-has-*` utilities are such
  rules.
- `src/stylo.rs`, `BaseDocument::restyle_has_anchors`: when an element's
  attributes, state or children change, the elements whose `:has()` may now
  match differently are restyled. Those are its ancestors and, for
  `:has(+ x)` and `:has(~ x)`, the siblings before each of them. Stylo flags
  every element it has tried a `:has()` selector on, and whether the element
  is the subject (`a:has(b)`, restyle it alone) or not (`a:has(b) c`, restyle
  below and after it); two process-wide flags record whether any such
  selector exists, so a page without `:has()` pays nothing.
- `src/mutator.rs` and `src/document.rs` (`snapshot_node_and`): the calls to
  it, from attribute changes, from children being added or removed, and from
  state changes such as focus and `:checked`.

`crates/host/tests/restyle.rs` has the test.

**9. Adding and removing children restyles what depends on it, no more and
no less.** `src/mutator.rs`, the function behind `append_children` and
`insert_nodes_before`, and `remove_node`:

- Upstream restyles everything under the parent when a child is added. A
  dialog appended to `<body>` restyles the whole page. Now only the added
  nodes are styled, unless a selector that depends on a child's position
  (`:first-child`, `:last-child`, `:nth-child()`, `a + b`) or on there being
  children (`:empty`) was tried on that parent's children, which Stylo
  records on the parent. Then the parent's subtree is restyled as before.
- Upstream restyles nothing when a child is removed, so `:last-child`,
  `:nth-child()` and `:empty` kept matching what they matched before the
  removal. With the same condition, the parent's subtree is now restyled.

Opening a Select from the shadcn example (its list is appended to `<body>`
and measured seven times): best of 8 runs, 39.7 ms before, 20.1 ms after.
`crates/host/tests/restyle.rs` has the test.

Upstream `main` has the same code for (1) as of 22 Nov 2026; (2) to (5) and (7) to (9) were not checked; (6) is an addition, not a fix. Remove this directory and
the `[patch]` entry once a release contains the fix.

**10. A bare `checked` ticks the box.** `src/mutator.rs`,
`set_input_checked_state`: upstream parses the value as a bool, so `checked=""`
(what Svelte sends for `checked={true}`, and what HTML means by a bare
`checked`) failed to parse and was ignored on an input that already existed:
the box stayed unticked. The empty string now means checked. `"true"` and
`"false"` work as before.

Changes 11 to 13 make a small change to a large page cost what it changes.
Measured on the tracker example with 5,000 rows shown (195,000 nodes),
QuickJS, release: `j` (a class and a `data-` attribute on two rows) went
from 64 to 33 ms, the rest being the app's own JavaScript; the page's layouts
in that turn from 21 ms to under 1. Opening a Select went from 521 to 268 ms;
what is left is restyling every element once for the `pointer-events: none`
Bits UI puts on `<body>`, which is inherited, so every element's style does
change. On a page of 200 rows a Select went from 32 to 23 ms.
`profile_every_row_shown` in `crates/host/tests/tracker/bench.rs` measures it.

**11. An attribute that only styles restyles only its element.**
`src/mutator.rs`, `set_attribute`, `clear_attribute` and
`acts_through_styles_only`: upstream restyles the element's whole subtree and
marks it all for rebuilding and relayout whenever any attribute is set or
removed. For `class`, `style`, `data-*` and `aria-*` on an HTML element the
element is now only restyled, and Stylo takes it from there: the snapshot
taken before the change restyles the descendants and siblings whose
selectors depend on it, children are restyled when an inherited value
changes, and the damage comes from comparing the old and new styles, as it
already does for `:hover`. So a background change repaints instead of
relaying out the page, and `overflow: hidden` on `<body>` no longer restyles
every element. Other attributes, and anything inside an `<svg>` (whose
attributes are the source of the drawing), work as upstream.
`crates/host/tests/restyle.rs` has the test.

**12. An unchanged inline SVG is not parsed again.** `src/layout/construct.rs`,
in `collect_layout_children`, and `src/node/svg.rs` (`inline_source`): an
inline `<svg>` is drawn from a source serialised from its subtree, and
upstream parses it again whenever anything in the subtree was restyled. The
source is now kept, and a drawing whose source did not change is kept too.
`pointer-events` on `<body>` used to re-parse all 10,000 icons of the
tracker: 60 ms.

**13. A resolve that changed nothing lays nothing out.** `src/resolve.rs`
and `src/document.rs` (`laid_out_in`):

- `resolve_layout`: upstream runs Taffy from the root and rounds every
  node's box on every resolve, 4 ms on a page of 195,000 nodes when nothing
  changed (Taffy's caches make the layout itself cheap; the rounding is
  not). Any change to a box clears the layout caches from it up to the root,
  so when the root still has its cache and the viewport is the same, the
  pass is skipped.
- `resolve_layout_children`: upstream visits every node to rebuild the box
  tree; subtrees without damage are now skipped, by the same test
  `propagate_damage_flags` uses (1.5 ms on that page).

**14. A box that clips its overflow clips clicks too.** `src/node/node.rs`,
`hit_inner`, with `clips_descendants`: an element that clips its overflow
(as blitz-paint decides in `render.rs`, `should_clip`: `overflow` other than
`visible` on either axis, or paint containment; never the root element)
draws nothing of its descendants outside its padding box, and now nothing
there is hit either. Outside the padding box the element itself is hit on
its border, and nothing otherwise.

Upstream tests the descendants anyway, and in the box's scrolled
coordinates, where a point above a list scrolled down by 40 px counts as
inside it. Rows scrolled out of the top of a list took the clicks meant for
the buttons drawn above it (`examples/counter`: scroll the list a little and
"start timer" stops working), and text overflowing an `overflow: hidden` box
took clicks outside the box (SvelteKit's route announcer, which
`sepal/adapter` gives `pointer-events: none` for that reason). Tests that
clicked rows far below the window scroll them into view first now
(`SvelteDocument::scroll_into_view`).

**15. The layout tree's debug check looks only at the layout tree.**
`src/resolve.rs`, `assert_layout_parents_consistent` (debug builds only):
upstream checks the layout children of every node in the document. Below a
`display: none` box, `resolve_layout_children` never walks, because the box
has no layout children. The lists down there keep what they held when the
box was hidden, and a child freed since is no longer in the slab. Nothing
lays out, paints or hit-tests those lists, and showing the box again
rebuilds them. The check now walks the tree that is kept, from the root.

Upstream panicked on it ("layout child … is not in the slab") in every
debug build: the Tracker's list column hides behind the detail pane in a
narrow window, the rows' labels change, and V8 collects the old ones
(`ops::tests::a_node_freed_below_a_hidden_box_is_not_a_layout_child`).

**16. An animation that ends starts no transitions.** `src/stylo.rs`, in
`resolve_stylist` (before and after the traversal) and `animation_rule`.
When an animation ends, the next style pass drops it from the element's
style, and Stylo's Servo path starts transitions from the element's old
style (`ElementAnimationSet::update_transitions_for_new_style`, with
`apply_active_animations` on top). That style was computed in the last pass
while the animation ran, so it still holds the animation's last frame, and an
element with a `transition-duration` transitions from it to its own value.
The CSS Transitions spec has animations in the before-change style "updated
to the current time", where one that has ended without a fill adds nothing,
so a browser starts none. Tailwind's `duration-*` sets `transition-duration`
and leaves `transition-property` at `all`, so every shadcn overlay that
animates in with tw-animate-css (`animate-in duration-100`) ran a second,
invisible 100 ms transition of `opacity`, `transform` and `filter` after its
animation: the Tracker's New issue dialog drew for 100 ms more after each
open (tracker item dialog-draws-too-long).

Now an animation that ends in a pass, with `animation-fill-mode` `none` or
`backwards`, is filled `forwards` (`both`) for that pass only, and its
`is_new` is set to mark it. Stylo's `apply_active_animations` then puts its
end keyframe in the before-change style: for a keyframe the animation does
not write (tw-animate-css's `enter` has only `from`), the element's own value.
`animation_rule` leaves marked animations out of the new style, so a change
that lands in the same pass still transitions, from the element's old
value. The traversal drops the animation; one that is still there after it
(its element was not restyled) gets its own fill back. `is_new` is otherwise
only reset here: Servo's script reads it for events, Blitz does not.

What it does not cover: an animation whose last keyframe is not the
element's value and that has no fill still starts a transition, from that
keyframe (the spec starts none). That needs the before-change style computed
without the animation, in Stylo. `crates/host/tests/animations.rs` has the
tests: a from-only animation and a from-and-to one that ends on the element's
value end with no transition, `forwards` and `both` still hold their last
keyframe, and a class change in the pass an animation ends still transitions,
from 1, not from the animation's last frame (0.933 before this change).
Neither Stylo main nor Blitz main had changed this on 3 Dec 2026, and Servo's
own driver (`animation_manager.rs`) finishes animations the same way.

**17. `position: sticky`.** `src/sticky.rs`, new, and five calls into it.
Taffy 0.15 lays a sticky box out in normal flow and leaves its insets alone
("applying the sticky offset is the responsibility of the caller once it
knows the scroll position"), blitz-dom already paints one as positioned and
gives it a stacking context, and upstream applied no offset: a sticky box
scrolled away with everything else.

`BaseDocument::update_sticky` works the offset out and adds it to the box's
`final_layout.location`, which paint and hit testing read, so both follow
with no change of their own (blitz-paint is not patched); `unrounded_layout`
keeps the position in flow, and `physical_unrounded_geometry` (in
`src/document.rs` and `src/layout/writing_mode.rs`), which client rectangles
come from, adds the offset of every sticky box on the way up. The scrollport
is the nearest ancestor whose `overflow` is `hidden`, `scroll` or `auto`, or
the viewport at the page's scroll when there is none (the root element
scrolls the viewport). Each inset that is not `auto` keeps that border edge
inside the scrollport, as far as the margin box stays in the containing
block's content box; for a child of the scroll box itself that is everything
the box scrolls. With both insets of an axis and no room, the start wins.
Offsets are not rounded: a box stuck to the edge of a box scrolled by a
fraction of a pixel (a thumb's drag) stays on the edge.

It runs after every layout (`resolve_layout` in `src/resolve.rs`: rounding
has just written every box where it is in flow) and on every scroll write
(`write_scroll_offset` in `src/scrolling.rs` for a box,
`BaseDocument::set_viewport_scroll` for the page), over the boxes
`propagate_damage_flags` (`src/layout/damage.rs`) found sticky when they were
restyled: `BaseDocument::sticky`, node to offset, checked each time, so a
node that is gone or no longer sticky drops out. A page with no sticky box
pays one empty-map check per layout and per scroll.

A scroll box's scrollbar is drawn over its sticky children, and a press on
the thumb drags it: blitz-paint draws it after the box's content, and
change 18 keeps a sticky child with a `z-index` (`sticky top-0 z-10`) inside
the box, under the scrollbar. `compare/results/sticky.md` has the window
check.

Not covered: sticky table parts (`<thead>`), sticky inline boxes and
pseudo-elements, vertical writing modes and transforms; `scrollIntoView`
does not allow for a stuck header, so a row can end up under one; a box
sticks to one scrollport, the nearest, as in CSS. `crates/host/tests/sticky.rs`
has the tests: a scroll box, the containing block's end, clicks and measured
rectangles, a box that stops being sticky or is removed, the window when the
page scrolls, and the pixels with the scrollbar over the box.

**This change goes when Blitz merges its own.** Blitz main had none on 8 Dec
2026; DioxusLabs/blitz#887 and its follow-up #960 were open, and touch
blitz-paint and stylo_taffy as well. When a Blitz release has sticky
positioning, drop this change rather than carry it over.

**18. A scroll box is a stacking context.** `src/node/node.rs`, in
`is_stacking_context_root`: a box whose `overflow-x` or `overflow-y` is
`scroll` or `auto` is one, whether or not its content overflows it, so the
order does not change when a list grows long enough to scroll. CSS makes
none. Upstream lifted a box with a `z-index` other than 0 out of a scroll box
into the enclosing stacking context (`src/layout/paint_tree.rs`), which
paints it after the scroll box and its overlay scrollbar (blitz-paint draws
the scrollbar after the box's own children, the lifted box in an ancestor's
pass) and hit-tests it first: a `sticky top-0 z-10` header covered the thumb
and took presses on it, so the list could not be dragged from there
(`compare/results/sticky.md`, scenario 25). Chromium draws an overlay
scrollbar over such boxes. Now they are painted and hit-tested inside the
scroll box, in the order of their `z-index`, under its scrollbar, and
clipped by it: lifted, a z-indexed row scrolled out of a list was drawn, and
hit, outside the list.

The cost, not as in a browser: nothing inside a scroll box rises above what
lies over the box from outside it, whatever its `z-index`. A menu opened
inside a list, rather than at the page level, goes under a header or bar
from outside the list that overlaps it. shadcn's Dialog, Select and Tooltip
put their content at the page level (Bits UI's portal). A box whose
containing block is outside the scroll box (`position: fixed`, or
`absolute` against a positioned ancestor of the scroll box) is not inside it
in Blitz's paint tree, and is not affected. A negative `z-index` inside a
scroll box is painted over the box's own background, not under it.
`overflow: hidden` boxes are left as they are: they show no scrollbar.
`crates/host/tests/sticky.rs` has the tests: the thumb over a `z-index: 10`
sticky box, z-indexes inside one scroll box stacking by their numbers, and
the menu inside a list under a bar from outside it (and at the page level,
or fixed, over it).

**19. Over a scrollbar's thumb the pointer is over its scroll box.**
`src/document.rs`, in `set_hover_to`: while a thumb shows under the pointer
(the thumb a press there would drag), the hovered node is the thumb's scroll
box, not the box under the thumb, as in Chromium. Upstream started a thumb's
drag in the default action of a `pointerdown` it had first dispatched to the
box under the thumb: that box heard the `pointerdown` and `mousedown` of
every drag of a thumb over it, and its `:hover` and cursor applied over the
thumb. Now the scroll box gets the pointer's events there, and hover and
cursor are its own. A faded thumb takes nothing, as upstream: the box under
it gets the press. The test is the thumb's in `crates/host/tests/sticky.rs`.

## The marker

A `sepal patch` of its own, not counted among the changes above. `build.rs`, new (upstream has no build script), prints:
`cargo:patched=18`, the revision of the patches above. `Cargo.toml`
gives the crate that build script and `links = "sepal-blitz-dom"`, so the line
reaches the `sepal` crate's build script as `DEP_SEPAL_BLITZ_DOM_PATCHED`.
`crates/host/build.rs` (`PATCHED`) checks it: a build against the stock
crate from crates.io, which has neither, or against another release's
copy, at another revision, stops there and names the `[patch.crates-io]`
line to add. Without it, an app's own build (`native/`, which has to carry
the patch lines itself) would quietly compile against the stock crate and
lose every change above.

**It changes with the patches.** Raise the revision by one whenever
anything in the patches above changes: a change added, dropped or edited,
or all of them carried over to a new upstream version when Blitz is
upgraded. Set it in this crate's `build.rs` and in `crates/host/build.rs`,
in the same commit. It is not the number of changes: an edited change
keeps the count, and an app whose `sepal` resolves to a newer 0.x.y while
its patch lines still point at an older tag would build against the old
code without a word. The first revision, 15, was the count of changes on
29 Nov 2026.

## Updating

Do not edit anything else here. To move to a new blitz-dom version, replace the
directory with that version's source and reapply the nineteen changes (search for
`sepal patch`).
