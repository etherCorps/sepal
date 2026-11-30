# Patched copy of rquickjs-sys 0.14.0

This is the crates.io source of `rquickjs-sys` 0.14.0 (MIT,
https://github.com/DelSkayn/rquickjs), which carries QuickJS-ng 0.16.2 (MIT,
https://github.com/quickjs-ng/quickjs) in `quickjs/`, with three changes, in
`quickjs/quickjs.c` and `quickjs/quickjs.h`. `crates/host/Cargo.toml` swaps it
in through `[patch.crates-io]`. The changes are marked `sepal patch` (the
second `sepal patch 2`, the third `sepal patch 3`).

**Drop this copy** only once rquickjs ships a QuickJS-ng release that has
quickjs-ng PR #1931 (change 1), PR #1920 (change 2) and a fix for the leak
change 3 fixes, and the release's continuation API is the one change 2 backports (it was not
reviewed when it was taken, and may change before it is merged): remove the
`[patch.crates-io]` line and this folder together, and bump rquickjs as its
own commit.

## The changes

**1. Map and Set keys spread over the buckets.** `quickjs/quickjs.c`,
`map_hash_key`: the hash of every key that is not a string goes through
murmur3's 32-bit finalizer before the table takes its low bits as the bucket.
The context's seed is mixed in before the finalizer, so it changes buckets
too. Strings hash as before.

Upstream, a number key is hashed as `(low word ^ high word) * 3163` of its
double, an object or symbol as its address times 3163, a small BigInt as the
double of its value, and the bucket is the low bits of that. A small integer's
double ends in zero bits, and an object's address is aligned, so those low
bits hardly change from key to key: node ids 1 to 10,000 fell in 64 of 8,192
buckets, and every lookup walked a list. The renderer keys its node maps by id
(`elements`, `by_tag` in `renderer.js`), so every first visit to a screen paid
for it.

Keys that are the same for Map and Set still hash the same: the finalizer is a
function of the same value. 1 and 1.0 both hash as the double 1, -0 has
already become 0 (`map_normalize_key`), and every NaN is the one NaN.
`crates/host/tests/maps.rs` checks those, and order, deletes and growth for
each kind of key, on both engines.

Measured with `drive`'s `eval:` (release, `--features screenshot`): one round
is a new Map that sets, gets, tests and deletes 10,000 keys, then a new Set
that adds and tests them. Median of three launches, ms a round:

| keys | before | after |
|---|---:|---:|
| ints 1 to 10,000 | 91.5 | 3.35 |
| small BigInts | 94.2 | 3.30 |
| floats (i + 0.5) | 19.9 | 3.45 |
| objects | 21.8 | 3.25 |
| symbols | 14.1 | 3.25 |
| ints from 1,000,000 | 2.55 | 3.40 |
| strings (unchanged) | 3.10 | 3.20 |

Ints from a million were spread well by luck: their doubles' high words
change with every key. They now cost what strings do. The Tracker's Board,
headless at 1,000 issues, five launches: the first visit went from 137-147 ms
to 113-123, a repeat visit from 79 to 73-76.

**Upstream.** Reported in quickjs-ng issue #1815, and fixed in PR #1931
("Hash table fixes", merged 22 Nov 2026), which no release has yet (0.18.0
still multiplies by 3163). Upstream hashes every non-string key with a keyed
hash (wyhash on 64-bit targets), removes the old seed, stores each record's
hash, and hardens the shape, property and object tables against crafted
collisions. This change is smaller and only fixes the spread: murmur3's
finalizer is not keyed, so keys chosen to collide still can.

**2. A value carried through promise jobs.** `quickjs/quickjs.c` and
`quickjs/quickjs.h`: a backport of quickjs-ng PR #1920 ("Add
JS_GetContinuationData and JS_SetContinuationData", issue #1919) as it is at
commit `372e423102820e0d9cbe08e0472f79007a7c751c`, its `quickjs.c` and
`quickjs.h` parts unchanged (63 lines; `api-test.c` is not in this crate), with
a `sepal patch 2` mark at each place it touches. The PR was open and not
reviewed when it was taken (28 Nov 2026).

It keeps one value per runtime and carries it from where work is queued to
where it runs, like V8's continuation-preserved embedder data:

- a job runs with the value that was current when `JS_EnqueueJob` queued it
  (`queueMicrotask` too);
- a promise reaction (`then`, `catch`, `finally`, `await`, async generators)
  runs with the value that was current when it was registered, not when the
  promise settles;
- a thenable job gets the value of the code that called `resolve`;
- the previous value is restored when the job ends;
- `FinalizationRegistry` callbacks run with `undefined`;
- callbacks that come from the embedder (for us timers and frame callbacks)
  are not tracked: `shims.js` captures the value when they are scheduled.

QuickJS-ng 0.16.2 has `JS_SetPromiseHook`, but it fires no BEFORE or AFTER
around promise reactions, and `await` makes no promise of its own (issue
#1740), so it cannot carry such a value. The host gives the two functions to
JavaScript as `__sb_host.continuation()` and `__sb_host.set_continuation(value)`
(`src/js/quickjs.rs`), and `packages/sepal/src/async-context.js` builds
`AsyncLocalStorage` on them, as the V8 host does on its own embedder data.
`crates/host/tests/continuation.rs` has a test for each rule above, on both
engines (the `FinalizationRegistry` one on QuickJS only).

**3. A module linked again after its link failed.** `quickjs/quickjs.c`,
`js_inner_module_linking`. Linking takes a reference to each var_ref it puts
in a module's import slots (the `var_refs` of the module's function) and in
its local export entries. When the link fails, the modules it was linking go
back to unlinked but keep those references. It fails on an import that the
other module does not export, or on an exception in the call that sets up the
module's functions, which is where the stem's stop lands when it interrupts
the loading of `_server/` (the interrupt is polled every 10,000 calls and
jumps, so where it lands varies). Linking the same modules again, as the
next `import` of them does, takes the references again and overwrites the
slots. Each slot set before the failure is then one reference short of
being freed, and `JS_FreeRuntime`'s `assert(list_empty(&rt->gc_obj_list))`
aborts the process.

Now each of the three places that sets a slot releases what it held, after
taking the new reference: on a relink the slot holds the same var_ref, and
releasing it first could free it before it is set again.

Found with QuickJS's leak dump (`CFLAGS=-DENABLE_DUMPS` and
`JS_SetDumpFlags(rt, JS_DUMP_LEAKS)`): what was left were the two export
var_refs of the stem's `node:async_hooks` (`AsyncLocalStorage` and
`default`), one reference each. `crates/host/tests/linking.rs` imports two
module graphs whose link fails, twice each, and frees the runtime;
`tests/stem.rs` (`many_stems_stopped_right_after_they_start`) stops stems
at every point of their start. Both run on both engines. The stem also runs
no more JavaScript once it has been stopped (`stem.rs`), so it no longer
imports its entry a second time; this change covers every other way of
linking a module twice.

**Upstream.** quickjs-ng master has the same code (30 Nov 2026). Not
reported yet.

## The marker

A `sepal patch` of its own, not counted among the changes above. `build.rs`, upstream's, prints one more line:
`cargo:patched=3`, the revision of the patches above. `Cargo.toml`
gives the crate that build script and `links = "sepal-rquickjs-sys"`, so the line
reaches the `sepal` crate's build script as `DEP_SEPAL_RQUICKJS_SYS_PATCHED`.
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
code without a word. The first revision, 2, was the count of changes on
29 Nov 2026; revision 3 added change 3 (30 Nov 2026).

## Editing it

`build.rs` copies `quickjs/` to `OUT_DIR` and compiles it there, and only
reruns when an environment variable changes. After editing a C file, `touch
build.rs`, or the old object is linked.
