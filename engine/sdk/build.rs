//! One version for everything: the root package.json's.
use std::path::Path;

fn main() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../package.json");
    println!("cargo::rerun-if-changed={}", package.display());
    let text = std::fs::read_to_string(&package).expect("the root package.json");
    let version = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("\"version\": \"")?.split('"').next())
        .expect("package.json has a version");
    println!("cargo::rustc-env=BLOKDUST_VERSION={version}");
}
