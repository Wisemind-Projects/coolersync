// SPDX-License-Identifier: MPL-2.0
// Reuse the English / pt-BR catalog without loading the .NET UI at runtime.
use std::{env, fs, path::PathBuf};
fn main() {
    let path = "../../Source/app/src/UIStrings.cs";
    println!("cargo:rerun-if-changed={path}");
    let source = fs::read_to_string(path).unwrap();
    let mut body = String::from("fn catalog(s:&str)->&str {match s {\n");
    for item in source
        .lines()
        .map(str::trim)
        .filter(|s| s.starts_with("{\""))
    {
        let (key, value) = item
            .strip_prefix("{\"")
            .and_then(|s| s.strip_suffix("\"},"))
            .and_then(|s| s.split_once("\",\""))
            .expect("Invalid language entry");
        body.push_str(&format!("{key:?} => {value:?},\n"));
    }
    body.push_str("_ => s,\n}}\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("catalog.rs"),
        body,
    )
    .unwrap();
}
