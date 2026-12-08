//! Windows gives a program's main thread 1 MB of stack unless the program asks
//! for more when it is linked; macOS and Linux give 8 MB. The JavaScript engine
//! alone may use 4 MB (`src/js/quickjs.rs`), so ask for what the others have.
//!
//! It also tells the crate which target it is built for, and refuses to
//! build it against the stock copies of the crates Sepal patches, except
//! on docs.rs.

/// Sepal's patched crates: name, `links` key, the revision of its patches
/// this sepal expects, and the feature that brings it in (none: always).
/// Each copy says it is Sepal's, and which revision of its patches it has,
/// through its build script's metadata (`cargo:patched=N`, "The marker" in
/// its PATCH.md). The stock crate from crates.io says nothing, and a build
/// that would quietly lose the fixes, or use another release's, stops here
/// instead, naming the `[patch.crates-io]` lines to add. A revision goes up
/// by one whenever anything in that crate's patches changes, here and in
/// its build script in the same commit: a change added, dropped or edited,
/// or all of them carried over to a new upstream version.
const PATCHED: [(&str, &str, u32, Option<&str>); 5] = [
    ("blitz-dom", "sepal-blitz-dom", 17, None),
    ("rquickjs-sys", "sepal-rquickjs-sys", 3, None),
    (
        "anyrender_vello_hybrid",
        "sepal-anyrender-vello-hybrid",
        18,
        Some("window"),
    ),
    ("vello_gpu", "sepal-vello-gpu", 2, Some("window")),
    ("wgpu-hal", "sepal-wgpu-hal", 4, Some("window")),
];

fn check_patches() {
    let env_name = |text: &str| text.to_uppercase().replace('-', "_");
    let mut missing = Vec::new();
    let mut other = Vec::new();
    for (name, links, revision, feature) in PATCHED {
        if let Some(feature) = feature
            && std::env::var_os(format!("CARGO_FEATURE_{}", env_name(feature))).is_none()
        {
            continue;
        }
        match std::env::var(format!("DEP_{}_PATCHED", env_name(links))) {
            Ok(found) if found == revision.to_string() => {}
            Ok(found) => other.push(format!(
                "{name} is a patched copy at revision {found} where this sepal expects {revision}, from another release"
            )),
            Err(_) => missing.push(name),
        }
    }
    if missing.is_empty() && other.is_empty() {
        return;
    }
    // docs.rs builds the crate alone, where nothing names the copies, and
    // without the network, so nothing can hand them to it. It only runs
    // rustdoc, which does not check function bodies, and the calls that
    // need the copies are all in bodies: the stock crates are enough for
    // the API's pages. It says so with `DOCS_RS`. A real build let through
    // here does not compile: the host calls what only the copies have.
    println!("cargo:rerun-if-env-changed=DOCS_RS");
    if std::env::var_os("DOCS_RS").is_some() {
        println!(
            "cargo::warning=DOCS_RS is set: sepal is built without Sepal's patched copies of {}, which is enough for its documentation and for nothing else",
            missing
                .iter()
                .copied()
                .chain(other.iter().filter_map(|line| line.split(' ').next()))
                .collect::<Vec<_>>()
                .join(", ")
        );
        return;
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let repository = std::env::var("CARGO_PKG_REPOSITORY").unwrap_or_default();
    let mut why = Vec::new();
    if !missing.is_empty() {
        why.push(format!(
            "this build has the stock {} from crates.io, without the fixes the host depends on (each copy's PATCH.md, in {repository}, lists them)",
            missing.join(", ")
        ));
    }
    why.extend(other.iter().cloned());
    let named: Vec<&str> = PATCHED
        .iter()
        .map(|(name, ..)| *name)
        .filter(|name| {
            missing.contains(name)
                || other
                    .iter()
                    .any(|line| line.starts_with(&format!("{name} ")))
        })
        .collect();
    // One line in cargo's summary; the lines to copy below it, as they are.
    println!(
        "cargo::error=sepal is not built against this release's patched copies of {} (the [patch.crates-io] lines to add are below)",
        named.join(", ")
    );
    eprintln!(
        "sepal needs Sepal's patched copies of the crates it patches: {}.\n\nAdd these lines to the Cargo.toml you build from (the one with your [package] or [workspace]):\n\n[patch.crates-io]",
        why.join("; ")
    );
    for name in named {
        eprintln!("{name} = {{ git = \"{repository}\", tag = \"v{version}\" }}");
    }
    std::process::exit(1);
}

fn main() {
    check_patches();
    // The target this host is built for, which compiled modules record
    // (`src/bytecode.rs`): bytecode from another platform is not loaded.
    println!(
        "cargo:rustc-env=SEPAL_TARGET={}",
        std::env::var("TARGET").expect("cargo sets TARGET for build scripts")
    );
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
        let stack = if msvc {
            "/STACK:8388608"
        } else {
            "-Wl,--stack,8388608"
        };
        println!("cargo:rustc-link-arg-bins={stack}");
    }
}
