//! Keeps the frontend directory embeddable before any page has been exported.
//!
//! `include_dir!` fails on a missing directory, yet `yeollin build` compiles
//! this crate once to read its metadata before it exports the frontend.

use std::{env, fs, path::Path};

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let frontend = Path::new(&manifest_dir).join(".yeollin/app/out");
    fs::create_dir_all(&frontend).expect("create the frontend output directory");

    // Embedding is invisible to cargo, so a new export has to trigger a rebuild.
    println!("cargo:rerun-if-changed={}", frontend.display());
}
