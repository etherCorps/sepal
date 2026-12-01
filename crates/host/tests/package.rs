//! What crates.io gets: `sepal` and `sepal-watch` as `cargo package` takes
//! them.
//!
//! The whole check is `cargo package` itself, whose verify build compiles
//! the packaged files alone. That is a second build of the host, so it runs
//! once per release, in release.yml's test job. These are the cheap half,
//! for every pull request: which files each package takes, and that no
//! packaged file reads one the package does not hold.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// The crates that are published, and what each one's `include` names
/// besides `src/`.
const CRATES: [(&str, &[&str]); 2] = [
    (
        "crates/host",
        &["README.md", "LICENSE", "build.rs", "examples/drive.rs"],
    ),
    ("plugins/watch", &["README.md", "LICENSE"]),
];

/// What Cargo writes into a package itself.
const CARGOS: [&str; 4] = [
    ".cargo_vcs_info.json",
    "Cargo.lock",
    "Cargo.toml",
    "Cargo.toml.orig",
];

/// The `env!` names a packaged file may read: none of them is a path. A new
/// one goes here once it is known not to point outside the package
/// (`CARGO_MANIFEST_DIR` does, in what a dependent builds).
const ENV: [&str; 2] = ["CARGO_PKG_VERSION", "SEPAL_TARGET"];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The files `cargo package` takes from the crate in `dir`, without Cargo's own.
fn packaged(dir: &Path) -> BTreeSet<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let listed = Command::new(cargo)
        // Without its lock file, the list needs no dependency resolved:
        // nothing is asked of a registry, and none has to be there.
        .args([
            "package",
            "--list",
            "--exclude-lockfile",
            "--allow-dirty",
            "--offline",
        ])
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .output()
        .expect("cargo runs");
    assert!(
        listed.status.success(),
        "cargo package --list in {}:\n{}",
        dir.display(),
        String::from_utf8_lossy(&listed.stderr)
    );
    String::from_utf8(listed.stdout)
        .unwrap()
        .lines()
        .map(|file| file.replace('\\', "/"))
        .filter(|file| !CARGOS.contains(&file.as_str()))
        .collect()
}

/// Every file under `dir/at`, as `at/…`. Not the Finder's `.DS_Store`.
fn files_in(dir: &Path, at: &str, found: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir.join(at)).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        let path = format!("{at}/{name}");
        if entry.file_type().unwrap().is_dir() {
            files_in(dir, &path, found);
        } else if !name.starts_with('.') {
            found.insert(path);
        }
    }
}

/// `path`, written in `file`, from the package's root; `None` when it
/// leaves the package.
fn from_root(file: &str, path: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let joined = Path::new(file).parent().unwrap().join(path);
    for part in joined.components() {
        match part {
            Component::Normal(name) => parts.push(name.to_str()?.to_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

/// The string literals a macro is called with in `text`: `Err` with the
/// line of a call whose argument is something else, which cannot be checked.
fn literals<'a>(text: &'a str, name: &str) -> Vec<Result<&'a str, &'a str>> {
    let mut found = Vec::new();
    for line in text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
    {
        for (at, _) in line.match_indices(name) {
            // `env!(` is also the end of `option_env!(`, which reads the same way.
            let rest = &line[at + name.len()..];
            found.push(
                rest.strip_prefix('"')
                    .and_then(|rest| rest.split_once('"'))
                    .map(|(literal, _)| literal)
                    .ok_or(line),
            );
        }
    }
    found
}

#[test]
fn each_package_holds_what_its_include_names() {
    let root = repository();
    for (krate, named) in CRATES {
        let dir = root.join(krate);
        let mut expected: BTreeSet<String> = named.iter().map(|file| (*file).to_owned()).collect();
        files_in(&dir, "src", &mut expected);
        assert_eq!(
            packaged(&dir),
            expected,
            "{krate}: `cargo package --list` (left) is not `include` and everything in src/ (right)"
        );
        // MIT asks for the text to travel with the code.
        assert!(
            fs::read(dir.join("LICENSE")).unwrap() == fs::read(root.join("LICENSE")).unwrap(),
            "{krate}/LICENSE is not a copy of the repository's LICENSE"
        );
    }
}

#[test]
fn a_packaged_file_reads_nothing_outside_its_package() {
    let root = repository();
    for (krate, _) in CRATES {
        let dir = root.join(krate);
        let files = packaged(&dir);
        for file in files.iter().filter(|file| file.ends_with(".rs")) {
            let text = fs::read_to_string(dir.join(file)).unwrap();
            for name in ["include!(", "include_str!(", "include_bytes!("] {
                for path in literals(&text, name) {
                    let path = path.unwrap_or_else(|line| {
                        panic!("{krate}/{file}: {name} of something other than a path written out, which this cannot check:\n{line}")
                    });
                    assert!(
                        from_root(file, path).is_some_and(|inside| files.contains(&inside)),
                        "{krate}/{file}: {name}\"{path}\") is not in the package: crates.io would get a crate that does not build"
                    );
                }
            }
            for var in literals(&text, "env!(") {
                let var = var.unwrap_or_else(|line| {
                    panic!("{krate}/{file}: env! of something other than a name:\n{line}")
                });
                assert!(
                    ENV.contains(&var),
                    "{krate}/{file}: env!(\"{var}\") is new. If it is a path, it may point outside the package; if it is not, add it to ENV here"
                );
            }
        }
    }
}

#[test]
fn the_check_finds_a_path_that_leaves() {
    assert_eq!(
        from_root("src/stem.rs", "async-context.js").as_deref(),
        Some("src/async-context.js")
    );
    assert_eq!(
        from_root("src/js/quickjs.rs", "../page.js").as_deref(),
        Some("src/page.js")
    );
    assert_eq!(
        from_root(
            "src/stem.rs",
            "../../../packages/sepal/src/async-context.js"
        ),
        None
    );
    assert_eq!(from_root("src/stem.rs", "/etc/hosts"), None);
    let text = "let a = include_str!(\"a.js\");\n// include_str!(\"b.js\")\nlet c = include_str!(concat!(\"c\", \".js\"));";
    let found = literals(text, "include_str!(");
    assert_eq!(found[0], Ok("a.js"));
    assert!(found[1].is_err() && found.len() == 2);
    assert_eq!(literals("option_env!(\"X\")", "env!("), [Ok("X")]);
}

/// One number in two places: the manifest's `rust-version`, which makes an
/// older cargo say what it lacks, and the `sepal` command's check before it
/// builds a `native/`.
#[test]
fn the_command_checks_for_the_rust_the_crate_asks_for() {
    let native = fs::read_to_string(repository().join("packages/sepal/vite/native.js")).unwrap();
    let (_, after) = native
        .split_once("const RUST = ")
        .expect("RUST in vite/native.js");
    let list = after
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .unwrap()
        .0;
    assert_eq!(list.replace(", ", "."), env!("CARGO_PKG_RUST_VERSION"));
}
