//! sepal patch: the marker (PATCH.md, "The marker"). Tells the `sepal`
//! crate's build script that this is Sepal's patched copy, and which
//! revision of its patches: a number raised whenever anything in them
//! changes. Upstream has no build script; this is all this one does.
fn main() {
    println!("cargo:patched=12");
    println!("cargo:rerun-if-changed=build.rs");
}
